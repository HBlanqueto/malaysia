use std::cell::RefCell;

use ctappearance::traffic::{ButtonVisual, TrafficInput, button_rect, rounded, visual};
use ctdesign::{
    ButtonKind, FocusPair, HAIRLINE, Rgba, TITLEBAR, TRAFFIC_GLYPHS, TRAFFIC_MARGIN,
    TRAFFIC_RING_WIDTH, TrafficLooks, Triangle,
};
use smithay::backend::renderer::element::solid::SolidColorRenderElement;
use smithay::backend::renderer::element::utils::CropRenderElement;
use smithay::backend::renderer::element::{Id, Kind};
use smithay::backend::renderer::gles::{
    GlesError, GlesPixelProgram, GlesRenderer, Uniform, UniformName, UniformType,
};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::utils::{Logical, Physical, Point, Rectangle, Size};

use super::shaded::Shaded;
use super::{Badge, Cut, Effects, Placement, material_area, pixels, placed};
use crate::state::Element;
use crate::windows::frame::Window;

const MINIMIZE_DISABLED: bool = true;

pub type Light = Shaded<18>;

type Corners = [(f32, f32); 3];

struct Ink {
    shapes: [Corners; 2],
    radius: f32,
}

pub struct Look {
    fill: Rgba,
    separator: Rgba,
    title: FocusPair,
    lights: TrafficLooks,
    glyphs_always_shown: bool,
}

pub struct Bar {
    pub look: Look,
    light: GlesPixelProgram,
    close: Ink,
    zoom: Ink,
}

struct Drawn {
    lights: [Id; 3],
    separator: Id,
    fill: Id,
    thumbnail: Id,
    seen: Option<(TrafficInput, CommitCounter)>,
    commit: CommitCounter,
}

impl Default for Drawn {
    fn default() -> Drawn {
        Drawn {
            lights: std::array::from_fn(|_| Id::new()),
            separator: Id::new(),
            fill: Id::new(),
            thumbnail: Id::new(),
            seen: None,
            commit: CommitCounter::default(),
        }
    }
}

fn arc_centres(triangle: &Triangle) -> Corners {
    rounded(triangle).map(|corner| {
        let (x, y) = corner.vertex;
        let (enter_x, enter_y) = (corner.enter.0 - x, corner.enter.1 - y);
        let (exit_x, exit_y) = (corner.exit.0 - x, corner.exit.1 - y);
        let reach = enter_x * enter_x + enter_y * enter_y;
        let share = reach / (reach + enter_x * exit_x + enter_y * exit_y);
        (
            x + (enter_x + exit_x) * share,
            y + (enter_y + exit_y) * share,
        )
    })
}

fn straight(color: Rgba) -> [f32; 4] {
    [color.r, color.g, color.b, color.a]
}

impl Look {
    pub fn new(appearance: &ctappearance::Resolved) -> Look {
        let surfaces = &appearance.surfaces;
        let line = surfaces.toolbar_line;
        Look {
            fill: surfaces.toolbar,
            separator: surfaces.window.mix(line, line.a),
            title: appearance.palette().row_title,
            lights: appearance.traffic_lights,
            glyphs_always_shown: appearance.differentiate_without_color,
        }
    }

    pub fn title(&self, focused: bool) -> Rgba {
        if focused {
            self.title.focused
        } else {
            self.title.unfocused
        }
    }
}

impl Bar {
    pub fn new(renderer: &mut GlesRenderer) -> Result<Bar, GlesError> {
        let light = renderer.compile_custom_pixel_shader(
            include_str!("light.frag"),
            &[
                UniformName::new("fill_0", UniformType::_4f),
                UniformName::new("fill_1", UniformType::_4f),
                UniformName::new("fill_2", UniformType::_4f),
                UniformName::new("fill_3", UniformType::_4f),
                UniformName::new("ring_0", UniformType::_4f),
                UniformName::new("ring_1", UniformType::_4f),
                UniformName::new("ring_2", UniformType::_4f),
                UniformName::new("halo", UniformType::_4f),
                UniformName::new("halo_blur", UniformType::_1f),
                UniformName::new("halo_drop", UniformType::_1f),
                UniformName::new("backdrop", UniformType::_4f),
                UniformName::new("metrics", UniformType::_3f),
                UniformName::new("press", UniformType::_2f),
                UniformName::new("glyph", UniformType::_4f),
                UniformName::new("glyph_radius", UniformType::_1f),
                UniformName::new("glyph_starts", UniformType::_4f),
                UniformName::new("glyph_middles", UniformType::_4f),
                UniformName::new("glyph_ends", UniformType::_4f),
            ],
        )?;
        let appearance = ctappearance::resolve(&Default::default(), None, false);
        Ok(Bar {
            look: Look::new(&appearance),
            light,
            close: Ink {
                shapes: std::array::from_fn(|index| {
                    let segment = TRAFFIC_GLYPHS.close[index];
                    [segment.a, segment.b, segment.b]
                }),
                radius: TRAFFIC_GLYPHS.stroke / 2.0,
            },
            zoom: Ink {
                shapes: std::array::from_fn(|index| arc_centres(&TRAFFIC_GLYPHS.zoom[index])),
                radius: TRAFFIC_GLYPHS.zoom_corner,
            },
        })
    }

    fn light(
        &self,
        id: Id,
        commit: CommitCounter,
        area: Rectangle<i32, Physical>,
        visual: &ButtonVisual,
        ink: &Ink,
    ) -> Light {
        let lights = &self.look.lights;
        let halo = if visual.lit {
            lights.halo.color
        } else {
            Rgba::TRANSPARENT
        };
        let [fill_0, fill_1, fill_2, fill_3] = visual.fill.map(straight);
        let [ring_0, ring_1, ring_2] = visual.ring.map(straight);
        let corners = |index: usize| {
            let [first, second] = ink.shapes.map(|shape| shape[index]);
            [first.0, first.1, second.0, second.1]
        };
        Shaded {
            id,
            commit,
            area,
            opacity: 1.0,
            program: self.light.clone(),
            uniforms: [
                Uniform::new("fill_0", fill_0),
                Uniform::new("fill_1", fill_1),
                Uniform::new("fill_2", fill_2),
                Uniform::new("fill_3", fill_3),
                Uniform::new("ring_0", ring_0),
                Uniform::new("ring_1", ring_1),
                Uniform::new("ring_2", ring_2),
                Uniform::new("halo", straight(halo)),
                Uniform::new("halo_blur", lights.halo.blur),
                Uniform::new("halo_drop", lights.halo.dy),
                Uniform::new("backdrop", straight(lights.backdrop)),
                Uniform::new(
                    "metrics",
                    [
                        TITLEBAR.buttons.diameter as f32,
                        TRAFFIC_MARGIN,
                        TRAFFIC_RING_WIDTH,
                    ],
                ),
                Uniform::new("press", [visual.scale, visual.dodge]),
                Uniform::new("glyph", straight(visual.glyph.unwrap_or(Rgba::TRANSPARENT))),
                Uniform::new("glyph_radius", ink.radius),
                Uniform::new("glyph_starts", corners(0)),
                Uniform::new("glyph_middles", corners(1)),
                Uniform::new("glyph_ends", corners(2)),
            ],
        }
    }
}

fn strip(window: &Window) -> Option<Rectangle<i32, Logical>> {
    let frame = window.geometry();
    let bar = window.bar();
    (bar > 0).then(|| Rectangle::new(frame.loc, (frame.size.w, bar).into()))
}

impl Effects {
    pub(super) fn push_bar(
        &self,
        renderer: &mut GlesRenderer,
        window: &Window,
        surface: Point<i32, Physical>,
        cut: &Cut,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        let (Some(shape), Some(strip)) = (cut.window, strip(window)) else {
            return;
        };
        let bounds = shape.bounds;
        let strip = placed(strip, surface, bounds.loc, scale, cut.expansion);
        let bottom = strip.loc.y + strip.size.h;
        let Some(bar) =
            Rectangle::from_extremities(bounds.loc, (bounds.loc.x + bounds.size.w, bottom))
                .intersection(bounds)
        else {
            return;
        };
        let look = &self.bar.look;
        let pointer = window.lights().get();
        let input = TrafficInput {
            focused: cut.main,
            group_hovered: pointer.hovered() || (cut.main && look.glyphs_always_shown),
            pressed: pointer.pressed_visual(),
            zoom_supported: window.resizable(),
            fullscreen: MINIMIZE_DISABLED,
        };
        let mut drawn = window
            .user_data()
            .get_or_insert(RefCell::<Drawn>::default)
            .borrow_mut();
        let seen = Some((input, cut.commit));
        if drawn.seen != seen {
            drawn.seen = seen;
            drawn.commit.increment();
        }
        let point_size = scale * cut.expansion;
        let margin = f64::from(TRAFFIC_MARGIN);
        for (index, visual) in visual(&look.lights, input).iter().enumerate() {
            let (x, y, diameter) = button_rect(index);
            let side = pixels(diameter + 2.0 * margin, point_size);
            let corner = Point::from((x - margin, y - margin)).upscale(point_size);
            let area = Rectangle::new(bar.loc + corner.to_i32_round(), Size::from((side, side)));
            let ink = match TITLEBAR.buttons.order[index].kind {
                ButtonKind::Maximize => &self.bar.zoom,
                _ => &self.bar.close,
            };
            let light =
                self.bar
                    .light(drawn.lights[index].clone(), drawn.commit, area, visual, ink);
            frame.extend(CropRenderElement::from_element(light, scale, bar).map(Element::Light));
        }
        self.push_bar_title(renderer, window, bar, cut, scale, frame);
        let line = pixels(f64::from(HAIRLINE), point_size);
        frame.push(Element::Solid(SolidColorRenderElement::new(
            drawn.separator.clone(),
            Rectangle::new((bar.loc.x, bottom - line).into(), (bar.size.w, line).into()),
            cut.commit,
            look.separator.premultiplied(),
            Kind::Unspecified,
        )));
        let mut fill = Badge::new(
            drawn.fill.clone(),
            shape,
            look.fill.premultiplied(),
            Rgba::TRANSPARENT.premultiplied(),
            0.0,
            0.0,
            self.badge.clone(),
        );
        fill.commit = cut.commit;
        frame.extend(CropRenderElement::from_element(fill, scale, bar).map(Element::Veil));
    }

    pub fn push_thumbnail_bar(
        &self,
        window: &Window,
        placement: &Placement,
        thumbnail: Rectangle<i32, Physical>,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        let origin = placement.desktop_offset;
        let surface = placement.geometry.loc.to_physical_precise_round(scale) + origin;
        let Some(area) = strip(window).and_then(|strip| {
            material_area(
                strip,
                surface,
                origin,
                thumbnail,
                scale,
                placement.expansion,
            )
        }) else {
            return;
        };
        let drawn = window
            .user_data()
            .get_or_insert(RefCell::<Drawn>::default)
            .borrow();
        frame.push(Element::Solid(SolidColorRenderElement::new(
            drawn.thumbnail.clone(),
            area,
            self.style,
            self.bar.look.fill.premultiplied(),
            Kind::Unspecified,
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zoom_arrow_is_the_triangle_of_its_arc_centres_grown_by_the_corner_radius() {
        for triangle in TRAFFIC_GLYPHS.zoom {
            for (index, (x, y)) in arc_centres(triangle).into_iter().enumerate() {
                let (vertex_x, vertex_y) = triangle.0[index];
                for other in [1, 2] {
                    let (end_x, end_y) = triangle.0[(index + other) % 3];
                    let (side_x, side_y) = (end_x - vertex_x, end_y - vertex_y);
                    let across = side_x * (y - vertex_y) - side_y * (x - vertex_x);
                    let distance = across.abs() / side_x.hypot(side_y);
                    assert!((distance - TRAFFIC_GLYPHS.zoom_corner).abs() < 1e-4);
                }
            }
        }
    }
}
