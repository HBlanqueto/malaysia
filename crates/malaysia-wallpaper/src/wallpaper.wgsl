struct Uniforms {
    window: vec4<f32>,
    yuv_to_rgb: mat3x4<f32>,
}

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;
@group(0) @binding(2) var<uniform> uniforms: Uniforms;
@group(0) @binding(3) var chroma: texture_2d<f32>;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Varyings {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var varyings: Varyings;
    varyings.position = vec4<f32>(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
    varyings.uv = uniforms.window.xy + corner * uniforms.window.zw;
    return varyings;
}

@fragment
fn still(varyings: Varyings) -> @location(0) vec4<f32> {
    return textureSample(picture, filtering, varyings.uv);
}

@fragment
fn video(varyings: Varyings) -> @location(0) vec4<f32> {
    let luma = textureSample(picture, filtering, varyings.uv).r;
    let yuv = vec4<f32>(luma, textureSample(chroma, filtering, varyings.uv).rg, 1.0);
    return vec4<f32>(saturate(yuv * uniforms.yuv_to_rgb), 1.0);
}
