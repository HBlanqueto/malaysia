use std::cell::{Cell, RefCell};

use limitless::server::focus::limitless_focus_v1::limitless_focus_manager_v1::{
    self, LimitlessFocusManagerV1,
};
use limitless::server::focus::limitless_focus_v1::limitless_focus_surface_v1::{
    self, LimitlessFocusSurfaceV1,
};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, DataInit, DisplayHandle, New, Resource};
use smithay::wayland::compositor::with_states;
use smithay::wayland::{Dispatch2, GlobalDispatch2};

use crate::state::State;

pub const VERSION: u32 = 3;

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

pub struct FocusManager;

struct FocusSurface;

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
        _client: &Client,
        _resource: &LimitlessFocusManagerV1,
        request: limitless_focus_manager_v1::Request,
        _dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, State>,
    ) {
        if let limitless_focus_manager_v1::Request::GetFocusSurface { id, surface } = request {
            let resource = data_init.init(id, FocusSurface);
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
        _request: limitless_focus_surface_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
    }
}
