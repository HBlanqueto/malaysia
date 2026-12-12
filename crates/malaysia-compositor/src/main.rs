mod backend;
mod config;
mod effects;
mod handlers;
mod input;
mod layers;
mod protocols;
mod spring;
mod state;
mod wallpaper;
mod windows;
mod workspaces;

use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::time::Instant;

use limitless::server::arrange::limitless_arrange_v1::limitless_arrange_v1::LimitlessArrangeV1;
use limitless::server::effects::limitless_effects_v1::limitless_effects_v1::LimitlessEffectsV1;
use limitless::server::expansion::limitless_expansion_v1::limitless_expansion_v1::LimitlessExpansionV1;
use limitless::server::focus::limitless_focus_v1::limitless_focus_manager_v1::LimitlessFocusManagerV1;
use limitless::server::style::limitless_window_style_v1::limitless_window_style_v1::LimitlessWindowStyleV1;
use malaysia_config::Keyboard;
use smithay::backend::egl::EGLDevice;
use smithay::backend::renderer::ImportDma;
use smithay::desktop::{PopupManager, Space};
use smithay::input::pointer::CursorImageStatus;
use smithay::input::{SeatState, keyboard::XkbConfig};
use smithay::reexports::calloop::signals::{Signal, Signals};
use smithay::reexports::calloop::{EventLoop, Interest, Mode, PostAction, generic::Generic};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::WmCapabilities;
use smithay::reexports::wayland_protocols_misc::server_decoration::server::org_kde_kwin_server_decoration_manager::Mode as KdeDefaultMode;
use smithay::reexports::wayland_protocols_wlr::foreign_toplevel::v1::server::zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1;
use smithay::reexports::wayland_server::Display;
use smithay::wayland::compositor::CompositorState;
use smithay::wayland::dmabuf::{DmabufFeedback, DmabufFeedbackBuilder, DmabufState};
use smithay::wayland::fractional_scale::FractionalScaleManagerState;
use smithay::wayland::selection::data_device::DataDeviceState;
use smithay::wayland::shell::kde::decoration::KdeDecorationState;
use smithay::wayland::shell::wlr_layer::WlrLayerShellState;
use smithay::wayland::shell::xdg::XdgShellState;
use smithay::wayland::shell::xdg::decoration::XdgDecorationState;
use smithay::wayland::shell::xdg::dialog::XdgDialogState;
use smithay::wayland::shm::ShmState;
use smithay::wayland::socket::ListeningSocketSource;
use smithay::wayland::viewporter::ViewporterState;
use tracing_subscriber::{filter::Targets, fmt, prelude::*};
use wayland_protocols_plasma::appmenu::server::org_kde_kwin_appmenu_manager::OrgKdeKwinAppmenuManager;

use crate::backend::drm::Drm;
use crate::backend::winit::Winit;
use crate::layers::BarReveal;
use crate::protocols::appmenu::AppmenuManager;
use crate::protocols::arrange::Arrange;
use crate::protocols::effects::EffectsManager;
use crate::protocols::expansion_toggle::ExpansionToggle;
use crate::protocols::focus::{FocusManager, GlobalMenu};
use crate::protocols::toplevels::ToplevelManager;
use crate::protocols::window_style::WindowStyle;
use crate::state::{Backend, ClientState, State};
use crate::workspaces::expansion::Expansion;

fn dmabuf_feedback(backend: &mut Backend) -> Result<DmabufFeedback, String> {
    let renderer = backend.renderer();
    let device = EGLDevice::device_for_display(renderer.egl_context().display())
        .map_err(|error| error.to_string())?;
    if device.is_software() {
        return Err("the EGL device is software".into());
    }
    let node = device
        .try_get_render_node()
        .map_err(|error| error.to_string())?
        .ok_or("the EGL device has no render node")?;
    DmabufFeedbackBuilder::new(node.dev_id(), renderer.dmabuf_formats())
        .build()
        .map_err(|error| error.to_string())
        .inspect(|_| tracing::info!(%node, "dmabuf global on the render node"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let filter = std::env::var("RUST_LOG")
        .ok()
        .and_then(|directives| {
            directives
                .parse()
                .map_err(|error| eprintln!("invalid RUST_LOG: {error}"))
                .ok()
        })
        .unwrap_or_else(|| Targets::new().with_default(tracing::Level::INFO));
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(filter)
        .init();
    LazyLock::force(&protocols::sibling::INSTALL_DIR);
    let device = std::env::args_os().nth(1).map(PathBuf::from);
    let nested = std::env::var_os("WAYLAND_DISPLAY").is_some();

    let mut event_loop = EventLoop::<State>::try_new()?;
    let signals = Signals::new(&[Signal::SIGTERM, Signal::SIGINT, Signal::SIGHUP])?;
    let display = Display::<State>::new()?;
    let display_handle = display.handle();
    let loop_handle = event_loop.handle();
    let (mut backend, output) = if device.is_none() && nested {
        tracing::info!("winit backend");
        let (winit, output) = Winit::init(&display_handle, &loop_handle, event_loop.get_signal())?;
        (Backend::Winit(Box::new(winit)), output)
    } else {
        let (drm, output) = Drm::init(device, &display_handle, &loop_handle)?;
        (Backend::Drm(Box::new(drm)), output)
    };
    let mut space = Space::default();
    space.map_output(&output, (0, 0));

    let socket = ListeningSocketSource::new_auto()?;
    let socket_name = socket.socket_name().to_os_string();
    loop_handle.insert_source(socket, |stream, _, state| {
        if let Err(error) = state
            .display_handle
            .insert_client(stream, Arc::new(ClientState::default()))
        {
            tracing::warn!(%error, "client insert failed");
        }
    })?;
    loop_handle.insert_source(
        Generic::new(display, Interest::READ, Mode::Level),
        |_, display, state| {
            unsafe { display.get_mut().dispatch_clients(state)? };
            Ok(PostAction::Continue)
        },
    )?;
    loop_handle.insert_source(signals, |event, _, state| {
        tracing::info!(signal = ?event.signal(), "stopping: signal");
        state.loop_signal.stop();
    })?;

    tracing::info!(socket = %socket_name.to_string_lossy(), "listening");

    let mut seat_state = SeatState::new();
    let mut seat = seat_state.new_wl_seat(&display_handle, "seat0");
    let keyboard = Keyboard::load();
    seat.add_keyboard(
        XkbConfig::default(),
        keyboard.repeat_delay.into(),
        keyboard.repeat_rate.into(),
    )?;
    seat.add_pointer();

    FractionalScaleManagerState::new::<State>(&display_handle);
    ViewporterState::new::<State>(&display_handle);
    XdgDialogState::new::<State>(&display_handle);
    XdgDecorationState::new::<State>(&display_handle);
    display_handle.create_global::<State, LimitlessWindowStyleV1, _>(
        protocols::window_style::VERSION,
        WindowStyle,
    );
    display_handle
        .create_global::<State, LimitlessArrangeV1, _>(protocols::arrange::VERSION, Arrange);
    display_handle.create_global::<State, LimitlessExpansionV1, _>(
        protocols::expansion_toggle::VERSION,
        ExpansionToggle,
    );
    display_handle.create_global::<State, LimitlessFocusManagerV1, _>(
        protocols::focus::VERSION,
        FocusManager,
    );
    display_handle
        .create_global::<State, LimitlessEffectsV1, _>(protocols::effects::VERSION, EffectsManager);
    display_handle.create_global::<State, OrgKdeKwinAppmenuManager, _>(
        protocols::appmenu::VERSION,
        AppmenuManager,
    );
    display_handle.create_global::<State, ZwlrForeignToplevelManagerV1, _>(
        protocols::toplevels::VERSION,
        ToplevelManager,
    );

    let mut dmabuf_state = DmabufState::new();
    match dmabuf_feedback(&mut backend) {
        Ok(feedback) => {
            dmabuf_state.create_global_with_default_feedback::<State>(&display_handle, &feedback);
        }
        Err(reason) => tracing::info!(reason, "no dmabuf global, wl_shm only"),
    }

    let mut state = State {
        compositor_state: CompositorState::new::<State>(&display_handle),
        xdg_shell_state: XdgShellState::new_with_capabilities::<State>(
            &display_handle,
            [WmCapabilities::Fullscreen],
        ),
        kde_decoration_state: KdeDecorationState::new::<State>(
            &display_handle,
            KdeDefaultMode::Server,
        ),
        layer_shell_state: WlrLayerShellState::new::<State>(&display_handle),
        shm_state: ShmState::new::<State>(&display_handle, []),
        dmabuf_state,
        data_device_state: DataDeviceState::new::<State>(&display_handle),
        seat_state,
        seat,
        display_handle,
        loop_handle,
        loop_signal: event_loop.get_signal(),
        start_time: Instant::now(),
        backend,
        output,
        desktops: vec![space],
        current_desktop: 0,
        hidden_panels: Vec::new(),
        slide: None,
        swipe: None,
        growth: None,
        last_press: None,
        expansion: Expansion::default(),
        popups: PopupManager::default(),
        needs_redraw: true,
        popovers_unsettled: false,
        frame_pending: false,
        suppressed_keys: Vec::new(),
        cursor_status: CursorImageStatus::default_named(),
        dnd_icon: None,
        frame_elements: Vec::new(),
        closing: Vec::new(),
        wallpaper_sample: None,
        wallpaper_changed: false,
        global_menu: GlobalMenu::default(),
        toplevel_followers: Vec::new(),
        bar_reveal: BarReveal::default(),
    };
    if let Err(error) = config::watch(&state.loop_handle) {
        tracing::warn!(%error, "the settings are not followed live");
    }
    state.restyle();
    event_loop.run(None, &mut state, |state| {
        for desktop in &mut state.desktops {
            desktop.refresh();
        }
        state.popups.cleanup();
        state.refresh_toplevels();
        state.redraw_if_needed();
        if let Err(error) = state.display_handle.flush_clients() {
            tracing::warn!(%error, "client flush failed");
        }
    })?;
    if let Backend::Drm(drm) = &mut state.backend {
        drm.pause();
    }
    Ok(())
}
