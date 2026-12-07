use bk::extension::{
    AppInstance, Connected, Extension, ExtensionHooks, ExtensionRole, InstanceRole, Runtime,
    SurfaceRole,
};
use bk::platform::RunError;
use ctdesign::MENUBAR_HEIGHT;
use freya_core::integration::AppComponent;
use freya_core::prelude::State;
use limitless::client::focus::limitless_focus_v1::limitless_focus_manager_v1::LimitlessFocusManagerV1;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::xdg::shell::client::xdg_popup::XdgPopup;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::{self, ZwlrLayerShellV1};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1,
};

use super::MenuAddress;

pub struct Menubar;

const NO_HOOKS: ExtensionHooks = ExtensionHooks {
    provide_contexts: |_, _| {},
    new_seat: |_, _| {},
    new_output: |_, _, _| {},
    poll: |_| {},
    kit_event: |_, _, _| {},
};

pub fn run_bar(app: AppComponent, address: State<MenuAddress>) -> Result<(), RunError> {
    let Connected {
        conn,
        event_queue,
        runtime: mut rt,
        globals,
    } = Runtime::connect()?;
    let qh = rt.qh.clone();
    let layer_shell: ZwlrLayerShellV1 = globals
        .bind(&qh, 1..=4, Menubar)
        .map_err(|_| RunError::MissingGlobal("zwlr_layer_shell_v1"))?;
    rt.extension = Some(Extension {
        state: Box::new(address),
        hooks: NO_HOOKS,
    });
    let surface = rt.compositor.create_surface(&qh);
    let layer = layer_shell.get_layer_surface(
        &surface,
        None,
        zwlr_layer_shell_v1::Layer::Top,
        "menubar".to_owned(),
        &qh,
        Menubar,
    );
    let height = MENUBAR_HEIGHT as u32;
    layer.set_anchor(Anchor::Top | Anchor::Left | Anchor::Right);
    layer.set_size(0, height);
    layer.set_exclusive_zone(MENUBAR_HEIGHT);
    layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
    if let Ok(focus) = globals.bind::<LimitlessFocusManagerV1, _, _>(&qh, 6..=6, ()) {
        focus.get_focus_surface(&surface, &qh, Menubar);
    }
    surface.commit();
    let app = AppInstance::new(
        &rt.host(),
        surface.id(),
        app,
        1.0,
        (0, height),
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

impl Dispatch<ZwlrLayerShellV1, Menubar> for Runtime {
    fn event(
        _: &mut Self,
        _: &ZwlrLayerShellV1,
        _: zwlr_layer_shell_v1::Event,
        _: &Menubar,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, Menubar> for Runtime {
    fn event(
        rt: &mut Self,
        layer: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &Menubar,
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
