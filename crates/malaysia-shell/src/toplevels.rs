use bk::extension::Runtime;
use freya_core::prelude::State;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, QueueHandle, event_created_child};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_handle_v1::{
    self, ZwlrForeignToplevelHandleV1,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::{
    self, ZwlrForeignToplevelManagerV1,
};

use crate::layer::{Followed, Shell};

#[derive(Clone, PartialEq)]
pub struct Toplevel {
    handle: ZwlrForeignToplevelHandleV1,
    pub app_id: String,
    pub active: bool,
    pub last_active: u32,
}

impl Toplevel {
    pub fn activate(&self, seat: &WlSeat) {
        self.handle.activate(seat);
    }
}

fn update(rt: &mut Runtime, change: impl FnOnce(&mut Vec<Toplevel>)) {
    if let Some(followed) = rt.extension_mut::<Followed>() {
        let mut toplevels: State<Vec<Toplevel>> = followed.toplevels;
        change(&mut toplevels.write());
        rt.ping.ping();
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, Shell> for Runtime {
    fn event(
        rt: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _: &Shell,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } = event {
            update(rt, |toplevels| {
                toplevels.push(Toplevel {
                    handle: toplevel,
                    app_id: String::new(),
                    active: false,
                    last_active: 0,
                })
            });
        }
    }

    event_created_child!(Runtime, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, Shell),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, Shell> for Runtime {
    fn event(
        rt: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &Shell,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_foreign_toplevel_handle_v1::{Event, State as Flag};
        update(rt, |toplevels| {
            let Some(index) = toplevels.iter().position(|known| known.handle == *handle) else {
                return;
            };
            match event {
                Event::AppId { app_id } => toplevels[index].app_id = app_id,
                Event::State { state } => {
                    let activated = (Flag::Activated as u32).to_ne_bytes();
                    let active = state.as_chunks::<4>().0.contains(&activated);
                    toplevels[index].active = active;
                    if active {
                        let latest = toplevels.iter().map(|known| known.last_active).max();
                        toplevels[index].last_active = latest.unwrap_or(0) + 1;
                    }
                }
                Event::Closed => {
                    toplevels.remove(index);
                    handle.destroy();
                }
                _ => {}
            }
        });
    }
}
