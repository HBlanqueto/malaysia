struct Framing {
    origin: vec2<f32>,
    size: vec2<f32>,
}

struct Varyings {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

override kr: f32;
override kb: f32;
override full_range: bool;

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;
@group(0) @binding(2) var<uniform> framing: Framing;
@group(0) @binding(3) var chroma: texture_2d<f32>;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Varyings {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var varyings: Varyings;
    varyings.position = vec4<f32>(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
    varyings.uv = framing.origin + corner * framing.size;
    return varyings;
}

@fragment
fn still(varyings: Varyings) -> @location(0) vec4<f32> {
    return textureSample(picture, filtering, varyings.uv);
}

@fragment
fn video(varyings: Varyings) -> @location(0) vec4<f32> {
    let luma = textureSample(picture, filtering, varyings.uv).r;
    let difference = textureSample(chroma, filtering, varyings.uv).rg - 128.0 / 255.0;
    let y = select((luma - 16.0 / 255.0) * 255.0 / 219.0, luma, full_range);
    let cbcr = select(difference * 255.0 / 224.0, difference, full_range);
    let r = y + 2.0 * (1.0 - kr) * cbcr.y;
    let b = y + 2.0 * (1.0 - kb) * cbcr.x;
    let g = (y - kr * r - kb * b) / (1.0 - kr - kb);
    return vec4<f32>(saturate(vec3<f32>(r, g, b)), 1.0);
}
