use ctdesign::Rgba;
use smithay::backend::renderer::element::Id;
use smithay::backend::renderer::gles::{
    GlesError, GlesPixelProgram, GlesRenderer, Uniform, UniformName, UniformType,
};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::utils::FrameExtents;

use super::Shape;
use super::shaded::Shaded;

pub fn compile(renderer: &mut GlesRenderer) -> Result<GlesPixelProgram, GlesError> {
    renderer.compile_custom_pixel_shader(
        concat!(
            include_str!("lines.frag"),
            include_str!("corner/coverage.glsl")
        ),
        &[
            UniformName::new("width", UniformType::_1f),
            UniformName::new("radius", UniformType::_1f),
            UniformName::new("outline", UniformType::_4f),
            UniformName::new("inner_line", UniformType::_4f),
            UniformName::new("curve", UniformType::_4f),
            UniformName::new("rise", UniformType::_1f),
            UniformName::new("arrow", UniformType::_4f),
            UniformName::new("arrow_slope", UniformType::_1f),
            UniformName::new("arrow_edge", UniformType::_1f),
            UniformName::new("side_outline", UniformType::_4f),
            UniformName::new("rim", UniformType::_4f),
            UniformName::new("rim_last", UniformType::_1f),
        ],
    )
}

pub type Lines = Shaded<12, 1>;

#[derive(Clone, Copy)]
pub struct Lining {
    pub outline: [f32; 4],
    pub side_outline: [f32; 4],
    pub inner_line: [f32; 4],
    pub rim: [f32; 5],
}

impl Lining {
    pub fn plain(outline: Rgba, inner_line: Rgba) -> Lining {
        Lining {
            outline: outline.premultiplied(),
            side_outline: outline.premultiplied(),
            inner_line: inner_line.premultiplied(),
            rim: [0.0; 5],
        }
    }
}

impl Lines {
    pub fn new(
        id: Id,
        commit: CommitCounter,
        shape: Shape,
        width: i32,
        lining: Lining,
        program: GlesPixelProgram,
    ) -> Lines {
        let area = shape.bounds + FrameExtents::new(width, width, width, width);
        Shaded {
            id,
            commit,
            area,
            opacity: 1.0,
            program,
            uniforms: [
                Uniform::new("width", width as f32),
                Uniform::new("radius", shape.radius),
                Uniform::new("outline", lining.outline),
                Uniform::new("inner_line", lining.inner_line),
                Uniform::new("curve", shape.curve.bezier),
                Uniform::new("rise", shape.curve.rise),
                Uniform::new("arrow", shape.arrow.uniform()),
                Uniform::new("arrow_slope", shape.arrow.slope),
                Uniform::new("arrow_edge", shape.arrow.edge),
                Uniform::new("side_outline", lining.side_outline),
                Uniform::new(
                    "rim",
                    [lining.rim[0], lining.rim[1], lining.rim[2], lining.rim[3]],
                ),
                Uniform::new("rim_last", lining.rim[4]),
            ],
        }
    }
}
