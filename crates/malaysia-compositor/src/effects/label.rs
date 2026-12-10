use std::cell::RefCell;
use std::fmt::Write;
use std::thread::{self, JoinHandle};

use cosmic_text::{
    Align, Attrs, Buffer, Color, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics,
    Shaping, SwashCache, Weight, Wrap,
};
use ctappearance::traffic::button_rect;
use ctdesign::{Font, Rgba, TITLEBAR};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::texture::{TextureBuffer, TextureRenderElement};
use smithay::backend::renderer::element::utils::{CropRenderElement, RescaleRenderElement};
use smithay::backend::renderer::element::{Id, Kind};
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Physical, Point, Rectangle, Size, Transform};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::{XdgToplevelSurfaceData, XdgToplevelSurfaceRoleAttributes};

use super::{Badge, Cut, Effects, pixels};
use crate::state::Element;
use crate::windows::frame::Window;
use crate::workspaces::desktops::MAX_DESKTOPS;

const DESKTOP: &str = "Desktop";
const JOINED: &str = " and ";
const NO_WINDOWS: &str = "No Available Windows";

pub enum Name<'a> {
    Desktop(usize),
    App(&'a WlSurface),
    Split(&'a WlSurface, &'a WlSurface),
}

pub struct Text {
    texture: TextureBuffer<GlesTexture>,
    size: Size<i32, Logical>,
    pub pixels: Size<i32, Physical>,
}

#[derive(Default)]
struct Label {
    text: String,
    made_for: Option<(i32, f64, Rgba)>,
    drawn: Option<Text>,
}

#[derive(Default)]
struct BarTitle(RefCell<Label>);

struct Fonts {
    loading: Option<JoinHandle<FontSystem>>,
    system: Option<FontSystem>,
    cache: SwashCache,
}

pub struct Labels {
    fonts: Fonts,
    names: [[Label; MAX_DESKTOPS + 1]; 2],
    title: Label,
    empty: Label,
}

fn fit(pixels: i32, scale: f64) -> (i32, i32) {
    let logical = (f64::from(pixels) / scale).ceil() as i32;
    (logical, (f64::from(logical) * scale).round() as i32)
}

fn names_desktop(text: &str, number: usize) -> bool {
    text.strip_prefix(DESKTOP)
        .and_then(|rest| rest.trim_start().parse().ok())
        == Some(number)
}

fn names_pair(text: &str, left: &str, right: &str) -> bool {
    text.strip_prefix(left)
        .and_then(|rest| rest.strip_prefix(JOINED))
        == Some(right)
}

pub fn with_text<T>(
    surface: &WlSurface,
    pick: fn(&XdgToplevelSurfaceRoleAttributes) -> Option<&str>,
    then: impl FnOnce(&str) -> T,
) -> Option<T> {
    with_states(surface, |states| {
        let data = states
            .data_map
            .get::<XdgToplevelSurfaceData>()?
            .lock()
            .unwrap();
        pick(&data).filter(|text| !text.is_empty()).map(then)
    })
}

fn copy_text(
    label: &mut Label,
    surface: &WlSurface,
    pick: fn(&XdgToplevelSurfaceRoleAttributes) -> Option<&str>,
) -> Option<()> {
    with_text(surface, pick, |text| {
        if label.text != text {
            label.text.clear();
            label.text.push_str(text);
            label.made_for = None;
        }
    })
}

pub fn app_id(data: &XdgToplevelSurfaceRoleAttributes) -> Option<&str> {
    data.app_id.as_deref()
}

fn app_name(data: &XdgToplevelSurfaceRoleAttributes) -> Option<&str> {
    data.app_id
        .as_deref()
        .filter(|app_id| !app_id.is_empty())
        .or(data.title.as_deref())
}

pub fn centred(size: Size<i32, Physical>, area: Rectangle<i32, Physical>) -> Point<i32, Physical> {
    area.loc + Point::from(((area.size.w - size.w) / 2, (area.size.h - size.h) / 2))
}

fn blend(pixels: &mut [u8], width: i32, height: i32, (x, y): (i32, i32), color: Color) {
    if !(0..width).contains(&x) || !(0..height).contains(&y) {
        return;
    }
    let alpha = u32::from(color.a());
    let at = 4 * (y * width + x) as usize;
    for (channel, source) in
        pixels[at..at + 4]
            .iter_mut()
            .zip([color.r(), color.g(), color.b(), 255])
    {
        let source = u32::from(source) * alpha / 255;
        *channel = (source + u32::from(*channel) * (255 - alpha) / 255) as u8;
    }
}

impl Fonts {
    fn draw(
        &mut self,
        renderer: &mut GlesRenderer,
        text: &str,
        font: Font,
        color: Rgba,
        limit: i32,
        scale: f64,
    ) -> Option<Text> {
        let system = self
            .system
            .get_or_insert_with(|| self.loading.take().unwrap().join().unwrap());
        if system.db().is_empty() {
            return None;
        }
        let line_height = font.line_height as f32 * scale as f32;
        let mut buffer = Buffer::new(
            system,
            Metrics::new(font.size as f32 * scale as f32, line_height),
        );
        buffer.set_wrap(Wrap::None);
        buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        buffer.set_size(Some(limit as f32), None);
        let attrs = Attrs::new()
            .family(Family::Name(font.family))
            .weight(Weight(font.weight));
        buffer.set_text(text, &attrs, Shaping::Advanced, Some(Align::Left));
        buffer.shape_until_scroll(system, false);
        let width = buffer.layout_runs().next()?.line_w.ceil() as i32;
        if width <= 0 {
            return None;
        }
        let (logical_w, pixel_w) = fit(width, scale);
        let (logical_h, pixel_h) = fit(line_height.ceil() as i32, scale);
        let offset = (pixel_w - width) / 2;
        let mut pixels = vec![0; 4 * (pixel_w * pixel_h) as usize];
        let [r, g, b, _] = color.to_rgba8();
        buffer.draw(
            system,
            &mut self.cache,
            Color::rgb(r, g, b),
            |x, y, _, _, color| blend(&mut pixels, pixel_w, pixel_h, (x + offset, y), color),
        );
        let texture = TextureBuffer::from_memory(
            renderer,
            &pixels,
            Fourcc::Abgr8888,
            (pixel_w, pixel_h),
            false,
            1,
            Transform::Normal,
            None,
        )
        .inspect_err(|error| tracing::warn!(%error, "label upload failed"))
        .ok()?;
        Some(Text {
            texture,
            size: (logical_w, logical_h).into(),
            pixels: (pixel_w, pixel_h).into(),
        })
    }

    fn refresh<'a>(
        &mut self,
        label: &'a mut Label,
        renderer: &mut GlesRenderer,
        font: Font,
        color: Rgba,
        limit: i32,
        scale: f64,
    ) -> Option<&'a Text> {
        let wanted = Some((limit, scale, color));
        if label.made_for != wanted {
            label.made_for = wanted;
            label.drawn = self.draw(renderer, &label.text, font, color, limit, scale);
        }
        label.drawn.as_ref()
    }

    fn title<'a>(
        &mut self,
        label: &'a mut Label,
        renderer: &mut GlesRenderer,
        surface: &WlSurface,
        (font, color): (Font, Rgba),
        limit: i32,
        scale: f64,
    ) -> Option<&'a Text> {
        copy_text(label, surface, |data| data.title.as_deref())?;
        self.refresh(label, renderer, font, color, limit, scale)
    }
}

impl Labels {
    pub fn new() -> Labels {
        Labels {
            fonts: Fonts {
                loading: Some(thread::spawn(FontSystem::new)),
                system: None,
                cache: SwashCache::new(),
            },
            names: Default::default(),
            title: Label::default(),
            empty: Label {
                text: NO_WINDOWS.to_owned(),
                ..Label::default()
            },
        }
    }

    pub fn desktop_name(
        &mut self,
        renderer: &mut GlesRenderer,
        index: usize,
        name: Name,
        grown: bool,
        limit: i32,
        scale: f64,
    ) -> Option<&Text> {
        let font = if grown {
            ctdesign::SPACES_EXPANDED_LABEL_FONT
        } else {
            ctdesign::SPACES_LABEL_FONT
        };
        let label = &mut self.names[usize::from(grown)][index];
        match name {
            Name::Desktop(number) if !names_desktop(&label.text, number) => {
                label.text.clear();
                let _ = write!(label.text, "{DESKTOP} {number}");
                label.made_for = None;
            }
            Name::Desktop(_) => {}
            Name::App(surface) => copy_text(label, surface, app_name)?,
            Name::Split(left, right) => with_text(left, app_name, |left| {
                with_text(right, app_name, |right| {
                    if !names_pair(&label.text, left, right) {
                        label.text.clear();
                        let _ = write!(label.text, "{left}{JOINED}{right}");
                        label.made_for = None;
                    }
                })
            })??,
        }
        self.fonts.refresh(
            label,
            renderer,
            font,
            ctdesign::SPACES_LABEL_COLOR,
            limit,
            scale,
        )
    }
}

impl Text {
    pub fn element(
        &self,
        location: Point<i32, Physical>,
        clip: Rectangle<i32, Physical>,
        opacity: f32,
        scale: f64,
    ) -> Option<Element> {
        CropRenderElement::from_element(self.placed(location, opacity), scale, clip)
            .map(Element::Text)
    }

    fn placed(
        &self,
        location: Point<i32, Physical>,
        opacity: f32,
    ) -> TextureRenderElement<GlesTexture> {
        let source = Rectangle::from_size(Size::from((self.pixels.w, self.pixels.h)).to_f64());
        TextureRenderElement::from_texture_buffer(
            location.to_f64(),
            &self.texture,
            Some(opacity),
            Some(source),
            Some(self.size),
            Kind::Unspecified,
        )
    }
}

impl Effects {
    pub fn push_title(
        &self,
        renderer: &mut GlesRenderer,
        surface: &WlSurface,
        window: Rectangle<i32, Physical>,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        self.push_capsule(&self.capsule, window, 1.0, scale, frame, |labels, limit| {
            labels.fonts.title(
                &mut labels.title,
                renderer,
                surface,
                (
                    ctdesign::EXPANSION_TITLE_FONT,
                    ctdesign::EXPANSION_TITLE_COLOR,
                ),
                limit,
                scale,
            )
        });
    }

    pub fn push_caption(
        &self,
        renderer: &mut GlesRenderer,
        window: &Window,
        bounds: Rectangle<i32, Physical>,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        let mut caption = window
            .user_data()
            .get_or_insert(|| RefCell::new(Label::default()))
            .borrow_mut();
        let mut labels = self.labels.borrow_mut();
        let Some(text) = labels.fonts.title(
            &mut caption,
            renderer,
            window.toplevel().unwrap().wl_surface(),
            (
                ctdesign::EXPANSION_TITLE_FONT,
                ctdesign::EXPANSION_CAPTION_COLOR,
            ),
            bounds.size.w,
            scale,
        ) else {
            return;
        };
        let gap = pixels(f64::from(ctdesign::SPACES_LABEL_GAP), scale);
        let location = Point::from((
            bounds.loc.x + (bounds.size.w - text.pixels.w) / 2,
            bounds.loc.y + bounds.size.h + gap,
        ));
        frame.extend(text.element(location, Rectangle::new(location, text.pixels), 1.0, scale));
    }

    pub(super) fn push_bar_title(
        &self,
        renderer: &mut GlesRenderer,
        window: &Window,
        bar: Rectangle<i32, Physical>,
        cut: &Cut,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        let (x, _, diameter) = button_rect(TITLEBAR.buttons.order.len() - 1);
        let left = x + diameter + f64::from(ctdesign::TITLEBAR_EXPANDED_TITLE_GAP);
        let right = f64::from(window.geometry().size.w) - f64::from(ctdesign::TITLEBAR_PADDING_X);
        let limit = ((right - left) * scale) as i32;
        if limit <= 0 {
            return;
        }
        let mut title = window
            .user_data()
            .get_or_insert(BarTitle::default)
            .0
            .borrow_mut();
        let mut labels = self.labels.borrow_mut();
        let Some(text) = labels.fonts.title(
            &mut title,
            renderer,
            window.toplevel().unwrap().wl_surface(),
            (TITLEBAR.font, self.bar.look.title(cut.main)),
            limit,
            scale,
        ) else {
            return;
        };
        let top = f64::from(TITLEBAR.thickness - TITLEBAR.font.line_height) / 2.0;
        let location =
            bar.loc + Point::<f64, Logical>::from((left, top)).to_physical_precise_round(scale);
        let scaled =
            RescaleRenderElement::from_element(text.placed(location, 1.0), bar.loc, cut.expansion);
        frame.extend(CropRenderElement::from_element(scaled, scale, bar).map(Element::BarTitle));
    }

    pub fn push_no_windows(
        &self,
        renderer: &mut GlesRenderer,
        area: Rectangle<i32, Physical>,
        opacity: f32,
        scale: f64,
        frame: &mut Vec<Element>,
    ) {
        self.push_capsule(
            &self.no_windows,
            area,
            opacity,
            scale,
            frame,
            |labels, limit| {
                labels.fonts.refresh(
                    &mut labels.empty,
                    renderer,
                    ctdesign::EXPANSION_TITLE_FONT,
                    ctdesign::EXPANSION_TITLE_COLOR,
                    limit,
                    scale,
                )
            },
        );
    }

    fn push_capsule(
        &self,
        id: &Id,
        area: Rectangle<i32, Physical>,
        opacity: f32,
        scale: f64,
        frame: &mut Vec<Element>,
        text: impl FnOnce(&mut Labels, i32) -> Option<&Text>,
    ) {
        let padding = pixels(f64::from(ctdesign::EXPANSION_TITLE_PADDING), scale);
        let limit = area.size.w - 2 * padding;
        if limit <= 0 {
            return;
        }
        let mut labels = self.labels.borrow_mut();
        let Some(text) = text(&mut labels, limit) else {
            return;
        };
        let height = pixels(f64::from(ctdesign::EXPANSION_TITLE_HEIGHT), scale);
        let size = Size::from(((text.pixels.w + 2 * padding).min(area.size.w), height));
        let capsule = Rectangle::new(centred(size, area), size);
        frame.extend(text.element(centred(text.pixels, capsule), area, opacity, scale));
        let mut badge = Badge::new(
            id.clone(),
            self.shape(capsule, height as f32 / 2.0),
            ctdesign::EXPANSION_TITLE_FILL.premultiplied(),
            Rgba::TRANSPARENT.premultiplied(),
            0.0,
            0.0,
            self.badge.clone(),
        );
        badge.opacity = opacity;
        frame.push(Element::Badge(badge));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_texture_holds_its_text_and_maps_one_to_one_onto_physical_pixels_at_every_scale() {
        for scale in [1.0, 1.25, 1.5, 5.0 / 3.0, 1.75, 2.0, 2.25, 2.5, 3.0] {
            for needed in 1..300 {
                let (logical, physical) = fit(needed, scale);
                assert!(physical >= needed, "{scale} {needed}");
                assert!(
                    f64::from(physical - needed) < scale + 0.5,
                    "{scale} {needed}"
                );
                let drawn = (f64::from(logical) * scale + 7.0).round() as i32 - 7;
                assert_eq!(drawn, physical, "{scale} {needed}");
            }
        }
    }
}
