use std::cell::Cell;
use std::ops::Deref;

use ctappearance::traffic::{TrafficPointer, button_rect};
use ctdesign::{ButtonKind, TITLEBAR, WINDOW_RESIZE};
use smithay::backend::renderer::utils::with_renderer_surface_state;
use smithay::desktop::space::SpaceElement;
use smithay::desktop::{self, WindowSurfaceType};
use smithay::output::Output;
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State as ToplevelState;
use smithay::reexports::wayland_server::DisplayHandle;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{FrameExtents, IsAlive, Logical, Point, Rectangle, Size};
use smithay::wayland::compositor::{Cacheable, with_states};
use smithay::wayland::shell::xdg::ToplevelSurface;

use super::sheet::sheet_parent;
use super::tiling::size_limits;
use crate::protocols::window_style::{self, Panel};

pub const BAR: i32 = TITLEBAR.thickness as i32;

pub fn shown(surface: &WlSurface) -> bool {
    with_renderer_surface_state(surface, |state| state.buffer().is_some()).unwrap_or(false)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Window(desktop::Window);

#[derive(Clone, Copy, Default)]
pub struct KdeServerSide(pub bool);

#[derive(Default)]
struct BarRevealed(Cell<bool>);

impl Cacheable for KdeServerSide {
    fn commit(&mut self, _dh: &DisplayHandle) -> Self {
        *self
    }

    fn merge_into(self, into: &mut Self, _dh: &DisplayHandle) {
        *into = self;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Lights(Option<ButtonKind>),
    Bar,
    Edge(Point<i32, Logical>),
}

fn toward(position: f64, length: f64) -> i32 {
    let corner = f64::from(WINDOW_RESIZE.corner).min(length / 2.0);
    if position < corner {
        -1
    } else {
        i32::from(position >= length - corner)
    }
}

fn part(point: Point<f64, Logical>, frame: Size<f64, Logical>, resizable: bool) -> Option<Part> {
    if !Rectangle::from_size(frame).contains(point) {
        let edge = f64::from(WINDOW_RESIZE.edge);
        let reach = Rectangle::new(
            (-edge, -edge).into(),
            (frame.w + 2.0 * edge, frame.h + 2.0 * edge).into(),
        );
        return (resizable && reach.contains(point))
            .then(|| Part::Edge((toward(point.x, frame.w), toward(point.y, frame.h)).into()));
    }
    if point.y >= f64::from(BAR) {
        return None;
    }
    let order = TITLEBAR.buttons.order;
    let (left, top, diameter) = button_rect(0);
    let right = button_rect(order.len() - 1).0 + diameter;
    if !(left..right).contains(&point.x) || !(top..top + diameter).contains(&point.y) {
        return Some(Part::Bar);
    }
    let hit = (0..order.len()).find(|&index| {
        let left = button_rect(index).0;
        (left..left + diameter).contains(&point.x)
    });
    Some(Part::Lights(hit.map(|index| order[index].kind)))
}

impl Window {
    pub fn new(toplevel: ToplevelSurface) -> Window {
        Window(desktop::Window::new_wayland_window(toplevel))
    }

    pub fn reveal_bar(&self, revealed: bool) {
        let flag = self.user_data().get_or_insert(BarRevealed::default);
        flag.0.set(revealed);
    }

    pub fn bar(&self) -> i32 {
        let toplevel = self.toplevel().unwrap();
        let revealed = self
            .user_data()
            .get::<BarRevealed>()
            .is_some_and(|flag| flag.0.get());
        let decoration = toplevel.with_committed_state(|state| {
            state
                .filter(|state| {
                    revealed
                        || !state.states.contains(ToplevelState::Fullscreen)
                            && !state.states.contains(ToplevelState::TiledLeft)
                })
                .map(|state| state.decoration_mode)
        });
        let decorated = match decoration {
            Some(Some(mode)) => mode == Mode::ServerSide,
            Some(None) => with_states(toplevel.wl_surface(), |states| {
                states.cached_state.get::<KdeServerSide>().current().0
            }),
            None => false,
        };
        if decorated && sheet_parent(self).is_none() {
            BAR
        } else {
            0
        }
    }

    pub fn geometry(&self) -> Rectangle<i32, Logical> {
        self.client_geometry() + FrameExtents::new(0, 0, self.bar(), 0)
    }

    pub fn client_geometry(&self) -> Rectangle<i32, Logical> {
        self.0.geometry()
    }

    pub fn client_size(&self, frame: Size<i32, Logical>) -> Size<i32, Logical> {
        frame - Size::from((0, self.bar()))
    }

    pub fn panel(&self) -> Option<Panel> {
        window_style::panel(self.toplevel().unwrap().wl_surface())
    }

    pub fn resizable(&self) -> bool {
        let (min, max) = size_limits(self);
        min != max || max.is_empty()
    }

    pub fn lights(&self) -> &Cell<TrafficPointer> {
        self.user_data().get_or_insert(Cell::default)
    }

    pub fn part_at(&self, point: Point<f64, Logical>) -> Option<Part> {
        if self.bar() == 0 || self.client_geometry().is_empty() {
            return None;
        }
        let frame = self.geometry();
        part(
            point - frame.loc.to_f64(),
            frame.size.to_f64(),
            self.resizable(),
        )
        .filter(|_| {
            self.surface_under(
                point,
                WindowSurfaceType::POPUP | WindowSurfaceType::SUBSURFACE,
            )
            .is_none()
        })
    }
}

impl Deref for Window {
    type Target = desktop::Window;

    fn deref(&self) -> &desktop::Window {
        &self.0
    }
}

impl IsAlive for Window {
    fn alive(&self) -> bool {
        self.0.alive()
    }
}

impl SpaceElement for Window {
    fn geometry(&self) -> Rectangle<i32, Logical> {
        self.geometry()
    }

    fn bbox(&self) -> Rectangle<i32, Logical> {
        let bbox = SpaceElement::bbox(&self.0);
        if self.bar() == 0 {
            return bbox;
        }
        let edge = WINDOW_RESIZE.edge.ceil() as i32;
        bbox.merge(self.geometry() + FrameExtents::new(edge, edge, edge, edge))
    }

    fn is_in_input_region(&self, point: &Point<f64, Logical>) -> bool {
        self.part_at(*point).is_some() || self.0.is_in_input_region(point)
    }

    fn z_index(&self) -> u8 {
        self.0.z_index()
    }

    fn set_activate(&self, activated: bool) {
        self.0.set_activate(activated);
    }

    fn output_enter(&self, output: &Output, overlap: Rectangle<i32, Logical>) {
        self.0.output_enter(output, overlap);
    }

    fn output_leave(&self, output: &Output) {
        self.0.output_leave(output);
    }

    fn refresh(&self) {
        self.0.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> Option<Part> {
        part((x, y).into(), (400.0, 300.0).into(), true)
    }

    #[test]
    fn the_bar_holds_three_lights_with_gaps_and_ends_where_the_client_starts() {
        for (index, button) in TITLEBAR.buttons.order.iter().enumerate() {
            let (x, y, diameter) = button_rect(index);
            let light = Some(Part::Lights(Some(button.kind)));
            assert_eq!(at(x, y), light);
            assert_eq!(at(x + diameter - 0.1, y + diameter - 0.1), light);
            assert_eq!(at(x, y - 0.1), Some(Part::Bar));
        }
        let (x, y, diameter) = button_rect(0);
        assert_eq!(at(x + diameter, y), Some(Part::Lights(None)));
        assert_eq!(at(0.0, 0.0), Some(Part::Bar));
        assert_eq!(at(399.0, f64::from(BAR) - 0.1), Some(Part::Bar));
        assert_eq!(at(0.0, f64::from(BAR)), None);
        assert_eq!(at(399.0, 299.0), None);
    }

    #[test]
    fn the_edges_lie_outside_the_frame_turn_into_corners_near_its_ends_and_need_a_resizable_window()
    {
        let edge = |x, y| Some(Part::Edge((x, y).into()));
        let corner = f64::from(WINDOW_RESIZE.corner);
        assert_eq!(at(200.0, -1.0), edge(0, -1));
        assert_eq!(at(200.0, 300.0), edge(0, 1));
        assert_eq!(at(-1.0, 150.0), edge(-1, 0));
        assert_eq!(at(400.0, 150.0), edge(1, 0));
        assert_eq!(at(-1.0, corner - 1.0), edge(-1, -1));
        assert_eq!(at(400.0 - corner, -1.0), edge(1, -1));
        assert_eq!(at(corner - 1.0, 300.0), edge(-1, 1));
        assert_eq!(at(401.0, 301.0), edge(1, 1));
        assert_eq!(at(400.0 + f64::from(WINDOW_RESIZE.edge), 150.0), None);
        let narrow = Size::from((10.0, 300.0));
        assert_eq!(part((10.0, 150.0).into(), narrow, true), edge(1, 0));
        assert_eq!(part((10.0, 150.0).into(), narrow, false), None);
    }
}
