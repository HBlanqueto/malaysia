use std::cell::{Cell, RefCell};
use std::iter::successors;
use std::sync::atomic::{AtomicBool, Ordering};

use limitless::server::focus::limitless_focus_v1::limitless_focus_manager_v1::{
    self, LimitlessFocusManagerV1,
};
use limitless::server::focus::limitless_focus_v1::limitless_focus_surface_v1::{
    self, LimitlessFocusSurfaceV1,
};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, DataInit, DisplayHandle, New, Resource};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::XdgToplevelSurfaceData;
use smithay::wayland::{Dispatch2, GlobalDispatch2};

use crate::protocols::appmenu::MenuAddress;
use crate::protocols::sibling;
use crate::state::State;

pub const VERSION: u32 = 6;

#[derive(Default)]
struct Followers {
    resources: RefCell<Vec<LimitlessFocusSurfaceV1>>,
    wallpaper: Cell<Option<u32>>,
}

pub fn send_wallpaper(surface: &WlSurface, rgb: u32) {
    with_states(surface, |states| {
        let Some(followers) = states.data_map.get::<Followers>() else {
            return;
        };
        if followers.wallpaper.replace(Some(rgb)) != Some(rgb) {
            let mut resources = followers.resources.borrow_mut();
            resources.retain(Resource::is_alive);
            for resource in resources.iter() {
                resource.wallpaper(rgb);
            }
        }
    });
}

pub fn send_bar(surface: &WlSurface, revealed: bool, height: u32) {
    with_states(surface, |states| {
        let Some(followers) = states.data_map.get::<Followers>() else {
            return;
        };
        let mut resources = followers.resources.borrow_mut();
        resources.retain(Resource::is_alive);
        let overlays = resources.iter().filter(|resource| {
            resource
                .data::<FocusSurface>()
                .is_some_and(|focus| focus.overlay.load(Ordering::Relaxed))
        });
        for resource in overlays {
            if revealed {
                resource.bar_height(height);
            }
            resource.bar(u32::from(revealed));
        }
    });
}

#[derive(Default)]
pub struct GlobalMenu {
    pub toplevel: Option<WlSurface>,
    sent: (String, String),
    followers: Vec<LimitlessFocusSurfaceV1>,
}

fn parent(surface: &WlSurface) -> Option<WlSurface> {
    with_states(surface, |states| {
        let role = states.data_map.get::<XdgToplevelSurfaceData>()?;
        role.lock().unwrap().parent.clone()
    })
}

fn menu_address(surface: &WlSurface) -> Option<(String, String)> {
    with_states(surface, |states| {
        let menu = states.data_map.get::<MenuAddress>()?;
        Some(menu.address.borrow().clone()).filter(|(service, _)| !service.is_empty())
    })
}

fn update_sent(sent: &mut (String, String), service: &str, path: &str) -> bool {
    if sent.0 == service && sent.1 == path {
        return false;
    }
    sent.0.clear();
    sent.0.push_str(service);
    sent.1.clear();
    sent.1.push_str(path);
    true
}

impl State {
    pub fn send_shell_bar(&mut self) {
        let over = u32::from(self.bar_reveal.over_full_screen);
        self.global_menu.followers.retain(Resource::is_alive);
        for follower in &self.global_menu.followers {
            follower.bar(over);
        }
    }

    pub fn send_menu(&mut self) {
        let GlobalMenu {
            toplevel,
            sent,
            followers,
        } = &mut self.global_menu;
        let (service, path) = successors(toplevel.clone(), parent)
            .take_while(Resource::is_alive)
            .find_map(|surface| menu_address(&surface))
            .unwrap_or_default();
        let changed = update_sent(sent, &service, &path);
        if changed {
            followers.retain(Resource::is_alive);
            for follower in followers.iter() {
                follower.menu(sent.0.clone(), sent.1.clone());
            }
        }
    }
}

pub struct FocusManager;

#[derive(Default)]
struct FocusSurface {
    overlay: AtomicBool,
}

impl GlobalDispatch2<LimitlessFocusManagerV1, State> for FocusManager {
    fn bind(
        &self,
        _state: &mut State,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<LimitlessFocusManagerV1>,
        data_init: &mut DataInit<'_, State>,
    ) {
        data_init.init(resource, FocusManager);
    }
}

impl Dispatch2<LimitlessFocusManagerV1, State> for FocusManager {
    fn request(
        &self,
        state: &mut State,
        client: &Client,
        _resource: &LimitlessFocusManagerV1,
        request: limitless_focus_manager_v1::Request,
        dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, State>,
    ) {
        if let limitless_focus_manager_v1::Request::GetFocusSurface { id, surface } = request {
            let resource = data_init.init(id, FocusSurface::default());
            if resource.version() >= limitless_focus_surface_v1::EVT_MENU_SINCE
                && sibling::runs_sibling(client, dhandle, "malaysia-shell")
            {
                let sent = &state.global_menu.sent;
                resource.menu(sent.0.clone(), sent.1.clone());
                resource.bar(u32::from(state.bar_reveal.over_full_screen));
                state.global_menu.followers.push(resource.clone());
            }
            if resource.version() >= limitless_focus_surface_v1::EVT_WALLPAPER_SINCE {
                with_states(&surface, |states| {
                    let followers = states.data_map.get_or_insert(Followers::default);
                    followers.resources.borrow_mut().push(resource);
                    followers.wallpaper.set(None);
                });
                state.needs_redraw = true;
            }
        }
    }
}

impl Dispatch2<LimitlessFocusSurfaceV1, State> for FocusSurface {
    fn request(
        &self,
        _state: &mut State,
        _client: &Client,
        _resource: &LimitlessFocusSurfaceV1,
        request: limitless_focus_surface_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
        if let limitless_focus_surface_v1::Request::SetOverlay = request {
            self.overlay.store(true, Ordering::Relaxed);
        }
    }
}
