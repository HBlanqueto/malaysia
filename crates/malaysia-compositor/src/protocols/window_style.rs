use std::cell::Cell;

use ctdesign::{CORNER_WINDOW, POPOVER, WINDOW_CORNER};
pub use limitless::server::style::limitless_window_style_v1::limitless_window_style_v1::Panel;
use limitless::server::style::limitless_window_style_v1::limitless_window_style_v1::{
    self, LimitlessWindowStyleV1,
};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, DataInit, DisplayHandle, New, WEnum};
use smithay::utils::{Logical, Point, Rectangle, SERIAL_COUNTER, Size};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::PopupSurface;
use smithay::wayland::{Dispatch2, GlobalDispatch2};

use crate::effects::Arrow;
use crate::state::State;

pub const VERSION: u32 = 3;

const FITTED_PER_RADIUS: f32 = CORNER_WINDOW.fitted / CORNER_WINDOW.radius;
const BAR_CORNERS: [f32; 4] = [
    WINDOW_CORNER.titlebar as f32 * FITTED_PER_RADIUS,
    WINDOW_CORNER.unified_compact as f32 * FITTED_PER_RADIUS,
    WINDOW_CORNER.unified as f32 * FITTED_PER_RADIUS,
    WINDOW_CORNER.utility as f32 * FITTED_PER_RADIUS,
];

struct BarCorner(Cell<f32>);

pub fn corner_radius(surface: &WlSurface) -> f32 {
    with_states(surface, |states| {
        states
            .data_map
            .get::<BarCorner>()
            .map_or(CORNER_WINDOW.fitted, |corner| corner.0.get())
    })
}

struct Popover;

struct PanelFlags(Cell<Panel>);

pub fn panel(surface: &WlSurface) -> Option<Panel> {
    with_states(surface, |states| {
        states
            .data_map
            .get::<PanelFlags>()
            .map(|flags| flags.0.get())
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Facing {
    Top,
    Bottom,
    Left,
    Right,
}

fn facing(anchor: Rectangle<i32, Logical>, popup: Rectangle<i32, Logical>) -> (Facing, f64) {
    let edge = if popup.loc.y + popup.size.h <= anchor.loc.y {
        Facing::Bottom
    } else if popup.loc.x + popup.size.w <= anchor.loc.x {
        Facing::Right
    } else if popup.loc.x >= anchor.loc.x + anchor.size.w {
        Facing::Left
    } else {
        Facing::Top
    };
    let (anchor_centre, start, length) = match edge {
        Facing::Top | Facing::Bottom => (
            f64::from(anchor.loc.x) + f64::from(anchor.size.w) / 2.0,
            popup.loc.x,
            popup.size.w,
        ),
        Facing::Left | Facing::Right => (
            f64::from(anchor.loc.y) + f64::from(anchor.size.h) / 2.0,
            popup.loc.y,
            popup.size.h,
        ),
    };
    let inset = f64::from(POPOVER.radius + POPOVER.arrow_width / 2.0);
    let length = f64::from(length);
    if length < 2.0 * inset {
        return (edge, length / 2.0);
    }
    (
        edge,
        (anchor_centre - f64::from(start)).clamp(inset, length - inset),
    )
}

fn popover_facing(popup: &PopupSurface) -> Option<(Facing, f64, Size<i32, Logical>)> {
    with_states(popup.wl_surface(), |states| {
        states.data_map.get::<Popover>().map(|_| ())
    })?;
    popup.with_committed_state(|state| {
        state.map(|state| {
            let (edge, tip) = facing(state.positioner.anchor_rect, state.geometry);
            (edge, tip, state.geometry.size)
        })
    })
}

pub fn arrow(popup: &PopupSurface, scale: f64) -> Option<Arrow> {
    let (edge, tip, _) = popover_facing(popup)?;
    let scale = scale as f32;
    Some(Arrow {
        tip: tip as f32 * scale,
        height: POPOVER.arrow_height * scale,
        tip_radius: POPOVER.arrow_tip_radius * scale,
        fillet: POPOVER.arrow_fillet * scale,
        slope: POPOVER.arrow_width / 2.0 / POPOVER.arrow_height,
        edge: edge as u8 as f32,
    })
}

pub fn arrow_tip(popup: &PopupSurface) -> Option<Point<i32, Logical>> {
    let (edge, tip, size) = popover_facing(popup)?;
    let tip = tip.round() as i32;
    Some(Point::from(match edge {
        Facing::Top => (tip, 0),
        Facing::Bottom => (tip, size.h),
        Facing::Left => (0, tip),
        Facing::Right => (size.w, tip),
    }))
}

pub struct WindowStyle;

impl GlobalDispatch2<LimitlessWindowStyleV1, State> for WindowStyle {
    fn bind(
        &self,
        _state: &mut State,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<LimitlessWindowStyleV1>,
        data_init: &mut DataInit<'_, State>,
    ) {
        data_init.init(resource, WindowStyle);
    }
}

impl Dispatch2<LimitlessWindowStyleV1, State> for WindowStyle {
    fn request(
        &self,
        state: &mut State,
        _client: &Client,
        _resource: &LimitlessWindowStyleV1,
        request: limitless_window_style_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
        match request {
            limitless_window_style_v1::Request::SetBar { surface, bar } => {
                let Some(&radius) = BAR_CORNERS.get(u32::from(bar) as usize) else {
                    return;
                };
                with_states(&surface, |states| {
                    states
                        .data_map
                        .get_or_insert(|| BarCorner(Cell::new(radius)))
                        .0
                        .set(radius);
                });
            }
            limitless_window_style_v1::Request::SetPopover { surface } => {
                with_states(&surface, |states| {
                    states.data_map.insert_if_missing(|| Popover);
                });
            }
            limitless_window_style_v1::Request::SetPanel { surface, flags } => {
                let flags = match flags {
                    WEnum::Value(flags) => flags,
                    WEnum::Unknown(bits) => Panel::from_bits_truncate(bits),
                };
                with_states(&surface, |states| {
                    states
                        .data_map
                        .get_or_insert(|| PanelFlags(Cell::new(flags)))
                        .0
                        .set(flags);
                });
                let focused = state.seat.get_keyboard().unwrap().current_focus() == Some(surface);
                if focused && flags.contains(Panel::KeyOnlyIfNeeded) {
                    state.focus_top_window(SERIAL_COUNTER.next_serial());
                }
            }
            _ => return,
        }
        state.needs_redraw = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popover_arrow_faces_its_anchor_and_its_tip_points_at_the_anchor_centre_clamped_to_the_body()
     {
        let below = Rectangle::new((100, 60).into(), (300, 200).into());
        let inset = f64::from(POPOVER.radius + POPOVER.arrow_width / 2.0);
        let capsule = Rectangle::new((200, 20).into(), (40, 20).into());
        assert_eq!(facing(capsule, below), (Facing::Top, 120.0));
        let near_left = Rectangle::new((95, 20).into(), (10, 20).into());
        assert_eq!(facing(near_left, below), (Facing::Top, inset));
        let above = Rectangle::new((100, -300).into(), (300, 200).into());
        assert_eq!(facing(capsule, above), (Facing::Bottom, 120.0));
        let left_of = Rectangle::new((-400, -150).into(), (300, 200).into());
        assert_eq!(facing(capsule, left_of), (Facing::Right, 200.0 - inset));
        let right_of = Rectangle::new((300, 25).into(), (300, 200).into());
        assert_eq!(facing(capsule, right_of), (Facing::Left, inset));
        let narrow = Rectangle::new((210, 60).into(), (40, 200).into());
        assert_eq!(facing(capsule, narrow), (Facing::Top, 20.0));
    }
}
