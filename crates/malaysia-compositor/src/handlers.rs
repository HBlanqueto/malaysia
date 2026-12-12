use smithay::backend::allocator::dmabuf::Dmabuf;
use smithay::backend::input::InputTime;
use smithay::backend::renderer::ImportDma;
use smithay::backend::renderer::utils::on_commit_buffer_handler;
use smithay::desktop::{
    PopupKeyboardGrab, PopupKind, PopupManager, PopupPointerGrab, PopupUngrabStrategy, Space,
    find_popup_root_surface, get_popup_toplevel_coords, layer_map_for_output,
};
use smithay::input::dnd::{DnDGrab, DndGrabHandler, DndTarget, GrabType, Source};
use smithay::input::pointer::{ClickGrab, CursorImageStatus, Focus, GrabStartData};
use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge;
use smithay::reexports::wayland_server::protocol::{
    wl_buffer::WlBuffer, wl_output::WlOutput, wl_seat::WlSeat, wl_surface::WlSurface,
};
use smithay::reexports::wayland_server::{Client, Resource};
use smithay::utils::{IsAlive, Logical, Point, Rectangle, SERIAL_COUNTER, Serial};
use smithay::wayland::buffer::BufferHandler;
use smithay::wayland::compositor::{
    CompositorClientState, CompositorHandler, CompositorState, SurfaceAttributes, get_parent,
    get_role, is_sync_subsurface, with_states,
};
use smithay::wayland::dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier};
use smithay::wayland::fractional_scale::{FractionalScaleHandler, with_fractional_scale};
use smithay::wayland::output::OutputHandler;
use smithay::wayland::pointer_constraints::PointerConstraintsHandler;
use smithay::wayland::selection::SelectionHandler;
use smithay::wayland::selection::data_device::{
    DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler, set_data_device_focus,
};
use smithay::wayland::shell::wlr_layer::{KeyboardInteractivity, Layer};
use smithay::wayland::shell::xdg::dialog::{ToplevelDialogHint, XdgDialogHandler};
use smithay::wayland::shell::xdg::{
    PopupSurface, PositionerState, ToplevelSurface, XDG_POPUP_ROLE, XdgShellHandler, XdgShellState,
};
use smithay::wayland::shm::{ShmHandler, ShmState};

use crate::protocols::window_style;
use crate::state::{Backend, ClientState, DndIcon, State};
use crate::windows::frame::Window;
use crate::windows::sheet::main_window;
use crate::windows::window_grab::{Drag, WindowGrab};
use crate::workspaces::full_screen::is_full_screen;

impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client.get_data::<ClientState>().unwrap().compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.needs_redraw = true;
        if let Some(icon) = self
            .dnd_icon
            .as_mut()
            .filter(|icon| icon.surface == *surface)
        {
            icon.offset += with_states(surface, |states| {
                states
                    .cached_state
                    .get::<SurfaceAttributes>()
                    .current()
                    .buffer_delta
                    .take()
                    .unwrap_or_default()
            });
        }
        self.popups.commit(surface);
        self.popovers_unsettled |= get_role(surface) == Some(XDG_POPUP_ROLE);
        if is_sync_subsurface(surface) {
            return;
        }
        let mut root = surface.clone();
        while let Some(parent) = get_parent(&root) {
            root = parent;
        }
        if let Some(window) = self.window_for_surface(&root).cloned() {
            window.on_commit();
            self.reconcile_full_screen(&window);
            self.place_new_window(&window);
            let toplevel = window.toplevel().unwrap();
            if !toplevel.is_initial_configure_sent() {
                toplevel.send_configure();
            }
            self.anchor_resized(&window);
            self.finish_move_resize(&window);
            self.arrange_expansion();
        } else if let Some(PopupKind::Xdg(popup)) = self.popups.find_popup(surface)
            && !popup.is_initial_configure_sent()
            && let Err(error) = popup.send_configure()
        {
            tracing::warn!(%error, "popup configure failed");
        } else {
            self.commit_layer(&root);
        }
    }
}

impl BufferHandler for State {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {}
}

impl ShmHandler for State {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl DmabufHandler for State {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }

    fn dmabuf_imported(
        &mut self,
        _global: &DmabufGlobal,
        dmabuf: Dmabuf,
        notifier: ImportNotifier,
    ) {
        match self.backend.renderer().import_dmabuf(&dmabuf, None) {
            Ok(_) => {
                let _ = notifier.successful::<State>();
            }
            Err(_) => notifier.failed(),
        }
    }
}

impl XdgShellHandler for State {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let bounds = self.work_area().map(|area| area.size);
        surface.with_pending_state(|state| state.bounds = bounds);
        let window = Window::new(surface);
        self.desktops[self.current_desktop].map_element(window.clone(), (0, 0), false);
        if !self.expansion.open {
            self.focus_window(&window, SERIAL_COUNTER.next_serial());
        }
    }

    fn parent_changed(&mut self, _surface: ToplevelSurface) {
        self.send_menu();
    }

    fn title_changed(&mut self, _surface: ToplevelSurface) {
        self.needs_redraw = true;
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        self.capture_closing(&surface);
        self.needs_redraw = true;
        self.forget_full_screen(&surface);
        self.forget_expansion_app(&surface);
        self.arrange_expansion();
        if self.global_menu.toplevel.as_ref() == Some(surface.wl_surface()) {
            self.global_menu.toplevel = self
                .top_window()
                .map(|window| window.toplevel().unwrap().wl_surface().clone());
            self.send_menu();
        }
        let keyboard = self.seat.get_keyboard().unwrap();
        if keyboard
            .current_focus()
            .is_none_or(|focus| focus.alive() && self.root_surface(&focus) != *surface.wl_surface())
        {
            return;
        }
        keyboard.unset_grab(self);
        self.focus_top_window(SERIAL_COUNTER.next_serial());
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, _output: Option<WlOutput>) {
        self.request_full_screen(&surface);
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        self.request_leave_full_screen(&surface);
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        let Some(window) = self.window_for_surface(surface.wl_surface()).cloned() else {
            return;
        };
        if let Some(frame) = self.tiling_frame(&window) {
            self.toggle_window_fill(&window, frame);
        }
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        if let Some(window) = self.window_for_surface(surface.wl_surface()).cloned() {
            self.restore_window(&window);
        }
    }

    fn move_request(&mut self, surface: ToplevelSurface, _seat: WlSeat, serial: Serial) {
        if let Some((start_data, window, initial_location)) = self.grab_start(&surface, serial) {
            let grab = WindowGrab {
                start_data,
                window,
                drag: Drag::Move {
                    initial_location,
                    pinned_since: None,
                },
            };
            let pointer = self.seat.get_pointer().unwrap();
            pointer.set_grab(self, grab, serial, Focus::Clear);
        }
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        _seat: WlSeat,
        serial: Serial,
        edges: ResizeEdge,
    ) {
        if let Some((start_data, window, _)) = self.grab_start(&surface, serial)
            && let Some(drag) = Drag::resize(&window, edges)
        {
            let grab = WindowGrab {
                start_data,
                window,
                drag,
            };
            let pointer = self.seat.get_pointer().unwrap();
            pointer.set_grab(self, grab, serial, Focus::Clear);
        }
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        self.unconstrain_popup(&surface);
        if let Err(error) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            tracing::warn!(%error, "popup tracking failed");
        }
    }

    fn popup_destroyed(&mut self, surface: PopupSurface) {
        let keyboard = self.seat.get_keyboard().unwrap();
        if keyboard.current_focus().as_ref() == Some(surface.wl_surface())
            && let Some(parent) = surface.get_parent_surface()
        {
            keyboard.set_focus(self, Some(parent), SERIAL_COUNTER.next_serial());
        }
        self.popups.cleanup();
        let pointer = self.seat.get_pointer().unwrap();
        if pointer.with_grab(|_, grab| grab.is::<PopupPointerGrab<State>>()) == Some(true) {
            self.move_pointer(pointer.current_location(), InputTime::now());
        }
        let menu_closed_on_bar = keyboard
            .current_focus()
            .and_then(|focus| self.shell_layer(&focus))
            .is_some_and(|layer| {
                layer.layer() != Layer::Bottom
                    && layer.cached_state().keyboard_interactivity
                        != KeyboardInteractivity::Exclusive
                    && PopupManager::popups_for_surface(layer.wl_surface())
                        .next()
                        .is_none()
            });
        if menu_closed_on_bar {
            let serial = SERIAL_COUNTER.next_serial();
            if self
                .global_menu
                .toplevel
                .as_ref()
                .is_some_and(|toplevel| self.window_for_surface(toplevel).is_some())
            {
                self.focus_top_window(serial);
            } else {
                self.clear_focus(serial);
            }
        }
        self.needs_redraw = true;
    }

    fn grab(&mut self, surface: PopupSurface, _seat: WlSeat, serial: Serial) {
        let keyboard = self.seat.get_keyboard().unwrap();
        let pointer = self.seat.get_pointer().unwrap();
        let focused_root = keyboard
            .current_focus()
            .map(|focus| self.root_surface(&focus));
        let kind = PopupKind::Xdg(surface.clone());
        let Some(root) = find_popup_root_surface(&kind).ok().filter(|root| {
            self.window_for_surface(root).is_some() && focused_root.as_ref() == Some(root)
                || self.shell_layer(root).is_some()
        }) else {
            surface.send_popup_done();
            return;
        };
        let keyboardless_layer = self
            .shell_layer(&root)
            .is_some_and(|layer| !layer.can_receive_keyboard_focus());
        let Ok(mut grab) = self.popups.grab_popup(root, kind, &self.seat, serial) else {
            return;
        };
        let previous_serial = grab.previous_serial().unwrap_or(serial);
        if keyboard.is_grabbed()
            && !(keyboard.has_grab(serial) || keyboard.has_grab(previous_serial))
            || pointer.is_grabbed()
                && !(pointer.has_grab(serial) || pointer.has_grab(previous_serial))
        {
            grab.ungrab(PopupUngrabStrategy::All);
            return;
        }
        pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        if !keyboardless_layer {
            keyboard.set_focus(self, grab.current_grab(), serial);
            keyboard.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        }
    }

    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        self.unconstrain_popup(&surface);
        surface.send_repositioned(token);
    }
}

impl State {
    fn root_surface(&self, surface: &WlSurface) -> WlSurface {
        self.popups
            .find_popup(surface)
            .and_then(|popup| find_popup_root_surface(&popup).ok())
            .unwrap_or_else(|| surface.clone())
    }

    fn grab_start(
        &self,
        surface: &ToplevelSurface,
        serial: Serial,
    ) -> Option<(GrabStartData<State>, Window, Point<i32, Logical>)> {
        let start_data =
            self.seat
                .get_pointer()
                .unwrap()
                .with_grab(|grab_serial, grab| {
                    (grab_serial == serial && grab.is::<ClickGrab<State>>())
                        .then(|| grab.start_data().clone())
                })
                .flatten()
                .filter(|start_data| {
                    start_data.focus.as_ref().is_some_and(|(focus, _)| {
                        focus.id().same_client_as(&surface.wl_surface().id())
                    })
                })?;
        let window = self
            .window_for_surface(surface.wl_surface())
            .filter(|window| !is_full_screen(window))?
            .clone();
        let location = self.desktops[self.current_desktop].element_location(&window)?;
        Some((start_data, window, location))
    }

    pub fn window_for_surface(&self, surface: &WlSurface) -> Option<&Window> {
        self.desktops
            .iter()
            .flat_map(Space::elements)
            .find(|window| window.toplevel().unwrap().wl_surface() == surface)
    }

    pub fn unconstrain_popup(&self, popup: &PopupSurface) {
        let kind = PopupKind::Xdg(popup.clone());
        let Some((mut target, root_origin)) = self.popup_bounds(&kind) else {
            return;
        };
        target.loc -= get_popup_toplevel_coords(&kind) + root_origin;
        popup.with_pending_state(|state| {
            state.geometry = state.positioner.get_unconstrained_geometry(target);
        });
    }

    fn popup_bounds(
        &self,
        kind: &PopupKind,
    ) -> Option<(Rectangle<i32, Logical>, Point<i32, Logical>)> {
        let root = find_popup_root_surface(kind).ok()?;
        if let Some(window) = self.window_for_surface(&root) {
            let window_geometry = self
                .desktops
                .iter()
                .find_map(|desktop| desktop.element_geometry(window))?;
            let bounds = if is_full_screen(window) {
                self.output_geometry()?
            } else {
                self.work_area()?
            };
            return Some((bounds, window_geometry.loc + Point::from((0, window.bar()))));
        }
        let layer = self.shell_layer(&root)?;
        let output = self.output_geometry()?;
        let layer_origin = layer_map_for_output(&self.output)
            .layer_geometry(&layer)?
            .loc;
        Some((output, output.loc + layer_origin))
    }
}

impl SeatHandler for State {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<State> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let client = focused.and_then(|surface| self.display_handle.get_client(surface.id()).ok());
        set_data_device_focus(&self.display_handle, seat, client);
        match focused {
            None => self.global_menu.toplevel = None,
            Some(surface)
                if self.window_for_surface(surface).is_some() || self.is_desktop_layer(surface) =>
            {
                let shown = main_window(&self.desktops[self.current_desktop])
                    .filter(|_| window_style::panel(surface).is_some())
                    .map_or(surface, |main| main.toplevel().unwrap().wl_surface());
                self.global_menu.toplevel = Some(shown.clone())
            }
            Some(_) => return,
        }
        self.send_menu();
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        if let Backend::Winit(winit) = &self.backend {
            winit.show_cursor(&image);
        }
        self.cursor_status = image;
        self.needs_redraw = true;
    }
}

impl PointerConstraintsHandler for State {}

impl SelectionHandler for State {
    type SelectionUserData = ();
}

impl DataDeviceHandler for State {
    fn data_device_state(&mut self) -> &mut DataDeviceState {
        &mut self.data_device_state
    }
}

impl WaylandDndGrabHandler for State {
    fn dnd_requested<S: Source>(
        &mut self,
        source: S,
        icon: Option<WlSurface>,
        seat: Seat<Self>,
        serial: Serial,
        _type: GrabType,
    ) {
        let pointer = seat.get_pointer().unwrap();
        let Some(start_data) = pointer
            .with_grab(|_, grab| {
                grab.is::<ClickGrab<State>>()
                    .then(|| grab.start_data().clone())
            })
            .flatten()
        else {
            source.cancel();
            return;
        };
        self.dnd_icon = icon.map(|surface| DndIcon {
            surface,
            offset: (0, 0).into(),
        });
        let grab = DnDGrab::new_pointer(&self.display_handle, start_data, source, seat);
        pointer.set_grab(self, grab, serial, Focus::Keep);
    }
}

impl DndGrabHandler for State {
    fn dropped(
        &mut self,
        _target: Option<DndTarget<'_, Self>>,
        _validated: bool,
        _seat: Seat<Self>,
        _location: Point<f64, Logical>,
    ) {
        self.dnd_icon = None;
        self.needs_redraw = true;
    }

    fn cancelled(&mut self, _seat: Seat<Self>, _location: Point<f64, Logical>) {
        self.dnd_icon = None;
        self.needs_redraw = true;
    }
}

impl XdgDialogHandler for State {
    fn dialog_hint_changed(&mut self, toplevel: ToplevelSurface, _hint: ToplevelDialogHint) {
        let holds_focus = self
            .seat
            .get_keyboard()
            .unwrap()
            .current_focus()
            .is_some_and(|focus| focus == *toplevel.wl_surface());
        let window = self.desktops[self.current_desktop]
            .elements()
            .find(|window| window.toplevel() == Some(&toplevel))
            .cloned();
        if let Some(window) = window.filter(|_| holds_focus) {
            self.focus_window(&window, SERIAL_COUNTER.next_serial());
        }
        self.needs_redraw = true;
    }
}

impl OutputHandler for State {}

impl FractionalScaleHandler for State {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        let scale = self.output.current_scale().fractional_scale();
        with_states(&surface, |states| {
            with_fractional_scale(states, |fractional| fractional.set_preferred_scale(scale))
        });
    }
}

smithay::delegate_dispatch2!(State);
