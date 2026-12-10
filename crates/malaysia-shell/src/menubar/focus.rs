use bk::extension::Runtime;
use freya_core::prelude::WritableUtils;
use limitless::client::focus::limitless_focus_v1::limitless_focus_surface_v1::{
    Event, LimitlessFocusSurfaceV1,
};
use wayland_client::{Connection, Dispatch, QueueHandle};

use crate::apps::FUSHI;
use crate::layer::{Followed, Shell};

const FUSHI_MENU: &str = "/MenuBar/app";

#[derive(Clone, Default, PartialEq)]
pub struct MenuAddress {
    pub service: String,
    pub path: String,
}

impl MenuAddress {
    pub fn or_fushi(&self) -> MenuAddress {
        if self.service.is_empty() {
            MenuAddress {
                service: FUSHI.to_owned(),
                path: FUSHI_MENU.to_owned(),
            }
        } else {
            self.clone()
        }
    }
}

impl Dispatch<LimitlessFocusSurfaceV1, Shell> for Runtime {
    fn event(
        rt: &mut Self,
        _: &LimitlessFocusSurfaceV1,
        event: Event,
        _: &Shell,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(followed) = rt.extension_mut::<Followed>() else {
            return;
        };
        match event {
            Event::Menu { service, path } => followed.menu.set(MenuAddress { service, path }),
            Event::Bar { revealed } => followed.over_full_screen.set(revealed == 1),
            _ => return,
        }
        rt.ping.ping();
    }
}
