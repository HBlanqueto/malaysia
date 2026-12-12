use bk::extension::{
    AppInstance, Connected, Extension, ExtensionHooks, ExtensionRole, InstanceRole, Runtime,
    SurfaceRole,
};
use bk::platform::RunError;
use freya_core::integration::AppComponent;
use freya_core::prelude::State;
use limitless::client::arrange::limitless_arrange_v1::limitless_arrange_v1::LimitlessArrangeV1;
use limitless::client::effects::limitless_effects_v1::limitless_effects_v1::LimitlessEffectsV1;
use limitless::client::effects::limitless_effects_v1::limitless_visual_effect_v1::LimitlessVisualEffectV1;
use limitless::client::focus::limitless_focus_v1::limitless_focus_manager_v1::LimitlessFocusManagerV1;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::xdg::shell::client::xdg_popup::XdgPopup;
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::{self, ZwlrLayerShellV1};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1,
};

use crate::menubar::MenuAddress;
use crate::toplevels::Toplevel;

pub struct Shell;

#[derive(Clone, Copy)]
pub struct Followed {
    pub menu: State<MenuAddress>,
    pub toplevels: State<Vec<Toplevel>>,
    pub over_full_screen: State<bool>,
}

pub struct Strip {
    pub namespace: &'static str,
    pub anchor: Anchor,
    pub size: (u32, u32),
    pub exclusive_zone: i32,
    pub keyboard: KeyboardInteractivity,
    pub plate: Option<(u32, u32)>,
}

#[derive(Clone, PartialEq)]
pub struct StripHandle {
    pub seat: WlSeat,
    pub arrange: Option<LimitlessArrangeV1>,
    layer: ZwlrLayerSurfaceV1,
    surface: WlSurface,
    plate: Option<(LimitlessVisualEffectV1, u32, u32)>,
}

impl StripHandle {
    pub fn resize(&self, (width, height): (u32, u32), marks: &[[i32; 4]]) {
        self.layer.set_size(width, height);
        if let Some((plate, radius, plate_height)) = &self.plate {
            let rect = [0, 0, width as i32, *plate_height as i32];
            let rects = std::iter::once(&rect).chain(marks).flatten();
            plate.set_shape(*radius, rects.flat_map(|edge| edge.to_ne_bytes()).collect());
        }
        self.surface.commit();
    }
}

const NO_HOOKS: ExtensionHooks = ExtensionHooks {
    provide_contexts: |_, _| {},
    new_seat: |_, _| {},
    new_output: |_, _, _| {},
    poll: |_| {},
    kit_event: |_, _, _| {},
};

pub fn run(
    strip: Strip,
    app: impl FnOnce(Followed, StripHandle) -> AppComponent,
) -> Result<(), RunError> {
    let Connected {
        conn,
        event_queue,
        runtime: mut rt,
        globals,
    } = Runtime::connect()?;
    let qh = rt.qh.clone();
    let layer_shell: ZwlrLayerShellV1 = globals
        .bind(&qh, 1..=4, Shell)
        .map_err(|_| RunError::MissingGlobal("zwlr_layer_shell_v1"))?;
    let seat = rt
        .seat_handle
        .clone()
        .ok_or(RunError::MissingGlobal("wl_seat"))?;
    let _toplevels: ZwlrForeignToplevelManagerV1 = globals
        .bind(&qh, 1..=1, Shell)
        .map_err(|_| RunError::MissingGlobal("zwlr_foreign_toplevel_manager_v1"))?;
    let followed = Followed {
        menu: State::create_global(MenuAddress::default()),
        toplevels: State::create_global(Vec::new()),
        over_full_screen: State::create_global(false),
    };
    rt.extension = Some(Extension {
        state: Box::new(followed),
        hooks: NO_HOOKS,
    });
    let surface = rt.compositor.create_surface(&qh);
    let layer = layer_shell.get_layer_surface(
        &surface,
        None,
        zwlr_layer_shell_v1::Layer::Top,
        strip.namespace.to_owned(),
        &qh,
        Shell,
    );
    layer.set_anchor(strip.anchor);
    layer.set_size(strip.size.0, strip.size.1);
    layer.set_exclusive_zone(strip.exclusive_zone);
    layer.set_keyboard_interactivity(strip.keyboard);
    if let Ok(focus) = globals.bind::<LimitlessFocusManagerV1, _, _>(&qh, 6..=6, ()) {
        focus.get_focus_surface(&surface, &qh, Shell);
    }
    let plate = strip.plate.and_then(|(radius, height)| {
        let effects: LimitlessEffectsV1 = globals.bind(&qh, 1..=2, ()).ok()?;
        Some((
            effects.create_visual_effect(&surface, &qh, ()),
            radius,
            height,
        ))
    });
    let handle = StripHandle {
        seat,
        arrange: globals.bind(&qh, 1..=1, Shell).ok(),
        layer: layer.clone(),
        surface: surface.clone(),
        plate,
    };
    handle.resize(strip.size, &[]);
    let app = AppInstance::new(
        &rt.host(),
        surface.id(),
        app(followed, handle),
        1.0,
        strip.size,
        InstanceRole::Surface,
        |_| {},
    );
    let role = LayerRole {
        layer,
        surface: surface.clone(),
    };
    let window = rt.surface_window(surface, SurfaceRole::Extension(Box::new(role)), app);
    rt.surfaces.push(window);
    rt.run(conn, event_queue, |_, _| {})
}

#[derive(Debug)]
struct LayerRole {
    layer: ZwlrLayerSurfaceV1,
    surface: WlSurface,
}

impl Drop for LayerRole {
    fn drop(&mut self) {
        self.layer.destroy();
        self.surface.destroy();
    }
}

impl ExtensionRole for LayerRole {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn parent_popup(&self, popup: &XdgPopup) -> bool {
        self.layer.get_popup(popup);
        true
    }
}

impl Dispatch<ZwlrLayerShellV1, Shell> for Runtime {
    fn event(
        _: &mut Self,
        _: &ZwlrLayerShellV1,
        _: zwlr_layer_shell_v1::Event,
        _: &Shell,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, Shell> for Runtime {
    fn event(
        rt: &mut Self,
        layer: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &Shell,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                layer.ack_configure(serial);
                let Some(window) = rt.surfaces.iter_mut().find(|window| {
                    window
                        .role
                        .as_extension_role::<LayerRole>()
                        .is_some_and(|role| role.layer == *layer)
                }) else {
                    return;
                };
                let scale = window.scale;
                window.configure((width, height), scale);
                window.needs_redraw = true;
                window.draw_after_configure(&rt.compositor, qh);
            }
            zwlr_layer_surface_v1::Event::Closed => rt.needs_exit = true,
            _ => {}
        }
    }
}
