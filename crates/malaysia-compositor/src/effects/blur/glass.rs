use std::cell::RefCell;
use std::sync::LazyLock;

use ctdesign::{
    GlassRim, GlassSet, RIM_ANGLE_BIN, RIM_BINS, RIM_FINE_STEP, RIM_SHADOW_FROM, RIM_START, Rgba,
};
use limitless::server::effects::limitless_effects_v1::limitless_glass_effect_v1::{Place, Style};
use smithay::backend::renderer::element::{Element, Id, RenderElement};
use smithay::backend::renderer::gles::{
    Capability, GlesError, GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform,
    UniformName, UniformType, UniformValue,
};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{Bind, BlitFrame, Frame, FrameContext, Texture, TextureFilter};
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{Buffer, Physical, Rectangle, Scale, Size};

use super::{Textures, blur_pass, halve, on_framebuffer, reduced, sampled, texel, texture};
use crate::effects::Shape;

const PACKED_BINS: usize = ((RIM_SHADOW_FROM - RIM_START) / RIM_FINE_STEP - 0.5) as usize;
const SENT_BINS: usize = PACKED_BINS.next_multiple_of(4);
const FRAME_UNIFORMS: usize = 12;
const BLUR: usize = 3 + (24 + 2 * SENT_BINS) / 4;
const LOOK_VECTORS: usize = BLUR + 5;
const RIM_LAYOUT: [f32; 4] = [
    RIM_ANGLE_BIN,
    1.0 / RIM_FINE_STEP,
    -RIM_START / RIM_FINE_STEP - 0.5,
    RIM_START,
];

const TOOLBAR_GROUP: [([f32; 2], [f32; 4]); 2] = [
    (
        ctdesign::GLASS_TOOLGROUP_INACTIVE_DARK,
        ctdesign::GLASS_TOOLGROUP_INACTIVE_OUTLINE_DARK,
    ),
    (
        ctdesign::GLASS_TOOLGROUP_TONE_DARK,
        ctdesign::GLASS_TOOLGROUP_OUTLINE_DARK,
    ),
];

static TOOLBAR_GROUP_RIMS: LazyLock<[GlassRim; 2]> =
    LazyLock::new(|| [false, true].map(toolbar_group_rim));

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
    ("level", UniformType::_2f),
    ("rim_layout", UniformType::_4f),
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
    ("blur", UniformType::_4f),
    ("outline", UniformType::_4f),
    ("tone_0", UniformType::_4f),
    ("tone_1", UniformType::_4f),
    ("tone_2", UniformType::_4f),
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
    pub(in crate::effects) blur: GlesTexProgram,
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

fn halvings_for(sigma: f32) -> usize {
    (sigma.log2().floor() as i32).clamp(1, 3) as usize
}

fn reduced_fill(set: &GlassSet, dark: bool) -> Rgba {
    let look = set.reduced;
    let background = [ctdesign::BG_WINDOW_LIGHT, ctdesign::BG_WINDOW_DARK][usize::from(dark)];
    let luma = background.luma();
    let faced = |channel: f32| {
        let saturated = (luma + look.saturation * (channel - luma)).clamp(0.0, 1.0);
        look.black + (look.white - look.black) * saturated * (1.0 - (1.0 - look.max_luma) * luma)
    };
    Rgba {
        r: faced(background.r),
        g: faced(background.g),
        b: faced(background.b),
        a: 1.0,
    }
    .mix(look.fill, look.fill.a)
}

pub fn outset(scale: f64) -> i32 {
    let pixels = (f64::from(RIM_SHADOW_FROM) * scale).ceil() as i32;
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

fn toolbar_group_rim(main: bool) -> GlassRim {
    let angle_1 = std::array::from_fn(|knot| {
        let degrees = if knot == 11 {
            90.0
        } else {
            RIM_ANGLE_BIN * (knot as f32 + 0.5)
        };
        degrees
            .to_radians()
            .sin()
            .powf(ctdesign::GLASS_TOOLGROUP_RIM_ANGLE_POWER)
    });
    let distance_1 = std::array::from_fn(|bin| {
        let center = RIM_START + (bin as f32 + 0.5) * RIM_FINE_STEP;
        match ctdesign::GLASS_TOOLGROUP_RIM_DARK.get((-center).floor() as usize) {
            Some(share) if main && center < 0.0 => share * 255.0,
            _ => 0.0,
        }
    });
    GlassRim {
        angle_1,
        angle_2: [0.0; 12],
        distance_1,
        distance_2: [0.0; RIM_BINS],
    }
}

pub fn look(
    style: Style,
    dark: bool,
    solid: bool,
    main: bool,
    shorter: f32,
    place: Option<Place>,
) -> Look {
    let set = set(style, dark);
    let placed = place == Some(Place::ToolbarGroup) && dark && !solid;
    let ([gain, offset], outline) = TOOLBAR_GROUP[usize::from(main)];
    let adapted = if main { set.active } else { set.inactive }.adapted(&set.scale, shorter);
    let [amount, height] = adapted.refraction;
    let lens = ctdesign::LIQUID_GLASS_LENS;
    let decayed = (-lens.decay).exp();
    let lens = if solid || height <= 0.0 || (placed && !main) {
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
        ([0.0, 0.0, 1.0, 1.0], reduced_fill(&set, dark))
    } else if placed {
        ([offset + gain, offset, 1.0, 1.0], Rgba::TRANSPARENT)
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
    let [deep_opacity, inner_opacity, ..] = adapted.blur_opacity;
    let spread = 2.0 * adapted.blur;
    let blur = if solid {
        [0.0; 4]
    } else {
        [
            spread * inner_opacity,
            (spread * deep_opacity).min(ctdesign::LIQUID_GLASS_BLUR_CAP),
            adapted.blur_distance[0],
            0.0,
        ]
    };
    let tone = if solid || placed {
        [0.0; 9]
    } else {
        adapted.tone_delta
    };
    let rim_levels = if placed {
        &TOOLBAR_GROUP_RIMS[usize::from(main)]
    } else {
        &set.rim
    };
    let outline = if placed {
        [outline[0] - 1.0, outline[1], outline[2] - 1.0, outline[3]]
    } else {
        [0.0; 4]
    };
    let mut values = [0.0; 4 * LOOK_VECTORS];
    let sources = lens
        .iter()
        .chain(&face)
        .chain(&fill)
        .chain(rim(rim_levels))
        .chain(&blur)
        .chain(&outline)
        .chain(&tone);
    for (value, source) in values.iter_mut().zip(sources) {
        *value = *source;
    }
    std::array::from_fn(|vector| std::array::from_fn(|lane| values[4 * vector + lane]))
}

impl Glass {
    fn halvings(&self) -> Option<usize> {
        let [inner, deep, ..] = self.look[BLUR];
        (deep > 0.0).then(|| halvings_for(inner * self.scale as f32))
    }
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
        let halvings = self.halvings();
        let level = halvings.map_or(Size::default(), |halvings| reduced(visible.size, halvings));
        let mut slot = cache
            .get_or_insert(|| RefCell::new(None::<GlesTexture>))
            .borrow_mut();
        let holds = |kept: &GlesTexture| {
            let size = kept.size();
            size.w >= visible.size.w.max(2 * level.w) && size.h >= visible.size.h + level.h
        };
        let atlas = halvings.map_or(self.capacity, |halvings| {
            Size::from((
                self.capacity.w,
                self.capacity.h + reduced(self.capacity, halvings).h,
            ))
        });
        let captured = match slot.take().filter(holds) {
            Some(kept) => kept,
            None => texture(frame.renderer().as_mut(), atlas)?,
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
            .map(drop)?;
        drop(target);
        let Some(halvings) = halvings else {
            return Ok(());
        };
        let mut chain = cache
            .get_or_insert(|| RefCell::new(None::<Textures>))
            .borrow_mut();
        let Some(textures) = halve(frame, visible, &mut chain, self.capacity, halvings)? else {
            return Ok(());
        };
        let mut guard = frame.renderer();
        let renderer = guard.as_mut();
        let [inner, deep, ..] = self.look[BLUR];
        for (sigma, column) in [(inner, 0), (deep, level.w)] {
            let sigma = sigma * self.scale as f32 / (1 << halvings) as f32;
            blur_pass(
                renderer,
                &textures.levels[halvings - 1],
                &mut textures.across,
                Rectangle::from_size(level),
                [1.0, 0.0],
                sigma,
                &self.blur,
            )?;
            blur_pass(
                renderer,
                &textures.across,
                captured,
                Rectangle::new((column, visible.size.h).into(), level),
                [0.0, 1.0],
                sigma,
                &self.blur,
            )?;
        }
        Ok(())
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
        let level = self
            .halvings()
            .map_or(Size::default(), |halvings| reduced(visible.size, halvings));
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
            [level.w as f32, level.h as f32].into(),
            RIM_LAYOUT.into(),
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

    fn faced(look: &Look, color: [f32; 3]) -> [f32; 3] {
        let [white, black, saturation, max_luma] = look[1];
        let fill = look[2];
        let luma = 0.2126 * color[0] + 0.7152 * color[1] + 0.0722 * color[2];
        let delta = tent(luma * 8.0, look[BLUR + 2..].as_flattened()) / 255.0;
        std::array::from_fn(|channel| {
            let saturated = (luma + saturation * (color[channel] - luma)).clamp(0.0, 1.0);
            let tone = black + (white - black) * saturated * (1.0 - (1.0 - max_luma) * luma);
            (tone + (fill[channel] - tone) * fill[3] + delta).clamp(0.0, 1.0)
        })
    }

    #[test]
    fn a_dark_toolbar_group_face_read_by_the_shader_is_its_gain_times_the_capture_plus_its_offset()
    {
        let tones = [
            (true, ctdesign::GLASS_TOOLGROUP_TONE_DARK),
            (false, ctdesign::GLASS_TOOLGROUP_INACTIVE_DARK),
        ];
        for style in [Style::Regular, Style::Clear] {
            for (main, [gain, offset]) in tones {
                let packed = look(style, true, false, main, 36.0, Some(Place::ToolbarGroup));
                for level in 0..=255 {
                    let capture = [level, 255 - level, level / 2].map(|value| value as f32 / 255.0);
                    for (shown, channel) in faced(&packed, capture).into_iter().zip(capture) {
                        let expected = gain * channel + offset;
                        assert!(
                            (shown - expected).abs() < 1e-4,
                            "{shown} against {expected}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_dark_key_toolbar_group_rim_adds_39_10_and_6_levels_on_its_first_three_points_weighted_by_sin_to_the_7th()
     {
        let depths = [
            0.5, 1.5, 2.5, 3.5, 0.25, 0.75, 1.25, 1.75, 2.25, 2.75, -0.25, -0.5, -0.75, -1.25,
        ];
        for style in [Style::Regular, Style::Clear] {
            for main in [true, false] {
                let packed = look(style, true, false, main, 36.0, Some(Place::ToolbarGroup));
                let (angles, distances) = packed[3..].as_flattened().split_at(24);
                let (first, second) = distances.split_at(SENT_BINS);
                for depth in depths {
                    let distance_bin = (RIM_LAYOUT[1] * -depth + RIM_LAYOUT[2]).max(0.0);
                    let row = ctdesign::GLASS_TOOLGROUP_RIM_DARK.get(depth.floor() as usize);
                    let level = match row {
                        Some(share) if main && depth > 0.0 => share * 255.0,
                        _ => 0.0,
                    };
                    for folded in (0..=90).map(|degrees| degrees as f32) {
                        let angle_bin = (folded / RIM_LAYOUT[0] - 0.5).clamp(0.0, 11.0);
                        let shaded = tent(angle_bin, &angles[..12]) * tent(distance_bin, first)
                            + tent(angle_bin, &angles[12..]) * tent(distance_bin, second);
                        let expected = level
                            * folded
                                .to_radians()
                                .sin()
                                .powf(ctdesign::GLASS_TOOLGROUP_RIM_ANGLE_POWER);
                        assert!(
                            (shaded - expected).abs() <= 0.6,
                            "{depth} pt {folded}°: {shaded} against {expected}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_packed_rim_read_by_the_shader_tent_equals_the_rim_levels_from_minus_8_to_1_25_points() {
        for style in [Style::Regular, Style::Clear] {
            for dark in [false, true] {
                let packed = look(style, dark, false, true, 36.0, None);
                let (angles, distances) = packed[3..].as_flattened().split_at(24);
                let (first, second) = distances.split_at(SENT_BINS);
                let rim = set(style, dark).rim;
                for step in 0..=185 {
                    let distance = RIM_START + step as f32 * 0.05;
                    let distance_bin = ((distance - RIM_START) / RIM_FINE_STEP - 0.5).max(0.0);
                    for angle in (0..=360).map(|degrees| degrees as f32) {
                        let folded = 90.0 - (angle.rem_euclid(180.0) - 90.0).abs();
                        let angle_bin = (folded / RIM_ANGLE_BIN - 0.5).clamp(0.0, 11.0);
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

    #[test]
    fn the_reduced_fill_is_255_light_and_51_dark_for_regular_and_64_light_and_21_dark_for_clear() {
        let expected = [
            (Style::Regular, false, 255.0),
            (Style::Regular, true, 51.0),
            (Style::Clear, false, 64.0),
            (Style::Clear, true, 21.0),
        ];
        for (style, dark, level) in expected {
            let fill = reduced_fill(&set(style, dark), dark);
            for channel in [fill.r, fill.g, fill.b] {
                let shown = channel.clamp(0.0, 1.0) * 255.0;
                assert!((shown - level).abs() <= 1.0, "{shown} against {level}");
            }
        }
    }

    #[test]
    fn a_regular_glass_of_160_points_and_more_blurs_at_least_a_level_texel_within_the_blur_taps() {
        for dark in [false, true] {
            for shorter in [160.0, 400.0] {
                let [inner, deep, ..] =
                    look(Style::Regular, dark, false, true, shorter, None)[BLUR];
                for scale in [1.0, 2.0] {
                    let level = (1 << halvings_for(inner * scale)) as f32;
                    assert!(inner * scale / level >= 1.0, "{inner} pt at {scale}");
                    assert!(deep * scale / level <= 32.0 / 3.0, "{deep} pt at {scale}");
                }
            }
        }
    }
}
