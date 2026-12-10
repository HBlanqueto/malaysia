use std::cell::RefCell;

use smithay::reexports::wayland_server::backend::ObjectId;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, DataInit, DisplayHandle, New, Resource};
use smithay::wayland::compositor::with_states;
use smithay::wayland::{Dispatch2, GlobalDispatch2};
use wayland_protocols_plasma::appmenu::server::org_kde_kwin_appmenu::{self, OrgKdeKwinAppmenu};
use wayland_protocols_plasma::appmenu::server::org_kde_kwin_appmenu_manager::{
    self, OrgKdeKwinAppmenuManager,
};

use crate::state::State;

pub const VERSION: u32 = 2;

#[derive(Default)]
pub struct MenuAddress {
    pub address: RefCell<(String, String)>,
    owner: RefCell<Option<ObjectId>>,
}

pub struct AppmenuManager;

struct Appmenu(WlSurface);

fn set_address(
    state: &mut State,
    surface: &WlSurface,
    owner: Option<ObjectId>,
    service: &str,
    path: &str,
) {
    if !surface.is_alive() {
        return;
    }
    with_states(surface, |states| {
        let menu = states.data_map.get_or_insert(MenuAddress::default);
        menu.owner.replace(owner);
        let mut address = menu.address.borrow_mut();
        address.0.clear();
        address.0.push_str(service);
        address.1.clear();
        address.1.push_str(path);
    });
    state.send_menu();
}

fn owns_menu(surface: &WlSurface, appmenu: &OrgKdeKwinAppmenu) -> bool {
    with_states(surface, |states| {
        states
            .data_map
            .get::<MenuAddress>()
            .is_some_and(|menu| *menu.owner.borrow() == Some(appmenu.id()))
    })
}

impl GlobalDispatch2<OrgKdeKwinAppmenuManager, State> for AppmenuManager {
    fn bind(
        &self,
        _state: &mut State,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<OrgKdeKwinAppmenuManager>,
        data_init: &mut DataInit<'_, State>,
    ) {
        data_init.init(resource, AppmenuManager);
    }
}

impl Dispatch2<OrgKdeKwinAppmenuManager, State> for AppmenuManager {
    fn request(
        &self,
        _state: &mut State,
        _client: &Client,
        _resource: &OrgKdeKwinAppmenuManager,
        request: org_kde_kwin_appmenu_manager::Request,
        _dhandle: &DisplayHandle,
        data_init: &mut DataInit<'_, State>,
    ) {
        if let org_kde_kwin_appmenu_manager::Request::Create { id, surface } = request {
            data_init.init(id, Appmenu(surface));
        }
    }
}

impl Dispatch2<OrgKdeKwinAppmenu, State> for Appmenu {
    fn request(
        &self,
        state: &mut State,
        _client: &Client,
        resource: &OrgKdeKwinAppmenu,
        request: org_kde_kwin_appmenu::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
        match request {
            org_kde_kwin_appmenu::Request::SetAddress {
                service_name,
                object_path,
            } => set_address(
                state,
                &self.0,
                Some(resource.id()),
                &service_name,
                &object_path,
            ),
            org_kde_kwin_appmenu::Request::Release if owns_menu(&self.0, resource) => {
                set_address(state, &self.0, None, "", "")
            }
            _ => {}
        }
    }
}
