use std::iter::successors;

use smithay::backend::input::InputTime;
use smithay::desktop::Space;
use smithay::reexports::wayland_protocols_wlr::foreign_toplevel::v1::server::zwlr_foreign_toplevel_handle_v1::{
    self, ZwlrForeignToplevelHandleV1,
};
use smithay::reexports::wayland_protocols_wlr::foreign_toplevel::v1::server::zwlr_foreign_toplevel_manager_v1::{
    self, ZwlrForeignToplevelManagerV1,
};
use smithay::reexports::wayland_server::{Client, DataInit, DisplayHandle, New, Resource};
use smithay::utils::{IsAlive, SERIAL_COUNTER};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::XdgToplevelSurfaceData;
use smithay::wayland::{Dispatch2, GlobalDispatch2};

use crate::protocols::sibling;
use crate::state::State;
use crate::windows::frame::Window;
use crate::windows::sheet::sheet_parent;

pub const VERSION: u32 = 1;

pub struct Follower {
    manager: ZwlrForeignToplevelManagerV1,
    listed: Vec<Listed>,
}

struct Listed {
    window: Window,
    handle: ZwlrForeignToplevelHandleV1,
    app_id: String,
    active: bool,
}

pub struct ToplevelManager;

struct ToplevelHandle(Window);

impl Follower {
    fn list(&mut self, display: &DisplayHandle, window: &Window, active: bool) {
        let known = self
            .listed
            .iter()
            .position(|listed| listed.window == *window);
        let index = match known {
            Some(index) => index,
            None => {
                let Some(handle) = self.manager.client().and_then(|client| {
                    client
                        .create_resource::<ZwlrForeignToplevelHandleV1, _, State>(
                            display,
                            self.manager.version(),
                            ToplevelHandle(window.clone()),
                        )
                        .ok()
                }) else {
                    return;
                };
                self.manager.toplevel(&handle);
                self.listed.push(Listed {
                    window: window.clone(),
                    handle,
                    app_id: String::new(),
                    active: false,
                });
                self.listed.len() - 1
            }
        };
        let listed = &mut self.listed[index];
        let renamed = with_states(window.toplevel().unwrap().wl_surface(), |states| {
            let role = states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .unwrap()
                .lock()
                .unwrap();
            let app_id = role.app_id.as_deref().unwrap_or_default();
            let renamed = listed.app_id != app_id;
            if renamed {
                app_id.clone_into(&mut listed.app_id);
            }
            renamed
        });
        if renamed {
            listed.handle.app_id(listed.app_id.clone());
        }
        let activation_changed = listed.active != active;
        if activation_changed {
            listed.active = active;
            let activated = zwlr_foreign_toplevel_handle_v1::State::Activated as u32;
            listed.handle.state(if active {
                activated.to_ne_bytes().to_vec()
            } else {
                Vec::new()
            });
        }
        if known.is_none() || renamed || activation_changed {
            listed.handle.done();
        }
    }
}

impl State {
    pub fn refresh_toplevels(&mut self) {
        let active = successors(self.global_menu.toplevel.clone(), |surface| {
            sheet_parent(self.window_for_surface(surface)?)
        })
        .last()
        .and_then(|surface| self.window_for_surface(&surface).cloned());
        for follower in &mut self.toplevel_followers {
            follower.listed.retain(|listed| {
                let open = listed.window.alive();
                if !open {
                    listed.handle.closed();
                }
                open
            });
            let windows = self
                .desktops
                .iter()
                .flat_map(Space::elements)
                .filter(|window| {
                    window.alive()
                        && !window.geometry().size.is_empty()
                        && sheet_parent(window).is_none()
                });
            for window in windows {
                follower.list(
                    &self.display_handle,
                    window,
                    active.as_ref() == Some(window),
                );
            }
        }
    }

    fn activate_toplevel(&mut self, window: &Window) {
        let time = InputTime::now();
        self.end_swipe(true, time);
        if self.expansion.open {
            return;
        }
        match self.entry_holding(window) {
            Some(entry) if entry == self.current_desktop => {
                self.focus_window(window, SERIAL_COUNTER.next_serial());
            }
            Some(entry) => {
                self.desktops[entry].raise_element(window, false);
                self.go_to_desktop(entry, time);
            }
            None => {}
        }
    }
}

impl GlobalDispatch2<ZwlrForeignToplevelManagerV1, State> for ToplevelManager {
    fn bind(
        &self,
        state: &mut State,
        handle: &DisplayHandle,
        client: &Client,
        resource: New<ZwlrForeignToplevelManagerV1>,
        data_init: &mut DataInit<'_, State>,
    ) {
        let manager = data_init.init(resource, ToplevelManager);
        if sibling::runs_sibling(client, handle, "malaysia-shell") {
            state.toplevel_followers.push(Follower {
                manager,
                listed: Vec::new(),
            });
        } else {
            manager.finished();
        }
    }
}

impl Dispatch2<ZwlrForeignToplevelManagerV1, State> for ToplevelManager {
    fn request(
        &self,
        state: &mut State,
        _client: &Client,
        resource: &ZwlrForeignToplevelManagerV1,
        request: zwlr_foreign_toplevel_manager_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
        if let zwlr_foreign_toplevel_manager_v1::Request::Stop = request {
            state
                .toplevel_followers
                .retain(|follower| follower.manager != *resource);
            resource.finished();
        }
    }

    fn destroyed(
        &self,
        state: &mut State,
        _client: smithay::reexports::wayland_server::backend::ClientId,
        resource: &ZwlrForeignToplevelManagerV1,
    ) {
        state
            .toplevel_followers
            .retain(|follower| follower.manager != *resource);
    }
}

impl Dispatch2<ZwlrForeignToplevelHandleV1, State> for ToplevelHandle {
    fn request(
        &self,
        state: &mut State,
        _client: &Client,
        _resource: &ZwlrForeignToplevelHandleV1,
        request: zwlr_foreign_toplevel_handle_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
        if let zwlr_foreign_toplevel_handle_v1::Request::Activate { .. } = request {
            state.activate_toplevel(&self.0);
        }
    }
}
