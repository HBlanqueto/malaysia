use std::cell::RefCell;

use ctdesign::{GlassRim, GlassSet};
use limitless::server::effects::limitless_effects_v1::limitless_glass_effect_v1::Style;
use smithay::backend::renderer::element::{Element, Id, RenderElement};
use smithay::backend::renderer::gles::{
    Capability, GlesError, GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform,
    UniformName, UniformType, UniformValue,
};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{Bind, BlitFrame, Frame, FrameContext, Texture, TextureFilter};
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{Buffer, Physical, Rectangle, Scale, Size};

use super::{on_framebuffer, sampled, texel, texture};
use crate::effects::Shape;

const FIRST_BIN_START: f32 = -8.0;
const BIN_POINTS: f32 = 0.5;
const PACKED_BINS: usize = 19;
const SENT_BINS: usize = PACKED_BINS.next_multiple_of(4);
const FRAME_UNIFORMS: usize = 10;
const LOOK_VECTORS: usize = 3 + (24 + 2 * SENT_BINS) / 4;

const UNIFORMS: [(&str, UniformType); FRAME_UNIFORMS + LOOK_VECTORS] = [
    ("texel", UniformType::_2f),
    ("valid", UniformType::_2f),
    ("frame_origin", UniformType::_2f),
    ("frame_across", UniformType::_2f),
    ("frame_down", UniformType::_2f),
    ("frame_size", UniformType::_2f),
    ("radius", UniformType::_1f),
    ("curve", UniformType::_4f),
    ("rise", UniformType::_1f),
    ("points", UniformType::_1f),
    ("lens", UniformType::_4f),
    ("face", UniformType::_4f),
    ("fill", UniformType::_4f),
    ("rim_angle_1_0", UniformType::_4f),
    ("rim_angle_1_1", UniformType::_4f),
    ("rim_angle_1_2", UniformType::_4f),
    ("rim_angle_2_0", UniformType::_4f),
    ("rim_angle_2_1", UniformType::_4f),
    ("rim_angle_2_2", UniformType::_4f),
    ("rim_distance_1_0", UniformType::_4f),
    ("rim_distance_1_1", UniformType::_4f),
    ("rim_distance_1_2", UniformType::_4f),
    ("rim_distance_1_3", UniformType::_4f),
    ("rim_distance_1_4", UniformType::_4f),
    ("rim_distance_2_0", UniformType::_4f),
    ("rim_distance_2_1", UniformType::_4f),
    ("rim_distance_2_2", UniformType::_4f),
    ("rim_distance_2_3", UniformType::_4f),
    ("rim_distance_2_4", UniformType::_4f),
];

type Look = [[f32; 4]; LOOK_VECTORS];

pub struct Glass {
    pub(in crate::effects) id: Id,
    pub(in crate::effects) commit: CommitCounter,
    pub(in crate::effects) area: Rectangle<i32, Physical>,
    pub(in crate::effects) capacity: Size<i32, Physical>,
    pub(in crate::effects) shape: Shape,
    pub(in crate::effects) scale: f64,
    pub(in crate::effects) look: Look,
    pub(in crate::effects) program: GlesTexProgram,
}

pub fn compile(renderer: &mut GlesRenderer) -> Option<GlesTexProgram> {
    if !renderer.capabilities().contains(&Capability::Blit) {
        tracing::warn!("liquid glass: fallback (no blit)");
        return None;
    }
    renderer
        .compile_custom_texture_shader(
            concat!(
                include_str!("glass.frag"),
                include_str!("../corner/coverage.glsl")
            ),
            &UNIFORMS.map(|(name, kind)| UniformName::new(name, kind)),
        )
        .inspect(|_| tracing::info!("liquid glass: shader"))
        .inspect_err(|error| tracing::warn!("liquid glass: fallback ({error})"))
        .ok()
}

fn set(style: Style, dark: bool) -> GlassSet {
    match (style, dark) {
        (Style::Clear, false) => ctdesign::LIQUID_GLASS_CLEAR_LIGHT,
        (Style::Clear, true) => ctdesign::LIQUID_GLASS_CLEAR_DARK,
        (_, false) => ctdesign::LIQUID_GLASS_REGULAR_LIGHT,
        (_, true) => ctdesign::LIQUID_GLASS_REGULAR_DARK,
    }
}

pub fn unblurred(shorter: f32) -> bool {
    let set = ctdesign::LIQUID_GLASS_REGULAR_LIGHT;
    set.active.adapted(&set.scale, shorter).blur_opacity[0] <= 0.0
}

pub fn outset(scale: f64) -> i32 {
    let reach = FIRST_BIN_START + BIN_POINTS * (PACKED_BINS as f32 + 0.5);
    let pixels = (f64::from(reach) * scale).ceil() as i32;
    pixels + pixels % 2
}

fn rim(rim: &GlassRim) -> impl Iterator<Item = &f32> {
    let unsent = || std::iter::repeat_n(&0.0, SENT_BINS - PACKED_BINS);
    rim.angle_1
        .iter()
        .chain(&rim.angle_2)
        .chain(&rim.distance_1[..PACKED_BINS])
        .chain(unsent())
        .chain(&rim.distance_2[..PACKED_BINS])
        .chain(unsent())
}

pub fn look(style: Style, dark: bool, solid: bool, main: bool, shorter: f32) -> Look {
    let set = set(style, dark);
    let adapted = if main { set.active } else { set.inactive }.adapted(&set.scale, shorter);
    let [amount, height] = adapted.refraction;
    let lens = ctdesign::LIQUID_GLASS_LENS;
    let decayed = (-lens.decay).exp();
    let lens = if solid || height <= 0.0 {
        [0.0, 1.0, 0.0, 0.0]
    } else {
        [
            amount.abs() * lens.scale / (1.0 - decayed),
            height,
            lens.decay,
            decayed,
        ]
    };
    let (face, fill) = if solid {
        (
            [0.0, 0.0, 1.0, 1.0],
            [
                ctdesign::TOOLGROUP_BG_LIGHT_OPAQUE,
                ctdesign::TOOLGROUP_BG_DARK_OPAQUE,
            ][usize::from(dark)],
        )
    } else {
        (
            [
                adapted.white,
                adapted.black,
                adapted.saturation,
                adapted.max_luma,
            ],
            adapted.fill,
        )
    };
    let fill = [fill.r, fill.g, fill.b, fill.a];
    let mut values = [0.0; 4 * LOOK_VECTORS];
    let sources = lens.iter().chain(&face).chain(&fill).chain(rim(&set.rim));
    for (value, source) in values.iter_mut().zip(sources) {
        *value = *source;
    }
    std::array::from_fn(|vector| std::array::from_fn(|lane| values[4 * vector + lane]))
}

impl Element for Glass {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        self.commit
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::from_size((self.area.size.w as f64, self.area.size.h as f64).into())
    }

    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.area
    }

    fn is_framebuffer_effect(&self) -> bool {
        true
    }
}

impl RenderElement<GlesRenderer> for Glass {
    fn capture_framebuffer(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        cache: &UserDataMap,
    ) -> Result<(), GlesError> {
        let Some((visible, _)) = on_framebuffer(frame, dst) else {
            return Ok(());
        };
        let mut slot = cache
            .get_or_insert(|| RefCell::new(None::<GlesTexture>))
            .borrow_mut();
        let holds = |kept: &GlesTexture| {
            let size = kept.size();
            size.w >= visible.size.w && size.h >= visible.size.h
        };
        let captured = match slot.take().filter(holds) {
            Some(kept) => kept,
            None => texture(frame.renderer().as_mut(), self.capacity)?,
        };
        let captured = slot.insert(captured);
        let mut target = frame.renderer().as_mut().bind(captured)?;
        frame
            .blit_to(
                &mut target,
                visible,
                Rectangle::from_size(visible.size),
                TextureFilter::Nearest,
            )
            .map(drop)
    }

    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        _opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), GlesError> {
        let Some(slot) = cache.and_then(|cache| cache.get::<RefCell<Option<GlesTexture>>>()) else {
            return Ok(());
        };
        let slot = slot.borrow();
        let (Some(captured), Some((visible, whole))) = (slot.as_ref(), on_framebuffer(frame, dst))
        else {
            return Ok(());
        };
        let (src, [origin, across, down]) = sampled(
            frame,
            visible,
            whole,
            captured.size(),
            (1.0, 1.0),
            self.shape.bounds.loc,
        );
        let size = self.shape.bounds.size;
        let frame_values: [UniformValue; FRAME_UNIFORMS] = [
            texel(captured).into(),
            [visible.size.w as f32, visible.size.h as f32].into(),
            origin.into(),
            across.into(),
            down.into(),
            [size.w as f32, size.h as f32].into(),
            self.shape.radius.into(),
            self.shape.curve.bezier.into(),
            self.shape.curve.rise.into(),
            (self.scale as f32).into(),
        ];
        let uniforms: [Uniform<'_>; FRAME_UNIFORMS + LOOK_VECTORS] = std::array::from_fn(|index| {
            let value = match frame_values.get(index) {
                Some(value) => value.clone(),
                None => self.look[index - FRAME_UNIFORMS].into(),
            };
            Uniform::new(UNIFORMS[index].0, value)
        });
        let transform = frame.transformation();
        frame.render_texture_from_to(
            captured,
            src,
            dst,
            damage,
            &[],
            transform,
            1.0,
            Some(&self.program),
            &uniforms,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tent(at: f32, values: &[f32]) -> f32 {
        values
            .iter()
            .enumerate()
            .map(|(knot, value)| (1.0 - (at - knot as f32).abs()).max(0.0) * value)
            .sum()
    }

    #[test]
    fn the_packed_rim_read_by_the_shader_tent_equals_the_rim_levels_from_minus_8_to_1_25_points() {
        for style in [Style::Regular, Style::Clear] {
            for dark in [false, true] {
                let packed = look(style, dark, false, true, 36.0);
                let (angles, distances) = packed[3..].as_flattened().split_at(24);
                let (first, second) = distances.split_at(SENT_BINS);
                let rim = set(style, dark).rim;
                for step in 0..=185 {
                    let distance = FIRST_BIN_START + step as f32 * 0.05;
                    let distance_bin = ((distance - FIRST_BIN_START) / BIN_POINTS - 0.5).max(0.0);
                    for angle in (0..=360).map(|degrees| degrees as f32) {
                        let folded = 90.0 - (angle.rem_euclid(180.0) - 90.0).abs();
                        let angle_bin = (folded / 7.5 - 0.5).clamp(0.0, 11.0);
                        let shaded = tent(angle_bin, &angles[..12]) * tent(distance_bin, first)
                            + tent(angle_bin, &angles[12..]) * tent(distance_bin, second);
                        let expected = rim.levels(distance, angle);
                        assert!(
                            (shaded - expected).abs() < 0.01,
                            "{distance} pt {angle}°: {shaded} against {expected}"
                        );
                    }
                }
            }
        }
    }
}
