#version 100

precision highp float;
uniform sampler2D tex;
varying vec2 v_coords;

uniform vec2 texel;
uniform vec2 valid;
uniform vec2 frame_origin;
uniform vec2 frame_across;
uniform vec2 frame_down;
uniform vec2 frame_size;
uniform float radius;
uniform float points;
uniform vec2 level;
uniform vec4 rim_layout;
uniform vec4 lens;
uniform vec4 face;
uniform vec4 fill;
uniform vec4 rim_angle_1_0;
uniform vec4 rim_angle_1_1;
uniform vec4 rim_angle_1_2;
uniform vec4 rim_angle_2_0;
uniform vec4 rim_angle_2_1;
uniform vec4 rim_angle_2_2;
uniform vec4 rim_distance_1_0;
uniform vec4 rim_distance_1_1;
uniform vec4 rim_distance_1_2;
uniform vec4 rim_distance_1_3;
uniform vec4 rim_distance_1_4;
uniform vec4 rim_distance_2_0;
uniform vec4 rim_distance_2_1;
uniform vec4 rim_distance_2_2;
uniform vec4 rim_distance_2_3;
uniform vec4 rim_distance_2_4;
uniform vec4 blur;
uniform vec4 outline;
uniform vec4 tone_0;
uniform vec4 tone_1;
uniform vec4 tone_2;

float signed_distance(vec2 edge, float corner_radius);

float inside(vec2 position) {
    return signed_distance(min(position, frame_size - position), radius);
}

vec2 coords_at(vec2 position, vec2 target) {
    vec2 offset = target - position;
    return v_coords + vec2(
        dot(offset, frame_across) / dot(frame_across, frame_across),
        dot(offset, frame_down) / dot(frame_down, frame_down)
    );
}

vec3 box(vec2 position, vec2 corner) {
    return texture2D(tex, clamp(coords_at(position, corner), texel, (valid - 1.0) * texel)).rgb;
}

vec3 halved(vec2 position, vec2 target) {
    vec2 grid = target * 0.5 - 0.5;
    vec2 corner = 2.0 * floor(grid) + 1.0;
    vec2 blend = fract(grid);
    vec3 upper = mix(box(position, corner), box(position, corner + vec2(2.0, 0.0)), blend.x);
    vec3 lower = mix(box(position, corner + vec2(0.0, 2.0)), box(position, corner + 2.0), blend.x);
    return mix(upper, lower, blend.y);
}

vec3 copied(vec2 at, vec2 origin) {
    return texture2D(tex, clamp(origin + at, origin + 0.5, origin + level - 0.5) * texel).rgb;
}

vec3 blurred(vec2 position, vec2 target, float depth) {
    vec2 at = coords_at(position, target) / texel * level / valid;
    float deep = clamp((depth - 1.0) / max(-blur.z - 1.0, 1.0), 0.0, 1.0);
    return mix(copied(at, vec2(0.0, valid.y)), copied(at, vec2(level.x, valid.y)), deep);
}

float tent(float at, vec4 knots, vec4 values) {
    return dot(max(1.0 - abs(at - knots), 0.0), values);
}

float angled(float at, vec4 low, vec4 middle, vec4 high) {
    return tent(at, vec4(0.0, 1.0, 2.0, 3.0), low)
        + tent(at, vec4(4.0, 5.0, 6.0, 7.0), middle)
        + tent(at, vec4(8.0, 9.0, 10.0, 11.0), high);
}

vec3 faced(vec3 color) {
    float luma = dot(color, vec3(0.2126, 0.7152, 0.0722));
    vec3 saturated = clamp(luma + face.z * (color - luma), 0.0, 1.0);
    vec3 tone = face.y + (face.x - face.y) * saturated * (1.0 - (1.0 - face.w) * luma);
    float delta = angled(luma * 8.0, tone_0, tone_1, tone_2) / 255.0;
    return clamp(mix(tone, fill.rgb, fill.a) + delta, 0.0, 1.0);
}

float distanced(float at, vec4 b0, vec4 b1, vec4 b2, vec4 b3, vec4 b4) {
    return tent(at, vec4(0.0, 1.0, 2.0, 3.0), b0)
        + tent(at, vec4(4.0, 5.0, 6.0, 7.0), b1)
        + tent(at, vec4(8.0, 9.0, 10.0, 11.0), b2)
        + tent(at, vec4(12.0, 13.0, 14.0, 15.0), b3)
        + tent(at, vec4(16.0, 17.0, 18.0, 19.0), b4);
}

void main() {
    vec2 position = floor(frame_origin + v_coords.x * frame_across + v_coords.y * frame_down) + 0.5;
    float edge_distance = inside(position);
    float depth = edge_distance / points;
    vec2 across = vec2(0.25, 0.0);
    vec2 down = vec2(0.0, 0.25);
    vec2 gradient = vec2(
        inside(position + across) - inside(position - across),
        inside(position + down) - inside(position - down)
    );
    vec2 normal = -gradient * inversesqrt(max(dot(gradient, gradient), 1e-12));
    vec2 facing = abs(normal) + 1e-6 * step(frame_size, frame_size.yx);
    float folded = degrees(atan(facing.y, facing.x));
    float angle_bin = clamp(folded / rim_layout.x - 0.5, 0.0, 11.0);
    float lens_depth = depth / lens.y;
    float shift = lens_depth >= 0.0 && lens_depth < 1.0
        ? lens.x * (exp(-lens.z * lens_depth) - lens.w)
        : 0.0;
    vec2 target = position - normal * shift * points;
    vec3 body = faced(blur.y > 0.0 ? blurred(position, target, depth) : halved(position, target));
    vec3 backdrop = texture2D(tex, clamp(v_coords, 0.5 * texel, (valid - 0.5) * texel)).rgb;
    vec2 outlined = mix(outline.zw, outline.xy, folded / 90.0);
    backdrop += clamp(edge_distance + points + 0.5, 0.0, 1.0) * (outlined.x * backdrop + outlined.y);
    vec3 shown = mix(backdrop, body, clamp(edge_distance + 0.5, 0.0, 1.0));
    float outward = -depth;
    float distance_bin = max(rim_layout.y * outward + rim_layout.z, 0.0);
    float rim = angled(angle_bin, rim_angle_1_0, rim_angle_1_1, rim_angle_1_2)
            * distanced(distance_bin, rim_distance_1_0, rim_distance_1_1, rim_distance_1_2,
                rim_distance_1_3, rim_distance_1_4)
        + angled(angle_bin, rim_angle_2_0, rim_angle_2_1, rim_angle_2_2)
            * distanced(distance_bin, rim_distance_2_0, rim_distance_2_1, rim_distance_2_2,
                rim_distance_2_3, rim_distance_2_4);
    gl_FragColor = vec4(clamp(shown + rim * step(rim_layout.w, outward) / 255.0, 0.0, 1.0), 1.0);
}
