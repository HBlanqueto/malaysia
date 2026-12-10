use std::cell::Cell;

use smithay::utils::{FrameExtents, IsAlive, Logical, Point, Rectangle, Serial, Size};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::SurfaceCachedState;

use crate::state::State;
use crate::windows::frame::Window;
use crate::windows::placement::location;
use crate::windows::window_grab::{WindowGrab, acked};
use crate::workspaces::full_screen::is_full_screen;

const MARGIN: i32 = ctdesign::WINDOW_TILE_MARGIN;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tile {
    Fill,
    Center,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

pub const LEFT_RIGHT: &[Tile] = &[Tile::Left, Tile::Right];
pub const RIGHT_LEFT: &[Tile] = &[Tile::Right, Tile::Left];
pub const TOP_BOTTOM: &[Tile] = &[Tile::Top, Tile::Bottom];
pub const BOTTOM_TOP: &[Tile] = &[Tile::Bottom, Tile::Top];
pub const QUARTERS: &[Tile] = &[
    Tile::TopLeft,
    Tile::TopRight,
    Tile::BottomLeft,
    Tile::BottomRight,
];

type SavedFrame = Cell<Option<(Rectangle<i32, Logical>, Tile)>>;
type PendingMove = Cell<Option<(Serial, Point<i32, Logical>)>>;

fn tiled_frame(
    free: Rectangle<i32, Logical>,
    size: Size<i32, Logical>,
    tile: Tile,
) -> Rectangle<i32, Logical> {
    let margin = Size::from((MARGIN, MARGIN));
    let area = free - FrameExtents::new(MARGIN, MARGIN, MARGIN, MARGIN);
    let first = (area.size - margin) / 2;
    let second = area.size - first - margin;
    let second_loc = area.loc + first.to_point() + margin.to_point();
    let quarter = |right: bool, bottom: bool| {
        Rectangle::new(
            (
                if right { second_loc.x } else { area.loc.x },
                if bottom { second_loc.y } else { area.loc.y },
            )
                .into(),
            (
                if right { second.w } else { first.w },
                if bottom { second.h } else { first.h },
            )
                .into(),
        )
    };
    match tile {
        Tile::Fill => area,
        Tile::Center => Rectangle::new(location(free, size, Some(free), None), size),
        Tile::Left => Rectangle::new(area.loc, (first.w, area.size.h).into()),
        Tile::Right => Rectangle::new(
            (second_loc.x, area.loc.y).into(),
            (second.w, area.size.h).into(),
        ),
        Tile::Top => Rectangle::new(area.loc, (area.size.w, first.h).into()),
        Tile::Bottom => Rectangle::new(
            (area.loc.x, second_loc.y).into(),
            (area.size.w, second.h).into(),
        ),
        Tile::TopLeft => quarter(false, false),
        Tile::TopRight => quarter(true, false),
        Tile::BottomLeft => quarter(false, true),
        Tile::BottomRight => quarter(true, true),
    }
}

fn within_limits(
    size: Size<i32, Logical>,
    min: Size<i32, Logical>,
    max: Size<i32, Logical>,
) -> bool {
    let within = |length: i32, min: i32, max: i32| length >= min && (max == 0 || length <= max);
    within(size.w, min.w, max.w) && within(size.h, min.h, max.h)
}

pub fn size_limits(window: &Window) -> (Size<i32, Logical>, Size<i32, Logical>) {
    with_states(window.toplevel().unwrap().wl_surface(), |states| {
        let mut guard = states.cached_state.get::<SurfaceCachedState>();
        let cached = guard.current();
        (cached.min_size, cached.max_size)
    })
}

pub fn fits(window: &Window, size: Size<i32, Logical>) -> bool {
    let (min, max) = size_limits(window);
    within_limits(size, min, max)
}

impl State {
    pub fn tile(&mut self, tile: Tile) {
        if let Some((window, frame)) = self.tiling_target() {
            self.tile_window(&window, frame, tile);
        }
    }

    fn dragging_window(&self) -> bool {
        let pointer = self.seat.get_pointer().unwrap();
        pointer.with_grab(|_, grab| grab.is::<WindowGrab>()) == Some(true)
    }

    pub fn tile_together(&mut self, tiles: &[Tile]) {
        if self.dragging_window() {
            return;
        }
        let current = &self.desktops[self.current_desktop];
        let front: Vec<_> = current
            .elements()
            .rev()
            .filter(|window| {
                window.alive()
                    && window.toplevel().unwrap().parent().is_none()
                    && !is_full_screen(window)
            })
            .filter_map(|window| {
                let frame = current.element_geometry(window)?;
                (!frame.size.is_empty()).then(|| (window.clone(), frame))
            })
            .take(tiles.len())
            .collect();
        if front.len() > 1 {
            for ((window, frame), tile) in front.iter().zip(tiles) {
                self.tile_window(window, *frame, *tile);
            }
        }
    }

    fn tile_window(&mut self, window: &Window, frame: Rectangle<i32, Logical>, tile: Tile) {
        let Some(free) = self.work_area() else {
            return;
        };
        let target = tiled_frame(free, frame.size, tile);
        if !fits(window, window.client_size(target.size)) {
            return;
        }
        if tile != Tile::Center {
            let saved = window.user_data().get_or_insert(SavedFrame::default);
            let untiled = saved.get().map_or(frame, |(untiled, _)| untiled);
            saved.set(Some((untiled, tile)));
        }
        self.move_resize(window, target);
    }

    pub fn restore_tiled(&mut self) {
        if let Some((window, _)) = self.tiling_target() {
            self.restore_window(&window);
        }
    }

    pub fn restore_window(&mut self, window: &Window) {
        let Some((saved, _)) = window.user_data().get::<SavedFrame>().and_then(Cell::take) else {
            return;
        };
        self.move_resize(window, saved);
    }

    pub fn toggle_fill(&mut self) {
        if let Some((window, frame)) = self.tiling_target() {
            self.toggle_window_fill(&window, frame);
        }
    }

    pub fn toggle_window_fill(&mut self, window: &Window, frame: Rectangle<i32, Logical>) {
        let filled = self.work_area().is_some_and(|free| {
            let saved = window.user_data().get::<SavedFrame>().and_then(Cell::get);
            saved.is_some_and(|(_, tile)| tile == Tile::Fill)
                && tiled_frame(free, frame.size, Tile::Fill).loc == frame.loc
        });
        if filled {
            self.restore_window(window);
        } else {
            self.tile_window(window, frame, Tile::Fill);
        }
    }

    fn tiling_target(&self) -> Option<(Window, Rectangle<i32, Logical>)> {
        let window = self.top_window()?;
        self.tiling_frame(&window).map(|frame| (window, frame))
    }

    pub fn tiling_frame(&self, window: &Window) -> Option<Rectangle<i32, Logical>> {
        if self.dragging_window() || is_full_screen(window) {
            return None;
        }
        self.desktops[self.current_desktop]
            .element_geometry(window)
            .filter(|frame| !frame.size.is_empty())
    }

    fn move_resize(&mut self, window: &Window, target: Rectangle<i32, Logical>) {
        let pending = window.user_data().get_or_insert(PendingMove::default);
        let toplevel = window.toplevel().unwrap();
        let in_flight = pending.get().map(|(serial, _)| serial);
        if in_flight.is_some() || target.size != window.geometry().size {
            let size = window.client_size(target.size);
            toplevel.with_pending_state(|state| state.size = Some(size));
            if let Some(serial) = toplevel.send_pending_configure().or(in_flight) {
                pending.set(Some((serial, target.loc)));
                return;
            }
            toplevel.with_pending_state(|state| state.size = None);
        }
        self.desktops[self.current_desktop].relocate_element(window, target.loc);
        self.needs_redraw = true;
    }

    pub fn finish_move_resize(&mut self, window: &Window) {
        let Some(pending) = window.user_data().get::<PendingMove>() else {
            return;
        };
        let Some((serial, location)) = pending.get() else {
            return;
        };
        let toplevel = window.toplevel().unwrap();
        if !acked(toplevel, serial) {
            return;
        }
        for desktop in &mut self.desktops {
            desktop.relocate_element(window, location);
        }
        pending.set(None);
        toplevel.with_pending_state(|state| state.size = None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display() -> Rectangle<i32, Logical> {
        Rectangle::new((0, 0).into(), (1281, 801).into())
    }

    fn window() -> Size<i32, Logical> {
        (500, 300).into()
    }

    #[test]
    fn the_halves_share_an_odd_length_without_gap_or_overlap() {
        let free = display();
        let left = tiled_frame(free, window(), Tile::Left);
        let right = tiled_frame(free, window(), Tile::Right);
        let top = tiled_frame(free, window(), Tile::Top);
        let bottom = tiled_frame(free, window(), Tile::Bottom);
        assert_eq!(left.loc, (MARGIN, MARGIN).into());
        assert_eq!(left.loc.x + left.size.w + MARGIN, right.loc.x);
        assert_eq!(right.loc.x + right.size.w, free.size.w - MARGIN);
        assert_eq!(right.size.w - left.size.w, (free.size.w - 3 * MARGIN) % 2);
        assert_eq!(top.loc, (MARGIN, MARGIN).into());
        assert_eq!(top.loc.y + top.size.h + MARGIN, bottom.loc.y);
        assert_eq!(bottom.loc.y + bottom.size.h, free.size.h - MARGIN);
        assert_eq!(bottom.size.h - top.size.h, (free.size.h - 3 * MARGIN) % 2);
    }

    #[test]
    fn each_quarter_is_the_crossing_of_a_vertical_and_a_horizontal_half() {
        let free = display();
        let half = |tile| tiled_frame(free, window(), tile);
        let crossing = |column: Tile, row: Tile| {
            let (column, row) = (half(column), half(row));
            Rectangle::new(
                (column.loc.x, row.loc.y).into(),
                (column.size.w, row.size.h).into(),
            )
        };
        assert_eq!(half(Tile::TopLeft), crossing(Tile::Left, Tile::Top));
        assert_eq!(half(Tile::TopRight), crossing(Tile::Right, Tile::Top));
        assert_eq!(half(Tile::BottomLeft), crossing(Tile::Left, Tile::Bottom));
        assert_eq!(half(Tile::BottomRight), crossing(Tile::Right, Tile::Bottom));
    }

    #[test]
    fn a_target_below_the_minimum_or_above_a_set_maximum_is_refused_and_zero_means_no_limit() {
        let none = Size::from((0, 0));
        assert!(within_limits(window(), none, none));
        assert!(!within_limits(window(), (501, 0).into(), none));
        assert!(!within_limits(window(), none, (0, 299).into()));
        assert!(within_limits(
            window(),
            (500, 300).into(),
            (500, 300).into()
        ));
    }
}
