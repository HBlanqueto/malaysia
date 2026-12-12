mod badge;
mod bar;
mod blur;
mod clip;
mod corner;
mod label;
mod lines;
mod shaded;
mod shadow;
mod strip;

use std::cell::{RefCell, RefMut};

use limitless::server::effects::limitless_effects_v1::limitless_scroll_edge_effect_v1::Edge;
use limitless::server::effects::limitless_effects_v1::limitless_visual_effect_v1::Material as Wire;
use smithay::backend::renderer::element::solid::SolidColorRenderElement;
use smithay::backend::renderer::element::surface::{
    WaylandSurfaceRenderElement, render_elements_from_surface_tree,
};
use smithay::backend::renderer::element::utils::{CropRenderElement, RescaleRenderElement};
use smithay::backend::renderer::element::{Element as _, Id, Kind};
use smithay::backend::renderer::gles::{GlesError, GlesPixelProgram, GlesRenderer, GlesTexProgram};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::desktop::utils::bbox_from_surface_tree;
use smithay::desktop::{LayerSurface, PopupKind, PopupManager};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{FrameExtents, Logical, Physical, Point, Rectangle, Size};
use smithay::wayland::compositor::{
    SurfaceData, TraversalAction, with_states, with_surface_tree_downward,
};

pub use badge::Badge;
pub use bar::Light;
pub use blur::Backdrop;
pub use blur::glass::Glass;
use clip::scaled_about;
pub use clip::{Clipped, round_edges};
pub use label::{Name, app_id, with_text};
pub use lines::Lines;
pub use shadow::Shadow;

use crate::protocols::effects::{self, MAX_RECTS};
use crate::protocols::window_style::{self, corner_radius};
use crate::state::Element;
use crate::windows::frame::{Window, shown};
use crate::windows::popover::appearing;
use crate::windows::sheet::{Presented, panel_effect, presenting, sheet_parent};
use bar::Bar;
use corner::Curve;
use label::Labels;
use lines::Lining;
use strip::Chrome;

pub struct Placement {
    pub geometry: Rectangle<i32, Logical>,
    pub desktop_offset: Point<i32, Physical>,
    pub expansion: f64,
    pub ringed: bool,
    pub title: Option<Title>,
    pub square: bool,
}

pub enum Title {
    Centred,
    Below,
}

pub struct Effects {
    clip: GlesTexProgram,
    lines: GlesPixelProgram,
    shadow: GlesPixelProgram,
    badge: GlesPixelProgram,
    bar: Bar,
    blur: Option<blur::Programs>,
    backdrop: Option<blur::Programs>,
    glass: Option<GlesTexProgram>,
    dark: bool,
    transparency_reduced: bool,
    curve: Curve,
    gap: Id,
    capsule: Id,
    no_windows: Id,
    split_handle: Id,
    strip: Chrome,
    labels: RefCell<Labels>,
    lines_scheme: ctdesign::FrameLines,
    shadow_scheme: ctdesign::WindowShadow,
    style: CommitCounter,
}

#[derive(Clone, Copy)]
pub struct Shape {
    bounds: Rectangle<i32, Physical>,
    radius: f32,
    curve: Curve,
    arrow: Arrow,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Arrow {
    pub tip: f32,
    pub height: f32,
    pub tip_radius: f32,
    pub fillet: f32,
    pub slope: f32,
    pub edge: f32,
}

impl Arrow {
    fn uniform(self) -> [f32; 4] {
        [self.tip, self.height, self.tip_radius, self.fillet]
    }
}

const SHEET_SHADOW: [ctdesign::BoxShadow; 2] = [
    ctdesign::GLASS_SHEET_LIGHT_SHADOW,
    ctdesign::GLASS_SHEET_DARK_SHADOW,
];

const POPOVER_SHADOW: [ctdesign::BoxShadow; 2] = [
    ctdesign::GLASS_POPOVER_LIGHT_SHADOW,
    ctdesign::GLASS_POPOVER_DARK_SHADOW,
];

const ALERT_SHADOW: [ctdesign::BoxShadow; 2] = [
    ctdesign::GLASS_ALERT_LIGHT_SHADOW,
    ctdesign::GLASS_ALERT_DARK_SHADOW,
];

const MENU_OUTLINE_DARK: [f32; 4] = ctdesign::GLASS_MENU_OUTLINE_DARK;

const MENU_LINING_DARK: Lining = Lining {
    outline: outside([MENU_OUTLINE_DARK[0], MENU_OUTLINE_DARK[1]]),
    side_outline: outside([MENU_OUTLINE_DARK[2], MENU_OUTLINE_DARK[3]]),
    inner_line: [0.0; 4],
    rim: ctdesign::GLASS_MENU_RIM_DARK,
};

const POPOVER_LINING_DARK: Lining = Lining {
    outline: outside(ctdesign::GLASS_POPOVER_OUTLINE_DARK),
    side_outline: outside(ctdesign::GLASS_POPOVER_OUTLINE_DARK),
    inner_line: [0.0; 4],
    rim: [
        ctdesign::GLASS_POPOVER_RIM_DARK[0],
        ctdesign::GLASS_POPOVER_RIM_DARK[1],
        0.0,
        0.0,
        0.0,
    ],
};

const fn outside([gain, offset]: [f32; 2]) -> [f32; 4] {
    [offset, offset, offset, 1.0 - gain]
}

#[derive(Clone, Copy, PartialEq)]
struct Look {
    size: Size<i32, Physical>,
    radius: f32,
    main: bool,
    shadow: ctdesign::BoxShadow,
    expansion: f64,
    style: CommitCounter,
    arrow: Arrow,
}

struct Drawn {
    lines: Id,
    shadow: Id,
    commit: CommitCounter,
    look: Option<Look>,
}

struct Regions {
    ids: [Id; MAX_RECTS],
    scroll_edge: Id,
    seen: Option<(CommitCounter, CommitCounter, CommitCounter)>,
    commit: CommitCounter,
}

struct Cut {
    window: Option<Shape>,
    expansion: f64,
    grown_from: Option<Point<i32, Physical>>,
    opacity: f32,
    blurred: bool,
    main: bool,
    commit: CommitCounter,
    arrow: Option<(Rectangle<i32, Logical>, Arrow)>,
}

struct DockPlate(Id);

fn drawn(data: &UserDataMap, look: Look) -> RefMut<'_, Drawn> {
    let mut drawn = data
        .get_or_insert(|| {
            RefCell::new(Drawn {
                lines: Id::new(),
                shadow: Id::new(),
                commit: CommitCounter::default(),
                look: None,
            })
        })
        .borrow_mut();
    if drawn.look != Some(look) {
        drawn.look = Some(look);
        drawn.commit.increment();
    }
    drawn
}

fn window_geometry(popup: &PopupKind) -> Rectangle<i32, Logical> {
    Some(popup.geometry())
        .filter(|geometry| !geometry.is_empty())
        .unwrap_or_else(|| bbox_from_surface_tree(popup.wl_surface(), (0, 0)))
}

fn pixels(points: f64, scale: f64) -> i32 {
    (points * scale).round().max(1.0) as i32
}

const CAPACITY_STEP: i32 = 256;

fn placed(
    rect: Rectangle<i32, Logical>,
    surface: Point<i32, Physical>,
    origin: Point<i32, Physical>,
    scale: f64,
    expansion: f64,
) -> Rectangle<i32, Physical> {
    let origin = origin.to_f64();
    let loc = surface.to_f64() + rect.loc.to_f64().to_physical(scale);
    round_edges(Rectangle::new(
        origin + (loc - origin).upscale(expansion),
        rect.size.to_f64().to_physical(scale).upscale(expansion),
    ))
}

fn clipped(
    area: Rectangle<i32, Physical>,
    clip: Rectangle<i32, Physical>,
) -> Option<Rectangle<i32, Physical>> {
    area.intersection(clip).filter(|area| !area.is_empty())
}

fn material_area(
    rect: Rectangle<i32, Logical>,
    surface: Point<i32, Physical>,
    origin: Point<i32, Physical>,
    clip: Rectangle<i32, Physical>,
    scale: f64,
    expansion: f64,
) -> Option<Rectangle<i32, Physical>> {
    clipped(placed(rect, surface, origin, scale, expansion), clip)
}

fn stepped(length: i32) -> i32 {
    (length + CAPACITY_STEP - 1) / CAPACITY_STEP * CAPACITY_STEP
}

fn soft_fade(edge: Edge) -> [f32; 4] {
    let metrics = ctdesign::SCROLL_EDGE;
    let length = (metrics.pocket_ramp + metrics.pocket_overrun) as f32;
    let veil = [
        metrics.pocket_veil_start as f32,
        metrics.compositor_veil as f32,
    ];
    match edge {
        Edge::Bottom => [length, 0.0, veil[0], veil[1]],
        _ => [0.0, length, veil[0], veil[1]],
    }
}

fn strip(edge: Edge, depth: i32, size: Size<i32, Logical>) -> Rectangle<i32, Logical> {
    let (down, across) = (depth.min(size.h), depth.min(size.w));
    match edge {
        Edge::Leading => Rectangle::new((0, 0).into(), (across, size.h).into()),
        Edge::Bottom => Rectangle::new((0, size.h - down).into(), (size.w, down).into()),
        Edge::Trailing => Rectangle::new((size.w - across, 0).into(), (across, size.h).into()),
        _ => Rectangle::new((0, 0).into(), (size.w, down).into()),
    }
}

fn solid(id: &Id, geometry: Rectangle<i32, Physical>, color: ctdesign::Rgba) -> Element {
    Element::Solid(SolidColorRenderElement::new(
        id.clone(),
        geometry,
        CommitCounter::default(),
        color.premultiplied(),
        Kind::Unspecified,
    ))
}

impl Effects {
    pub fn new(renderer: &mut GlesRenderer) -> Result<Effects, GlesError> {
        let blur = blur::compile(renderer)?;
        Ok(Effects {
            clip: clip::compile(renderer)?,
            lines: lines::compile(renderer)?,
            shadow: shadow::compile(renderer)?,
            badge: badge::compile(renderer)?,
            bar: Bar::new(renderer)?,
            backdrop: blur.clone(),
            glass: blur::glass::compile(renderer),
            blur,
            dark: false,
            transparency_reduced: false,
            curve: Curve::new(ctdesign::CORNER_WINDOW.smoothing),
            gap: Id::new(),
            capsule: Id::new(),
            no_windows: Id::new(),
            split_handle: Id::new(),
            strip: Chrome::new(),
            labels: RefCell::new(Labels::new()),
            lines_scheme: ctdesign::FRAME_LINES_LIGHT,
            shadow_scheme: ctdesign::WINDOW_SHADOW_LIGHT,
            style: CommitCounter::default(),
        })
    }

    pub fn restyle(&mut self, appearance: &ctappearance::Resolved) {
        let dark = appearance.scheme.is_dark();
        let transparency_reduced = appearance.reduce_transparency;
        (self.lines_scheme, self.shadow_scheme) = if dark {
            (ctdesign::FRAME_LINES_DARK, ctdesign::WINDOW_SHADOW_DARK)
        } else {
            (ctdesign::FRAME_LINES_LIGHT, ctdesign::WINDOW_SHADOW_LIGHT)
        };
        self.strip.ring_color = appearance.ring_accent;
        self.bar.look = bar::Look::new(appearance);
        self.dark = dark;
        self.transparency_reduced = transparency_reduced;
        self.backdrop = self.blur.clone().filter(|_| !transparency_reduced);
        self.style.increment();
    }

    fn material(&self, kind: effects::Kind) -> blur::Material {
        blur::material(kind, self.dark)
    }

    fn shape(&self, bounds: Rectangle<i32, Physical>, radius: f32) -> Shape {
        let (radius, curve) = self
            .curve
            .fit(radius, bounds.size.w.min(bounds.size.h) as f32 / 2.0);
        Shape {
            bounds,
            radius,
            curve,
            arrow: Arrow::default(),
        }
    }

    pub fn push_gap(&self, geometry: Rectangle<i32, Physical>, frame: &mut Vec<Element>) {
        frame.push(solid(&self.gap, geometry, ctdesign::DESKTOP_GAP_COLOR));
    }

    pub fn push_split_handle(
        &self,
        divider: Rectangle<f64, Physical>,
        active: bool,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        let size = Size::from((
            pixels(f64::from(ctdesign::SPLIT_HANDLE_WIDTH), scale),
            pixels(f64::from(ctdesign::SPLIT_HANDLE_HEIGHT), scale),
        ));
        let corner = divider.loc + (divider.size - size.to_f64()).downscale(2.0).to_point();
        let color = if active {
            ctdesign::SPLIT_HANDLE_ACTIVE
        } else {
            ctdesign::SPLIT_HANDLE_INACTIVE
        };
        let mut handle = Badge::new(
            self.split_handle.clone(),
            self.shape(
                Rectangle::new(corner.to_i32_round(), size),
                size.w as f32 / 2.0,
            ),
            color.premultiplied(),
            ctdesign::Rgba::TRANSPARENT.premultiplied(),
            0.0,
            0.0,
            self.badge.clone(),
        );
        handle.commit = usize::from(active).into();
        frame.push(Element::Badge(handle));
    }

    pub fn push_window(
        &self,
        renderer: &mut GlesRenderer,
        window: &Window,
        placement: Placement,
        scale: f64,
        main: bool,
        frame: &mut Vec<Element>,
    ) {
        let Placement {
            geometry,
            desktop_offset,
            expansion,
            ringed,
            title,
            square,
        } = placement;
        if geometry.size.w <= 0
            || geometry.size.h <= 0
            || !expansion.is_finite()
            || expansion <= 0.0
        {
            return;
        }
        let surface = window.toplevel().unwrap().wl_surface();
        if !shown(surface) {
            return;
        }
        let Presented {
            opacity,
            lift,
            scale: grown,
        } = presenting(window).unwrap_or(Presented {
            opacity: 1.0,
            lift: 0.0,
            scale: 1.0,
        });
        let expansion = expansion * grown;
        let centring = geometry
            .size
            .to_f64()
            .to_physical(scale)
            .upscale((1.0 - grown) / 2.0);
        let desktop_offset = desktop_offset
            + Point::from((
                centring.w.round() as i32,
                (centring.h - lift * scale).round() as i32,
            ));
        let location = (geometry.loc - window.geometry().loc).to_physical_precise_round(scale)
            + desktop_offset;
        let mut bounds: Rectangle<i32, Physical> = geometry.to_physical_precise_round(scale);
        bounds.loc += desktop_offset;
        bounds.size = bounds.size.to_f64().upscale(expansion).to_i32_round();
        let sheet = sheet_parent(window).is_some();
        let panel = sheet.then(|| panel_effect(window)).flatten();
        let radius = match (square, panel) {
            (true, _) => 0.0,
            (false, Some(panel)) => panel.radius as f32,
            _ => corner_radius(surface),
        };
        let shape = self.shape(bounds, radius * (scale * expansion) as f32);
        let width = pixels(f64::from(ctdesign::FRAME_LINE_WIDTH), scale);
        let window_shadow = match (panel.and_then(|panel| panel.kind), sheet, main) {
            (Some(effects::Kind::Material(Wire::Alert)), ..) => {
                ALERT_SHADOW[usize::from(self.dark)]
            }
            (_, true, _) => SHEET_SHADOW[usize::from(self.dark)],
            (_, _, true) => self.shadow_scheme.main,
            _ => self.shadow_scheme.inactive,
        };
        let drawn = drawn(
            window.user_data(),
            Look {
                size: shape.bounds.size,
                radius: shape.radius,
                main,
                shadow: window_shadow,
                expansion,
                style: self.style,
                arrow: Arrow::default(),
            },
        );
        let blurred = main && expansion == 1.0 && opacity == 1.0;
        let base = Cut {
            window: None,
            expansion: 1.0,
            grown_from: None,
            opacity,
            blurred,
            main,
            commit: drawn.commit,
            arrow: None,
        };
        self.push_popups(
            renderer,
            surface,
            (location, window.client_geometry().loc),
            &base,
            scale,
            frame,
        );
        let (outline, inner_line) = if main {
            (self.lines_scheme.outer, self.lines_scheme.inner)
        } else {
            (
                self.lines_scheme.outer_inactive,
                self.lines_scheme.inner_inactive,
            )
        };
        match title {
            Some(Title::Centred) => self.push_title(renderer, surface, shape.bounds, scale, frame),
            Some(Title::Below) => self.push_caption(renderer, window, shape.bounds, scale, frame),
            None => {}
        }
        if ringed {
            let offset = pixels(f64::from(ctdesign::EXPANSION_HOVER_RING_OFFSET), scale);
            let ring = shape.bounds + FrameExtents::new(offset, offset, offset, offset);
            frame.push(Element::Lines(Lines::new(
                self.strip.hover_ring.clone(),
                self.style,
                self.shape(ring, shape.radius + offset as f32),
                pixels(f64::from(ctdesign::EXPANSION_HOVER_RING_WIDTH), scale),
                Lining::plain(self.strip.ring_color, ctdesign::Rgba::TRANSPARENT),
                self.lines.clone(),
            )));
        }
        if !square {
            let mut lines = Lines::new(
                drawn.lines.clone(),
                drawn.commit,
                shape,
                width,
                Lining::plain(outline, inner_line),
                self.lines.clone(),
            );
            lines.opacity = opacity;
            frame.push(Element::Lines(lines));
        }
        let cut = Cut {
            window: Some(shape),
            expansion,
            grown_from: None,
            opacity,
            blurred,
            main,
            commit: drawn.commit,
            arrow: None,
        };
        self.push_bar(renderer, window, location, &cut, scale, frame);
        self.push_tree(renderer, surface, location, &cut, scale, frame);
        if square {
            return;
        }
        let shadow_scale = scale * expansion;
        let mut shadow = Shadow::new(
            drawn.shadow.clone(),
            drawn.commit,
            shape,
            width,
            shadow::scaled(window_shadow, shadow_scale),
            ctdesign::WINDOW_SHADOW_SPREAD * shadow_scale as f32,
            self.shadow.clone(),
        );
        shadow.opacity *= opacity;
        frame.push(Element::Shadow(shadow));
    }

    pub fn push_layer_popups(
        &self,
        renderer: &mut GlesRenderer,
        layer: &LayerSurface,
        location: Point<i32, Physical>,
        opacity: f32,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        let base = Cut {
            window: None,
            expansion: 1.0,
            grown_from: None,
            opacity,
            blurred: true,
            main: true,
            commit: CommitCounter::default(),
            arrow: None,
        };
        self.push_popups(
            renderer,
            layer.wl_surface(),
            (location, Point::default()),
            &base,
            scale,
            frame,
        );
    }

    pub fn push_dock(
        &self,
        layer: &LayerSurface,
        location: Point<i32, Physical>,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        let Some(programs) = self.blur.as_ref().filter(|_| self.transparency_reduced) else {
            return;
        };
        with_states(layer.wl_surface(), |states| {
            let effect = effects::committed(states);
            let area = placed(effect.rects[0], location, location, scale, 1.0);
            if area.is_empty() {
                return;
            }
            let separator = placed(effect.rects[1], location, location, scale, 1.0);
            let start = (separator.loc - area.loc).to_f64();
            let end = start + separator.size.to_f64().to_point();
            let tone = usize::from(self.dark);
            frame.push(Element::Backdrop(Backdrop {
                id: states
                    .data_map
                    .get_or_insert(|| DockPlate(Id::new()))
                    .0
                    .clone(),
                commit: effect.commit,
                area,
                capacity: Size::from((stepped(area.size.w), stepped(area.size.h))),
                shape: self.shape(area, effect.radius as f32 * scale as f32),
                material: blur::DOCK[tone],
                trim: blur::Trim {
                    mark: [start.x, start.y, end.x, end.y].map(|edge| edge as f32),
                    ..blur::DOCK_TRIM[tone]
                },
                scale,
                programs: programs.clone(),
            }));
        });
    }

    fn push_popups(
        &self,
        renderer: &mut GlesRenderer,
        surface: &WlSurface,
        (location, geometry_loc): (Point<i32, Physical>, Point<i32, Logical>),
        base: &Cut,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        for (popup, popup_offset) in PopupManager::popups_for_surface(surface) {
            let offset = (geometry_loc + popup_offset - popup.geometry().loc)
                .to_physical_precise_round(scale);
            let appearing = appearing(&popup, popup_offset);
            let factor = appearing.map_or(1.0, |(factor, _)| factor);
            let geometry = window_geometry(&popup);
            let arrow = match &popup {
                PopupKind::Xdg(xdg) => window_style::arrow(xdg, scale * factor),
                _ => None,
            };
            let cut = Cut {
                window: None,
                expansion: factor,
                grown_from: appearing.map(|(_, anchor)| {
                    location + (geometry_loc + anchor).to_physical_precise_round(scale)
                }),
                opacity: base.opacity * factor.clamp(0.0, 1.0) as f32,
                blurred: base.blurred && factor >= 1.0,
                main: base.main,
                commit: base.commit,
                arrow: arrow.map(|arrow| (geometry, arrow)),
            };
            let (lines, shadow) = self
                .popup_frame(&popup, geometry, location + offset, &cut, scale)
                .unzip();
            frame.extend(lines.map(Element::Lines));
            self.push_tree(
                renderer,
                popup.wl_surface(),
                location + offset,
                &cut,
                scale,
                frame,
            );
            frame.extend(shadow.map(Element::Shadow));
        }
    }

    fn popup_frame(
        &self,
        popup: &PopupKind,
        geometry: Rectangle<i32, Logical>,
        surface: Point<i32, Physical>,
        cut: &Cut,
        scale: f64,
    ) -> Option<(Lines, Shadow)> {
        let bounds = placed(
            geometry,
            surface,
            cut.grown_from.unwrap_or(surface),
            scale,
            cut.expansion,
        );
        let arrow = cut.arrow.map(|(_, arrow)| arrow);
        let shadow_scale = scale * cut.expansion;
        let width = pixels(f64::from(ctdesign::FRAME_LINE_WIDTH), scale);
        with_states(popup.wl_surface(), |states| {
            let effect = effects::committed(states);
            let tooltip = effect.kind? == effects::Kind::Material(Wire::ToolTip);
            let inactive = Lining::plain(
                self.lines_scheme.outer_inactive,
                self.lines_scheme.inner_inactive,
            );
            let (lining, box_shadow) = match (arrow, self.dark) {
                (Some(_), true) => (POPOVER_LINING_DARK, POPOVER_SHADOW[1]),
                (Some(_), false) => (inactive, POPOVER_SHADOW[0]),
                (None, true) if !tooltip => (MENU_LINING_DARK, ctdesign::GLASS_MENU_DARK_SHADOW),
                (None, _) => (inactive, self.shadow_scheme.inactive),
            };
            let shape = Shape {
                arrow: arrow.unwrap_or_default(),
                ..self.shape(bounds, effect.radius as f32 * shadow_scale as f32)
            };
            let drawn = drawn(
                &states.data_map,
                Look {
                    size: bounds.size,
                    radius: shape.radius,
                    main: cut.main,
                    shadow: box_shadow,
                    expansion: cut.expansion,
                    style: self.style,
                    arrow: shape.arrow,
                },
            );
            let lines = Lines::new(
                drawn.lines.clone(),
                drawn.commit,
                shape,
                width,
                lining,
                self.lines.clone(),
            );
            let mut shadow = Shadow::new(
                drawn.shadow.clone(),
                drawn.commit,
                shape,
                width,
                shadow::scaled(box_shadow, shadow_scale),
                ctdesign::WINDOW_SHADOW_SPREAD * shadow_scale as f32,
                self.shadow.clone(),
            );
            shadow.opacity *= cut.opacity;
            Some((lines, shadow))
        })
    }

    fn push_tree(
        &self,
        renderer: &mut GlesRenderer,
        root: &WlSurface,
        location: Point<i32, Physical>,
        cut: &Cut,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        let mut tree = render_elements_from_surface_tree::<_, WaylandSurfaceRenderElement<_>>(
            renderer,
            root,
            location,
            scale,
            cut.opacity,
            Kind::Unspecified,
        )
        .into_iter()
        .peekable();
        with_surface_tree_downward(
            root,
            (),
            |_, _, _| TraversalAction::DoChildren(()),
            |surface, states, _| {
                let Some(element) =
                    tree.next_if(|element| element.id() == &Id::from_wayland_resource(surface))
                else {
                    return;
                };
                let geometry = element.geometry(scale.into());
                frame.push(match (cut.window, cut.grown_from) {
                    (Some(shape), _) => Element::Clipped(Clipped {
                        surface: element,
                        shape,
                        origin: shape.bounds.loc,
                        factor: cut.expansion,
                        program: self.clip.clone(),
                    }),
                    (None, Some(origin)) => Element::Rescaled(RescaleRenderElement::from_element(
                        element,
                        origin,
                        cut.expansion,
                    )),
                    (None, None) => Element::Surface(element),
                });
                self.push_regions(states, geometry, cut, scale, frame);
            },
            |_, _, _| true,
        );
    }

    fn push_regions(
        &self,
        states: &SurfaceData,
        surface: Rectangle<i32, Physical>,
        cut: &Cut,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        let effect = effects::committed(states);
        let scroll_edge = effects::committed_scroll_edge(states);
        let strip_edge = scroll_edge.edge.filter(|_| scroll_edge.depth > 0);
        if effect.kind.is_none() && strip_edge.is_none() {
            return;
        }
        let mut regions = states
            .data_map
            .get_or_insert(|| {
                RefCell::new(Regions {
                    ids: std::array::from_fn(|_| Id::new()),
                    scroll_edge: Id::new(),
                    seen: None,
                    commit: CommitCounter::default(),
                })
            })
            .borrow_mut();
        let seen = Some((effect.commit, scroll_edge.commit, cut.commit));
        if regions.seen != seen {
            regions.seen = seen;
            regions.commit.increment();
        }
        let material = effect.kind.map(|kind| self.material(kind));
        let (origin, clip) = cut.window.map_or_else(
            || {
                let origin = cut.grown_from.unwrap_or(surface.loc);
                (
                    origin,
                    round_edges(scaled_about(surface, origin, cut.expansion)),
                )
            },
            |window| (window.bounds.loc, window.bounds),
        );
        let size = surface.size.to_f64().to_logical(scale).to_i32_round();
        let strips = strip_edge.map(|edge| {
            let overrun = match scroll_edge.soft && !self.transparency_reduced {
                true => ctdesign::SCROLL_EDGE.pocket_overrun as i32,
                false => 0,
            };
            let rect = strip(edge, scroll_edge.depth + overrun, size);
            (
                rect,
                &regions.scroll_edge,
                Some(match scroll_edge.soft {
                    true => blur::Material {
                        fade: soft_fade(edge),
                        ..blur::SOFT_POCKET[usize::from(self.dark)]
                    },
                    false => blur::POCKET[usize::from(self.dark)],
                }),
                0,
                cut.expansion == 1.0,
                None,
            )
        });
        let style = match effect.kind {
            Some(effects::Kind::Glass(style)) => Some(style),
            _ => None,
        };
        let rects = effect
            .rects
            .into_iter()
            .zip(&regions.ids)
            .filter(|(rect, _)| !rect.is_empty());
        let effects =
            rects.map(|(rect, id)| (rect, id, material, effect.radius, cut.blurred, style));
        for (rect, id, material, radius, blurs, style) in effects.chain(strips) {
            let shorter = rect.size.w.min(rect.size.h) as f32;
            let glass = style
                .filter(|_| {
                    cut.expansion == 1.0
                        && (blur::glass::unblurred(shorter) || (cut.main && radius > 0))
                })
                .zip(self.glass.as_ref())
                .zip(self.blur.as_ref());
            if let Some(((style, program), programs)) = glass {
                let shape = self.shape(
                    placed(rect, surface.loc, origin, scale, 1.0),
                    radius as f32 * scale as f32,
                );
                let outset = blur::glass::outset(scale);
                let outsets = FrameExtents::new(outset, outset, outset, outset);
                frame.extend(clipped(shape.bounds + outsets, clip).map(|area| {
                    Element::Glass(Glass {
                        id: id.clone(),
                        commit: regions.commit,
                        area,
                        capacity: Size::from((stepped(area.size.w), stepped(area.size.h))),
                        shape,
                        scale,
                        look: blur::glass::look(
                            style,
                            self.dark,
                            self.transparency_reduced,
                            cut.main,
                            shorter,
                            effect.place,
                        ),
                        program: program.clone(),
                        blur: programs.blur.clone(),
                    })
                }));
                continue;
            }
            let (Some(material), Some(area)) = (
                material,
                material_area(rect, surface.loc, origin, clip, scale, cut.expansion),
            ) else {
                continue;
            };
            let shape = match cut.window {
                Some(window) if radius == 0 => window,
                _ => Shape {
                    arrow: cut
                        .arrow
                        .filter(|(geometry, _)| *geometry == rect)
                        .map(|(_, arrow)| arrow)
                        .unwrap_or_default(),
                    ..self.shape(area, radius as f32 * (scale * cut.expansion) as f32)
                },
            };
            let flat = material.flat(self.transparency_reduced);
            frame.extend(match (&self.backdrop, blurs && material.blur > 0.0) {
                (Some(programs), true) => Some(Element::Backdrop(Backdrop {
                    id: id.clone(),
                    commit: regions.commit,
                    area,
                    capacity: Size::from((stepped(area.size.w), stepped(area.size.h))),
                    shape,
                    material,
                    trim: blur::NO_TRIM,
                    scale,
                    programs: programs.clone(),
                })),
                _ if flat.a == 0.0 => None,
                _ => {
                    let mut veil = Badge::new(
                        id.clone(),
                        shape,
                        flat.premultiplied(),
                        ctdesign::Rgba::TRANSPARENT.premultiplied(),
                        0.0,
                        0.0,
                        self.badge.clone(),
                    );
                    veil.commit = regions.commit;
                    veil.opacity = cut.opacity;
                    CropRenderElement::from_element(veil, scale, area).map(Element::Veil)
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scroll_edge_strip_runs_the_whole_side_depth_deep_within_the_surface() {
        let size = Size::from((300, 200));
        let strips = [
            (Edge::Top, Rectangle::new((0, 0).into(), (300, 52).into())),
            (
                Edge::Leading,
                Rectangle::new((0, 0).into(), (52, 200).into()),
            ),
            (
                Edge::Bottom,
                Rectangle::new((0, 148).into(), (300, 52).into()),
            ),
            (
                Edge::Trailing,
                Rectangle::new((248, 0).into(), (52, 200).into()),
            ),
        ];
        for (edge, expected) in strips {
            assert_eq!(strip(edge, 52, size), expected);
        }
        assert_eq!(strip(Edge::Bottom, 500, size), Rectangle::from_size(size));
    }

    #[test]
    fn a_soft_edge_fades_toward_the_content_it_overhangs() {
        let [top_from_top, top_from_bottom, ..] = soft_fade(Edge::Top);
        let [bottom_from_top, bottom_from_bottom, ..] = soft_fade(Edge::Bottom);
        assert!(top_from_top == 0.0 && top_from_bottom > 0.0);
        assert!(bottom_from_top > 0.0 && bottom_from_bottom == 0.0);
    }

    #[test]
    fn a_material_rect_maps_surface_points_to_output_pixels_clipped_to_the_window() {
        let window = Rectangle::new((110, 220).into(), (300, 200).into());
        let surface = Point::from((100, 210));
        let tall = Rectangle::new((-10, 5).into(), (100, 500).into());
        assert_eq!(
            material_area(tall, surface, window.loc, window, 1.5, 1.0),
            Some(Rectangle::new((110, 220).into(), (125, 200).into()))
        );
        assert_eq!(
            material_area(Rectangle::default(), surface, window.loc, window, 1.5, 1.0),
            None
        );
        let seven = Rectangle::new((7, 0).into(), (11, 10).into());
        let screen = Rectangle::from_size((100, 100).into());
        assert_eq!(
            material_area(seven, Point::default(), Point::default(), screen, 1.5, 1.0),
            Some(Rectangle::new((11, 0).into(), (16, 15).into()))
        );
    }
}
