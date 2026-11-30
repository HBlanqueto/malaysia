use std::time::{Duration, Instant};

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::Kind;
use smithay::backend::renderer::element::surface::{
    WaylandSurfaceRenderElement, render_elements_from_surface_tree,
};
use smithay::backend::renderer::gles::{GlesError, GlesRenderer, GlesTexture};
use smithay::backend::renderer::utils::draw_render_elements;
use smithay::backend::renderer::{Bind, Color32F, ExportMem, Frame, Offscreen, Renderer};
use smithay::desktop::{LayerMap, Space, layer_map_for_output};
use smithay::utils::{Logical, Physical, Point, Rectangle, Size, Transform};

use super::wallpapers;
use crate::protocols::focus::send_wallpaper;
use crate::state::State;

const POINTS_PER_TEXEL: i32 = 32;
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

pub struct Sample {
    width: i32,
    height: i32,
    rgba: Vec<u8>,
    taken: Instant,
}

fn texels(points: i32) -> i32 {
    (points + POINTS_PER_TEXEL - 1) / POINTS_PER_TEXEL
}

fn average(rgba: &[u8], width: i32, height: i32, frame: Rectangle<i32, Logical>) -> Option<u32> {
    let left = frame.loc.x.div_euclid(POINTS_PER_TEXEL).clamp(0, width);
    let top = frame.loc.y.div_euclid(POINTS_PER_TEXEL).clamp(0, height);
    let right = texels(frame.loc.x + frame.size.w).clamp(left, width);
    let bottom = texels(frame.loc.y + frame.size.h).clamp(top, height);
    let count = ((right - left) * (bottom - top)) as u32;
    if count == 0 {
        return None;
    }
    let mut sums = [0u32; 3];
    for row in top..bottom {
        let start = ((row * width + left) * 4) as usize;
        let end = ((row * width + right) * 4) as usize;
        for texel in rgba[start..end].as_chunks::<4>().0 {
            for (sum, &channel) in sums.iter_mut().zip(texel) {
                *sum += u32::from(channel);
            }
        }
    }
    let [red, green, blue] = sums.map(|sum| (sum + count / 2) / count);
    Some(red << 16 | green << 8 | blue)
}

fn sample(
    renderer: &mut GlesRenderer,
    layers: &LayerMap,
    output: Size<i32, Logical>,
) -> Result<Option<Sample>, GlesError> {
    let scale = 1.0 / f64::from(POINTS_PER_TEXEL);
    let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> = wallpapers(layers)
        .flat_map(|(surface, geometry)| {
            let location: Point<i32, Physical> = geometry.loc.to_physical_precise_round(scale);
            render_elements_from_surface_tree(
                renderer,
                surface,
                location,
                scale,
                1.0,
                Kind::Unspecified,
            )
        })
        .collect();
    if elements.is_empty() {
        return Ok(None);
    }
    let (width, height) = (texels(output.w), texels(output.h));
    let mut texture: GlesTexture =
        renderer.create_buffer(Fourcc::Abgr8888, Size::from((width, height)))?;
    let mut framebuffer = renderer.bind(&mut texture)?;
    let whole = Rectangle::from_size(Size::from((width, height)));
    let mut frame = renderer.render(
        &mut framebuffer,
        Size::from((width, height)),
        Transform::Normal,
    )?;
    frame.clear(Color32F::BLACK, &[whole])?;
    draw_render_elements::<GlesRenderer, _, _>(&mut frame, scale, &elements, &[whole])?;
    drop(frame.finish()?);
    let mapping = renderer.copy_framebuffer(
        &framebuffer,
        Rectangle::from_size(Size::from((width, height))),
        Fourcc::Abgr8888,
    )?;
    let rgba = renderer.map_texture(&mapping)?.to_vec();
    Ok(Some(Sample {
        width,
        height,
        rgba,
        taken: Instant::now(),
    }))
}

impl State {
    pub fn tint_windows(&mut self) {
        let fresh = |sample: &Sample| sample.taken.elapsed() < SAMPLE_INTERVAL;
        if self.wallpaper_changed && !self.wallpaper_sample.as_ref().is_some_and(fresh) {
            self.wallpaper_changed = false;
            let output = self.desktops[self.current_desktop]
                .output_geometry(&self.output)
                .map_or_else(Size::default, |geometry| geometry.size);
            let layers = layer_map_for_output(&self.output);
            match sample(self.backend.renderer(), &layers, output) {
                Ok(sample) => self.wallpaper_sample = sample,
                Err(error) => tracing::warn!(%error, "wallpaper sample failed"),
            }
        }
        let Some(sample) = &self.wallpaper_sample else {
            return;
        };
        for (window, frame) in self.desktops.iter().flat_map(|desktop| {
            desktop
                .elements()
                .filter_map(|window| Some((window, Space::element_geometry(desktop, window)?)))
        }) {
            if let (Some(toplevel), Some(rgb)) = (
                window.toplevel(),
                average(&sample.rgba, sample.width, sample.height, frame),
            ) {
                send_wallpaper(toplevel.wl_surface(), rgb);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_is_the_mean_of_the_texels_a_frame_touches_and_nothing_off_the_wallpaper() {
        let rgba = [
            [10, 20, 30, 255],
            [30, 40, 50, 255],
            [50, 60, 70, 255],
            [200, 200, 200, 255],
        ]
        .concat();
        let frame = |x, width| Rectangle::new((x, 0).into(), (width, 10).into());
        assert_eq!(average(&rgba, 2, 2, frame(0, 33)), Some(0x141E28));
        assert_eq!(average(&rgba, 2, 2, frame(-40, 60)), Some(0x0A141E));
        assert_eq!(average(&rgba, 2, 2, frame(64, 10)), None);
    }
}
