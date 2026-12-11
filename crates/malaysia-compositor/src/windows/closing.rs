use std::time::Duration;

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::texture::{TextureBuffer, TextureRenderElement};
use smithay::backend::renderer::element::utils::RescaleRenderElement;
use smithay::backend::renderer::element::{Element as _, Kind};
use smithay::backend::renderer::gles::{GlesError, GlesRenderer, GlesTexture};
use smithay::backend::renderer::utils::draw_render_elements;
use smithay::backend::renderer::{Bind, Color32F, Frame, Offscreen, Renderer};
use smithay::utils::{Logical, Physical, Point, Rectangle, Size, Transform};
use smithay::wayland::shell::xdg::ToplevelSurface;

use crate::effects::{Placement, round_edges};
use crate::state::{Element, State};
use crate::windows::frame::shown;
use crate::windows::sheet::{eased, is_alert, settle_presenting, sheet_parent};

pub struct Closing {
    texture: TextureBuffer<GlesTexture>,
    area: Rectangle<i32, Logical>,
    centre: Point<i32, Physical>,
    alert: bool,
    started: Duration,
}

impl Closing {
    fn running(&self, now: Duration) -> bool {
        let longest = match self.alert {
            true => ctdesign::GLASS_ALERT_DISMISS_MS,
            false => ctdesign::GLASS_SHEET_FADE_OUT_MS.max(ctdesign::GLASS_SHEET_SLIDE_OUT_MS),
        };
        now.saturating_sub(self.started).as_millis() < u128::from(longest)
    }

    pub fn element(&self, scale: f64, now: Duration) -> Element {
        let elapsed = now.saturating_sub(self.started);
        let (opacity, lift, factor) = match self.alert {
            true => {
                let dismissed = eased(
                    elapsed,
                    ctdesign::GLASS_ALERT_DISMISS_MS,
                    ctdesign::GLASS_ALERT_DISMISS_CURVE,
                );
                let factor = 1.0 + (ctdesign::GLASS_ALERT_START_SCALE - 1.0) * dismissed;
                (1.0 - dismissed, 0.0, factor)
            }
            false => {
                let faded = eased(
                    elapsed,
                    ctdesign::GLASS_SHEET_FADE_OUT_MS,
                    ctdesign::GLASS_SHEET_FADE_OUT_CURVE,
                );
                let slid = eased(
                    elapsed,
                    ctdesign::GLASS_SHEET_SLIDE_OUT_MS,
                    ctdesign::GLASS_SHEET_SLIDE_OUT_CURVE,
                );
                (1.0 - faded, ctdesign::GLASS_SHEET_OFFSET * slid, 1.0)
            }
        };
        let texture = TextureRenderElement::from_texture_buffer(
            self.area.loc.to_f64().to_physical(scale) - Point::from((0.0, f64::from(lift) * scale)),
            &self.texture,
            Some(opacity),
            None,
            Some(self.area.size),
            Kind::Unspecified,
        );
        Element::Closing(RescaleRenderElement::from_element(
            texture,
            self.centre,
            f64::from(factor),
        ))
    }
}

fn snapshot(
    renderer: &mut GlesRenderer,
    elements: &[Element],
    size: Size<i32, Physical>,
    scale: f64,
) -> Result<GlesTexture, GlesError> {
    let mut texture: GlesTexture =
        renderer.create_buffer(Fourcc::Abgr8888, Size::from((size.w, size.h)))?;
    let mut framebuffer = renderer.bind(&mut texture)?;
    let whole = Rectangle::from_size(size);
    let mut frame = renderer.render(&mut framebuffer, size, Transform::Normal)?;
    frame.clear(Color32F::TRANSPARENT, &[whole])?;
    draw_render_elements::<GlesRenderer, _, _>(&mut frame, scale, elements, &[whole])?;
    drop(frame.finish()?);
    drop(framebuffer);
    Ok(texture)
}

impl State {
    pub fn capture_closing(&mut self, surface: &ToplevelSurface) {
        if self.modal_motion_held() || !shown(surface.wl_surface()) {
            return;
        }
        let Some(window) = self.window_for_surface(surface.wl_surface()).cloned() else {
            return;
        };
        let geometry = self.desktops[self.current_desktop].element_geometry(&window);
        let (Some(_), Some(geometry)) = (sheet_parent(&window), geometry) else {
            return;
        };
        settle_presenting(&window);
        let scale = self.output.current_scale().fractional_scale();
        let mut elements = Vec::new();
        let (renderer, effects) = self.backend.renderer_and_effects();
        let placement = |desktop_offset| Placement {
            geometry,
            desktop_offset,
            expansion: 1.0,
            ringed: false,
            title: None,
            square: false,
        };
        effects.push_window(
            renderer,
            &window,
            placement(Point::default()),
            scale,
            false,
            &mut elements,
        );
        let Some(drawn) = elements
            .iter()
            .map(|element| element.geometry(scale.into()))
            .reduce(|area, other| area.merge(other))
            .filter(|area| !area.is_empty())
        else {
            return;
        };
        let logical = drawn.to_f64().to_logical(scale);
        let area = Rectangle::from_extremities(
            logical.loc.to_i32_floor(),
            (logical.loc + logical.size).to_i32_ceil(),
        );
        let texels = round_edges(area.to_f64().to_physical(scale));
        let bounds = geometry.to_physical_precise_round(scale);
        elements.clear();
        let at_origin = placement(texels.loc.upscale(-1));
        effects.push_window(renderer, &window, at_origin, scale, false, &mut elements);
        match snapshot(renderer, &elements, texels.size, scale) {
            Ok(texture) => self.closing.push(Closing {
                texture: TextureBuffer::from_texture(renderer, texture, 1, Transform::Normal, None),
                area,
                centre: bounds.loc + bounds.size.downscale(2).to_point(),
                alert: is_alert(&window),
                started: self.start_time.elapsed(),
            }),
            Err(error) => tracing::warn!(%error, "closing snapshot failed"),
        }
    }

    pub fn advance_closing(&mut self, now: Duration) {
        self.closing.retain(|closing| closing.running(now));
        self.needs_redraw |= !self.closing.is_empty();
    }
}
