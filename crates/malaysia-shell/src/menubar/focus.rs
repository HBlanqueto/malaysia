use bk::extension::Runtime;
use freya_core::prelude::{State, WritableUtils};
use limitless::client::focus::limitless_focus_v1::limitless_focus_surface_v1::{
    Event, LimitlessFocusSurfaceV1,
};
use wayland_client::{Connection, Dispatch, QueueHandle};

use super::MenuAddress;
use super::layer::Menubar;

impl Dispatch<LimitlessFocusSurfaceV1, Menubar> for Runtime {
    fn event(
        rt: &mut Self,
        _: &LimitlessFocusSurfaceV1,
        event: Event,
        _: &Menubar,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Event::Menu { service, path } = event
            && let Some(address) = rt.extension_mut::<State<MenuAddress>>()
        {
            address.set(MenuAddress { service, path });
            rt.ping.ping();
        }
    }
}
