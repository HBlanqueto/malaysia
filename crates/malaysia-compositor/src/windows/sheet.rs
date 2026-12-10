use smithay::desktop::Space;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::IsAlive;
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::XdgToplevelSurfaceData;
use smithay::wayland::shell::xdg::dialog::ToplevelDialogHint;

use crate::windows::frame::Window;

pub fn sheet_parent(window: &Window) -> Option<WlSurface> {
    with_states(window.toplevel().unwrap().wl_surface(), |states| {
        let role = states
            .data_map
            .get::<XdgToplevelSurfaceData>()?
            .lock()
            .unwrap();
        role.parent
            .clone()
            .filter(|_| role.dialog_hint == ToplevelDialogHint::Modal)
    })
}

pub fn main_window(desktop: &Space<Window>) -> Option<&Window> {
    let mut main = desktop.elements().next_back()?;
    while let Some(parent) = sheet_parent(main).and_then(|parent| {
        desktop
            .elements()
            .find(|window| window.toplevel().unwrap().wl_surface() == &parent)
    }) {
        main = parent;
    }
    Some(main)
}

pub fn modal_child(desktop: &Space<Window>, parent: &Window) -> Option<Window> {
    let surface = parent.toplevel().unwrap().wl_surface();
    desktop
        .elements()
        .find(|window| window.alive() && sheet_parent(window).as_ref() == Some(surface))
        .cloned()
}
