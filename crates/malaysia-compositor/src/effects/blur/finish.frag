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
uniform vec3 channel_mix;

float shape_distance(vec2 position, vec2 size, float corner_radius);

float through(float distance) {
    return edge.x * exp(-distance / edge.y) + edge.z * exp(-distance / edge.w);
}

void main() {
    vec2 inside = clamp(v_coords, 0.5 * texel, (valid - 0.5) * texel);
    vec3 color = texture2D(tex, inside).rgb;
    color = clamp(channel_mix.x * color + channel_mix.y * dot(color, vec3(1.0)) + channel_mix.z, 0.0, 1.0);
    float luma = dot(color, vec3(0.2126, 0.7152, 0.0722));
    color = clamp(luma + saturation * (color - luma), 0.0, 1.0);
    vec2 position = floor(frame_origin + v_coords.x * frame_across + v_coords.y * frame_down) + 0.5;
    vec2 far_side = frame_size - position;
    float thinned = through(position.x) + through(position.y) + through(far_side.x) + through(far_side.y);
    float opacity = clamp(veil.a - thinned, 0.0, veil.a);
    color = max(min(veil.rgb * (opacity / max(veil.a, 0.0001)) + color * (1.0 - opacity), cap), floor_level);
    gl_FragColor = vec4(color, 1.0) * clamp(shape_distance(position, frame_size, radius) + 0.5, 0.0, 1.0);
}
