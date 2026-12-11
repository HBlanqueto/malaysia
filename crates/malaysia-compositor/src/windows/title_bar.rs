use ctdesign::ButtonKind;
use smithay::backend::input::InputTime;
use smithay::desktop::Space;
use smithay::input::SeatHandler;
use smithay::input::pointer::{ClickGrab, CursorIcon, CursorImageStatus};
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;
use smithay::reexports::wayland_protocols_misc::server_decoration::server::org_kde_kwin_server_decoration::{
    Mode as KdeMode, OrgKdeKwinServerDecoration,
};
use smithay::reexports::wayland_server::WEnum;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Point, Serial, Size};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::kde::decoration::{KdeDecorationHandler, KdeDecorationState};
use smithay::wayland::shell::xdg::ToplevelSurface;
use smithay::wayland::shell::xdg::decoration::XdgDecorationHandler;

use crate::state::State;
use crate::windows::frame::{BAR, KdeServerSide, Part, Window};
use crate::windows::window_grab::Drag;
use crate::workspaces::full_screen::{double_click, is_full_screen};

fn resize_icon(direction: Point<i32, Logical>) -> CursorIcon {
    match (direction.x, direction.y) {
        (0, -1) => CursorIcon::NResize,
        (0, 1) => CursorIcon::SResize,
        (-1, 0) => CursorIcon::WResize,
        (1, 0) => CursorIcon::EResize,
        (-1, -1) => CursorIcon::NwResize,
        (1, -1) => CursorIcon::NeResize,
        (-1, 1) => CursorIcon::SwResize,
        (1, 1) => CursorIcon::SeResize,
        _ => CursorIcon::Default,
    }
}

fn set_kde_server_side(surface: &WlSurface, server_side: bool) {
    with_states(surface, |states| {
        states.cached_state.get::<KdeServerSide>().pending().0 = server_side;
    });
}

impl State {
    fn part_under(&self, location: Point<f64, Logical>) -> Option<(Window, Part)> {
        let pointer = self.seat.get_pointer().unwrap();
        let dragging = pointer
            .with_grab(|_, grab| !grab.is::<ClickGrab<State>>())
            .unwrap_or(false);
        if self.expansion.open
            || dragging
            || pointer.current_focus().is_some()
            || self.shell_under(location).is_some()
        {
            return None;
        }
        let (window, origin) = self.desktops[self.current_desktop].element_under(location)?;
        Some((window.clone(), window.part_at(location - origin.to_f64())?))
    }

    pub fn track_frame(&mut self, location: Point<f64, Logical>) {
        let under = self.part_under(location);
        let pointer = self.seat.get_pointer().unwrap();
        if pointer.current_focus().is_none() && !pointer.is_grabbed() {
            let icon = CursorImageStatus::Named(match under {
                Some((_, Part::Edge(direction))) => resize_icon(direction),
                _ => CursorIcon::Default,
            });
            if self.cursor_status != icon {
                let seat = self.seat.clone();
                self.cursor_image(&seat, icon);
            }
        }
        for window in self.desktops.iter().flat_map(Space::elements) {
            let mut lights = window.lights().get();
            self.needs_redraw |= match &under {
                Some((hovered, Part::Lights(hit))) if hovered == window => {
                    lights.on_group_enter()
                        | match hit {
                            Some(kind) => lights.on_button_enter(*kind),
                            None => lights.on_leave_button(),
                        }
                }
                _ => lights.on_leave(),
            };
            window.lights().set(lights);
        }
    }

    pub fn press_frame(
        &mut self,
        window: &Window,
        part: Part,
        button: u32,
        time: InputTime,
        serial: Serial,
    ) {
        if let Part::Lights(Some(kind)) = part {
            let enabled = match kind {
                ButtonKind::Close => true,
                ButtonKind::Minimize => false,
                ButtonKind::Maximize => window.resizable(),
            };
            if enabled {
                let mut lights = window.lights().get();
                self.needs_redraw |= lights.on_press(Some(kind), true);
                window.lights().set(lights);
            }
            return;
        }
        self.focus_window(window, serial);
        if let Part::Edge(direction) = part {
            if !is_full_screen(window) {
                let drag = Drag::resize_toward(window, direction);
                self.grab_window(window.clone(), drag, button, serial);
            }
            return;
        }
        let location = self.seat.get_pointer().unwrap().current_location();
        if double_click(self.last_press.take(), time, location) {
            if self.top_window().as_ref() == Some(window) {
                self.toggle_fill();
            }
            return;
        }
        self.last_press = Some((time, location));
        if is_full_screen(window) {
            return;
        }
        if let Some(initial_location) = self.desktops[self.current_desktop].element_location(window)
        {
            let drag = Drag::Move {
                initial_location,
                pinned_since: None,
            };
            self.grab_window(window.clone(), drag, button, serial);
        }
    }

    pub fn release_lights(&mut self) {
        let mut fired = None;
        for window in self.desktops.iter().flat_map(Space::elements) {
            let mut lights = window.lights().get();
            if let Some(kind) = lights.on_release(lights.pressed_visual(), lights.hovered()) {
                fired = Some((window.clone(), kind));
            }
            window.lights().set(lights);
        }
        let Some((window, kind)) = fired else {
            return;
        };
        self.needs_redraw = true;
        let toplevel = window.toplevel().unwrap();
        match kind {
            ButtonKind::Close => toplevel.send_close(),
            ButtonKind::Maximize if is_full_screen(&window) => {
                self.request_leave_full_screen(toplevel)
            }
            ButtonKind::Maximize => self.request_full_screen(toplevel),
            ButtonKind::Minimize => {}
        }
    }

    fn decorate(&self, toplevel: &ToplevelSurface, mode: Mode) {
        let bar = if mode == Mode::ServerSide { BAR } else { 0 };
        let bounds = self
            .work_area()
            .map(|area| area.size - Size::from((0, bar)));
        toplevel.with_pending_state(|state| {
            state.decoration_mode = Some(mode);
            state.bounds = bounds;
        });
        if toplevel.is_initial_configure_sent() {
            toplevel.send_configure();
        }
    }
}

impl XdgDecorationHandler for State {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        self.decorate(&toplevel, Mode::ServerSide);
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, mode: Mode) {
        self.decorate(&toplevel, mode);
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        self.decorate(&toplevel, Mode::ServerSide);
    }
}

impl KdeDecorationHandler for State {
    fn kde_decoration_state(&self) -> &KdeDecorationState {
        &self.kde_decoration_state
    }

    fn request_mode(
        &mut self,
        surface: &WlSurface,
        decoration: &OrgKdeKwinServerDecoration,
        mode: WEnum<KdeMode>,
    ) {
        let server_side = mode == WEnum::Value(KdeMode::Server);
        set_kde_server_side(surface, server_side);
        decoration.mode(if server_side {
            KdeMode::Server
        } else {
            KdeMode::Client
        });
    }

    fn release(&mut self, _decoration: &OrgKdeKwinServerDecoration, surface: &WlSurface) {
        set_kde_server_side(surface, false);
    }
}
