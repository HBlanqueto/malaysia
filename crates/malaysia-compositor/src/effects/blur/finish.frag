#version 100

precision highp float;
uniform sampler2D tex;
varying vec2 v_coords;

uniform vec2 texel;
uniform vec2 valid;
uniform float saturation;
uniform vec4 veil;
uniform float cap;
uniform float floor_level;
uniform vec2 frame_origin;
uniform vec2 frame_across;
uniform vec2 frame_down;
uniform vec2 frame_size;
uniform float radius;
uniform vec4 edge;
uniform vec4 fade;
uniform vec4 channel_mix;
uniform vec3 rim;
uniform vec2 rim_rows;
uniform vec4 outline;
uniform vec4 mark;
uniform float mark_lift;

float shape_distance(vec2 position, vec2 size, float corner_radius);

float through(float distance) {
    return edge.x * exp(-distance / edge.y) + edge.z * exp(-distance / edge.w);
}

void main() {
    vec2 inside = clamp(v_coords, 0.5 * texel, (valid - 0.5) * texel);
    vec3 color = texture2D(tex, inside).rgb;
    vec2 cell = floor(frame_origin + v_coords.x * frame_across + v_coords.y * frame_down) + 0.5;
    float from_edge = fade.y > 0.0 ? cell.y : (fade.x > 0.0 ? frame_size.y - cell.y : -1.0);
    float hidden = from_edge < 0.0 ? 0.0 : fade.w * smoothstep(fade.z, fade.z + max(fade.x, fade.y), from_edge);
    if (hidden > 0.0) {
        vec2 unit = vec2(valid.x * texel.x / frame_size.x, valid.y * texel.y / frame_size.y);
        vec3 weights = vec3(0.2126, 0.7152, 0.0722);
        vec3 darkest = color;
        vec3 lightest = color;
        float mean = 0.0;
        for (int i = 0; i < 12; i++) {
            float angle = float(i) * 0.5236;
            vec2 at = inside + 12.0 * vec2(cos(angle), sin(angle)) * unit;
            vec3 near = texture2D(tex, clamp(at, 0.5 * texel, (valid - 0.5) * texel)).rgb;
            float level = dot(near, weights);
            darkest = level < dot(darkest, weights) ? near : darkest;
            lightest = level > dot(lightest, weights) ? near : lightest;
            mean += level;
        }
        vec3 ground = mean / 12.0 < 0.5 ? darkest : lightest;
        color = mix(color, ground, hidden);
    }
    vec3 weights709 = vec3(0.2126, 0.7152, 0.0722);
    vec3 ground = pow(color, vec3(channel_mix.w));
    color = clamp(channel_mix.x * ground + channel_mix.y * dot(ground, weights709) + channel_mix.z, 0.0, 1.0);
    float luma = dot(color, weights709);
    color = clamp(luma + saturation * (color - luma), 0.0, 1.0);
    vec2 position = floor(frame_origin + v_coords.x * frame_across + v_coords.y * frame_down) + 0.5;
    vec2 far_side = frame_size - position;
    float point = rim_rows.x;
    float top_glow = clamp(1.0 - (position.y - 2.0 * point) / rim_rows.y, 0.0, 1.0);
    float bottom_glow = clamp(1.0 - (far_side.y - point) / rim_rows.y, 0.0, 1.0);
    float lift = position.y < point ? 0.0 : position.y < 2.0 * point ? rim.x : far_side.y < point ? rim.y : rim.z * max(top_glow, bottom_glow);
    bool marked = all(greaterThanEqual(position, mark.xy)) && all(lessThan(position, mark.zw));
    color = clamp(color + lift + (marked ? mark_lift : 0.0), 0.0, 1.0);
    float coverage = clamp(shape_distance(position, frame_size, radius) + 0.5, 0.0, 1.0);
    if (outline.a > 0.0 && far_side.y >= point && shape_distance(position, frame_size, radius) < point) {
        gl_FragColor = outline * coverage;
        return;
    }
    float thinned = through(position.x) + through(position.y) + through(far_side.x) + through(far_side.y);
    float opacity = clamp(veil.a - thinned, 0.0, veil.a);
    color = max(min(veil.rgb * (opacity / max(veil.a, 0.0001)) + color * (1.0 - opacity), cap), floor_level);
    float faded = min(fade.x > 0.0 ? clamp(position.y / fade.x, 0.0, 1.0) : 1.0, fade.y > 0.0 ? clamp(far_side.y / fade.y, 0.0, 1.0) : 1.0);
    gl_FragColor = vec4(color, 1.0) * coverage * faded;
}
