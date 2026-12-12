use std::cell::RefCell;

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::{Element, Id, RenderElement};
use smithay::backend::renderer::gles::{
    Capability, GlesError, GlesFrame, GlesRenderer, GlesTexProgram, GlesTexture, Uniform,
    UniformName, UniformType,
};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{
    Bind, Blit, BlitFrame, Frame, FrameContext, Offscreen, Renderer, Texture, TextureFilter,
};
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{Buffer, Physical, Point, Rectangle, Scale, Size, Transform};

use super::Shape;

pub mod glass;
mod material;

pub use material::{
    DOCK, DOCK_TRIM, Material, NO_TRIM, POCKET, SOFT_POCKET, STRIP, Trim, material,
};

#[derive(Clone)]
pub struct Programs {
    pub(in crate::effects) blur: GlesTexProgram,
    finish: GlesTexProgram,
}

pub fn compile(renderer: &mut GlesRenderer) -> Result<Option<Programs>, GlesError> {
    if !renderer.capabilities().contains(&Capability::Blit) {
        return Ok(None);
    }
    Ok(Some(Programs {
        blur: renderer.compile_custom_texture_shader(
            include_str!("blur.frag"),
            &[
                UniformName::new("texel", UniformType::_2f),
                UniformName::new("valid", UniformType::_2f),
                UniformName::new("direction", UniformType::_2f),
                UniformName::new("sigma", UniformType::_1f),
            ],
        )?,
        finish: renderer.compile_custom_texture_shader(
            concat!(
                include_str!("finish.frag"),
                include_str!("../corner/coverage.glsl")
            ),
            &[
                UniformName::new("texel", UniformType::_2f),
                UniformName::new("valid", UniformType::_2f),
                UniformName::new("saturation", UniformType::_1f),
                UniformName::new("veil", UniformType::_4f),
                UniformName::new("cap", UniformType::_1f),
                UniformName::new("floor_level", UniformType::_1f),
                UniformName::new("frame_origin", UniformType::_2f),
                UniformName::new("frame_across", UniformType::_2f),
                UniformName::new("frame_down", UniformType::_2f),
                UniformName::new("frame_size", UniformType::_2f),
                UniformName::new("radius", UniformType::_1f),
                UniformName::new("curve", UniformType::_4f),
                UniformName::new("rise", UniformType::_1f),
                UniformName::new("edge", UniformType::_4f),
                UniformName::new("fade", UniformType::_4f),
                UniformName::new("channel_mix", UniformType::_4f),
                UniformName::new("rim", UniformType::_3f),
                UniformName::new("rim_rows", UniformType::_2f),
                UniformName::new("outline", UniformType::_4f),
                UniformName::new("mark", UniformType::_4f),
                UniformName::new("mark_lift", UniformType::_1f),
                UniformName::new("arrow", UniformType::_4f),
                UniformName::new("arrow_slope", UniformType::_1f),
                UniformName::new("arrow_edge", UniformType::_1f),
            ],
        )?,
    }))
}

pub struct Backdrop {
    pub(in crate::effects) id: Id,
    pub(in crate::effects) commit: CommitCounter,
    pub(in crate::effects) area: Rectangle<i32, Physical>,
    pub(in crate::effects) capacity: Size<i32, Physical>,
    pub(in crate::effects) shape: Shape,
    pub(in crate::effects) material: Material,
    pub(in crate::effects) trim: Trim,
    pub(in crate::effects) scale: f64,
    pub(in crate::effects) programs: Programs,
}

struct Textures {
    capacity: Size<i32, Physical>,
    levels: Vec<GlesTexture>,
    across: GlesTexture,
}

fn halved(size: Size<i32, Physical>) -> Size<i32, Physical> {
    Size::from(((size.w + 1) / 2, (size.h + 1) / 2))
}

fn reduced(size: Size<i32, Physical>, halvings: usize) -> Size<i32, Physical> {
    (0..halvings).fold(size, |size, _| halved(size))
}

fn texture(
    renderer: &mut GlesRenderer,
    size: Size<i32, Physical>,
) -> Result<GlesTexture, GlesError> {
    Offscreen::<GlesTexture>::create_buffer(
        renderer,
        Fourcc::Abgr8888,
        Size::from((size.w, size.h)),
    )
}

impl Textures {
    fn new(
        renderer: &mut GlesRenderer,
        capacity: Size<i32, Physical>,
        halvings: usize,
    ) -> Result<Textures, GlesError> {
        Ok(Textures {
            capacity,
            levels: (1..=halvings)
                .map(|halvings| texture(renderer, reduced(capacity, halvings)))
                .collect::<Result<_, _>>()?,
            across: texture(renderer, reduced(capacity, halvings))?,
        })
    }
}

fn on_framebuffer(
    frame: &GlesFrame<'_, '_>,
    dst: Rectangle<i32, Physical>,
) -> Option<(Rectangle<i32, Physical>, Rectangle<i32, Physical>)> {
    let size = frame.output_size();
    let transform = frame.transformation();
    let visible = dst.intersection(Rectangle::from_size(size))?;
    Some((
        transform.transform_rect_in(visible, &size),
        transform.transform_rect_in(dst, &size),
    ))
}

fn sampled(
    frame: &GlesFrame<'_, '_>,
    visible: Rectangle<i32, Physical>,
    whole: Rectangle<i32, Physical>,
    texels: Size<i32, Buffer>,
    (across, down): (f64, f64),
    shape: Point<i32, Physical>,
) -> (Rectangle<f64, Buffer>, [[f32; 2]; 3]) {
    let src = Rectangle::new(
        (
            f64::from(whole.loc.x - visible.loc.x) * across,
            f64::from(whole.loc.y - visible.loc.y) * down,
        )
            .into(),
        (
            f64::from(whole.size.w) * across,
            f64::from(whole.size.h) * down,
        )
            .into(),
    );
    let transform = frame.transformation();
    let framebuffer = transform.transform_size(frame.output_size()).to_f64();
    let in_frame = |x: i32, y: i32| {
        let on_framebuffer =
            visible.loc.to_f64() + Point::from((f64::from(x) / across, f64::from(y) / down));
        transform
            .invert()
            .transform_point_in(on_framebuffer, &framebuffer)
            - shape.to_f64()
    };
    let origin = in_frame(0, 0);
    let frame_across = in_frame(texels.w, 0) - origin;
    let frame_down = in_frame(0, texels.h) - origin;
    (
        src,
        [
            [origin.x as f32, origin.y as f32],
            [frame_across.x as f32, frame_across.y as f32],
            [frame_down.x as f32, frame_down.y as f32],
        ],
    )
}

fn texel(texture: &GlesTexture) -> [f32; 2] {
    let size = texture.size();
    [1.0 / size.w as f32, 1.0 / size.h as f32]
}

fn halve<'t>(
    frame: &mut GlesFrame<'_, '_>,
    visible: Rectangle<i32, Physical>,
    slot: &'t mut Option<Textures>,
    capacity: Size<i32, Physical>,
    halvings: usize,
) -> Result<Option<&'t mut Textures>, GlesError> {
    let holds = |kept: &Textures| {
        kept.capacity.w >= visible.size.w
            && kept.capacity.h >= visible.size.h
            && kept.levels.len() == halvings
    };
    let textures = match slot.take().filter(holds) {
        Some(kept) => kept,
        None => Textures::new(frame.renderer().as_mut(), capacity, halvings)?,
    };
    let textures = slot.insert(textures);
    let Some((first, rest)) = textures.levels.split_first_mut() else {
        return Ok(None);
    };
    let mut size = halved(visible.size);
    let mut source = frame.renderer().as_mut().bind(first)?;
    frame
        .blit_to(
            &mut source,
            visible,
            Rectangle::from_size(size),
            TextureFilter::Linear,
        )
        .map(drop)?;
    let mut guard = frame.renderer();
    let renderer = guard.as_mut();
    for level in rest.iter_mut() {
        let next = halved(size);
        let mut target = renderer.bind(level)?;
        renderer
            .blit(
                &source,
                &mut target,
                Rectangle::from_size(size),
                Rectangle::from_size(next),
                TextureFilter::Linear,
            )
            .map(drop)?;
        source = target;
        size = next;
    }
    drop(source);
    Ok(Some(textures))
}

fn blur_pass(
    renderer: &mut GlesRenderer,
    source: &GlesTexture,
    target: &mut GlesTexture,
    area: Rectangle<i32, Physical>,
    direction: [f32; 2],
    sigma: f32,
    program: &GlesTexProgram,
) -> Result<(), GlesError> {
    let size = target.size();
    let mut framebuffer = renderer.bind(target)?;
    let mut pass = renderer.render(
        &mut framebuffer,
        Size::from((size.w, size.h)),
        Transform::Normal,
    )?;
    let valid = area.size;
    pass.render_texture_from_to(
        source,
        Rectangle::from_size((f64::from(valid.w), f64::from(valid.h)).into()),
        area,
        &[Rectangle::from_size(valid)],
        &[],
        Transform::Normal,
        1.0,
        Some(program),
        &[
            Uniform::new("texel", texel(source)),
            Uniform::new("valid", [valid.w as f32, valid.h as f32]),
            Uniform::new("direction", direction),
            Uniform::new("sigma", sigma),
        ],
    )?;
    pass.finish().map(drop)
}

impl Element for Backdrop {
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

impl RenderElement<GlesRenderer> for Backdrop {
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
            .get_or_insert(|| RefCell::new(None::<Textures>))
            .borrow_mut();
        let halvings = self.material.halvings;
        let Some(textures) = halve(frame, visible, &mut slot, self.capacity, halvings)? else {
            return Ok(());
        };
        let size = reduced(visible.size, halvings);
        let mut guard = frame.renderer();
        let renderer = guard.as_mut();
        let sigma = self.material.blur * self.scale as f32 / (1 << halvings) as f32;
        let blurred = &mut textures.levels[halvings - 1];
        blur_pass(
            renderer,
            blurred,
            &mut textures.across,
            Rectangle::from_size(size),
            [1.0, 0.0],
            sigma,
            &self.programs.blur,
        )?;
        blur_pass(
            renderer,
            &textures.across,
            blurred,
            Rectangle::from_size(size),
            [0.0, 1.0],
            sigma,
            &self.programs.blur,
        )?;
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
        let Some(slot) = cache.and_then(|cache| cache.get::<RefCell<Option<Textures>>>()) else {
            return Ok(());
        };
        let slot = slot.borrow();
        let (Some(textures), Some((visible, whole))) = (slot.as_ref(), on_framebuffer(frame, dst))
        else {
            return Ok(());
        };
        let Some(smallest) = textures.levels.last() else {
            return Ok(());
        };
        let blurred = reduced(visible.size, textures.levels.len());
        let across = f64::from(blurred.w) / f64::from(visible.size.w);
        let down = f64::from(blurred.h) / f64::from(visible.size.h);
        let (src, [origin, frame_across, frame_down]) = sampled(
            frame,
            visible,
            whole,
            smallest.size(),
            (across, down),
            self.shape.bounds.loc,
        );
        let transform = frame.transformation();
        let material = &self.material;
        let size = self.shape.bounds.size;
        let scale = self.scale as f32;
        let narrow_side = self.area.size.w.min(self.area.size.h) as f32;
        let edge = material.edge.map_or([0.0, 1.0, 0.0, 1.0], |edge| {
            [
                edge.near,
                edge.near_length * scale,
                edge.far,
                edge.far_reach * narrow_side,
            ]
        });
        frame.render_texture_from_to(
            smallest,
            src,
            dst,
            damage,
            &[],
            transform,
            1.0,
            Some(&self.programs.finish),
            &[
                Uniform::new("texel", texel(smallest)),
                Uniform::new("valid", [blurred.w as f32, blurred.h as f32]),
                Uniform::new("saturation", material.saturation),
                Uniform::new("veil", material.veil.premultiplied()),
                Uniform::new("cap", material.cap),
                Uniform::new("floor_level", material.floor),
                Uniform::new("frame_origin", origin),
                Uniform::new("frame_across", frame_across),
                Uniform::new("frame_down", frame_down),
                Uniform::new("frame_size", [size.w as f32, size.h as f32]),
                Uniform::new("radius", self.shape.radius),
                Uniform::new("curve", self.shape.curve.bezier),
                Uniform::new("rise", self.shape.curve.rise),
                Uniform::new("edge", edge),
                Uniform::new(
                    "fade",
                    [
                        material.fade[0] * scale,
                        material.fade[1] * scale,
                        material.fade[2] * scale,
                        material.fade[3],
                    ],
                ),
                Uniform::new("channel_mix", material.mix),
                Uniform::new("rim", self.trim.rim),
                Uniform::new("rim_rows", [scale, self.trim.glow_depth.max(1.0) * scale]),
                Uniform::new("outline", self.trim.outline.premultiplied()),
                Uniform::new("mark", self.trim.mark),
                Uniform::new("mark_lift", self.trim.mark_lift),
                Uniform::new("arrow", self.shape.arrow.uniform()),
                Uniform::new("arrow_slope", self.shape.arrow.slope),
                Uniform::new("arrow_edge", self.shape.arrow.edge),
            ],
        )
    }
}
