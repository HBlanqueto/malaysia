precision highp float;

varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
uniform vec4 fill_0;
uniform vec4 fill_1;
uniform vec4 fill_2;
uniform vec4 fill_3;
uniform vec4 ring_0;
uniform vec4 ring_1;
uniform vec4 ring_2;
uniform vec4 halo;
uniform float halo_blur;
uniform float halo_drop;
uniform vec4 backdrop;
uniform vec3 metrics;
uniform vec2 press;
uniform vec4 glyph;
uniform float glyph_radius;
uniform vec4 glyph_starts;
uniform vec4 glyph_middles;
uniform vec4 glyph_ends;

float erf(float x) {
    float a = abs(x);
    float v = 1.0 + (0.278393 + (0.230389 + 0.078108 * (a * a)) * a) * a;
    v *= v;
    return sign(x) - sign(x) / (v * v);
}

vec4 over(vec4 color, float share, vec4 below) {
    float opacity = color.a * share;
    return vec4(color.rgb * opacity, opacity) + below * (1.0 - opacity);
}

float side_distance(vec2 point, vec2 start, vec2 end) {
    vec2 side = end - start;
    vec2 offset = point - start;
    return length(offset - side * clamp(dot(offset, side) / max(dot(side, side), 0.0001), 0.0, 1.0));
}

float turn(vec2 point, vec2 start, vec2 end) {
    vec2 side = end - start;
    vec2 offset = point - start;
    return side.x * offset.y - side.y * offset.x;
}

float triangle_distance(vec2 point, vec2 a, vec2 b, vec2 c) {
    float outline = min(min(side_distance(point, a, b), side_distance(point, b, c)), side_distance(point, c, a));
    vec3 turns = vec3(turn(point, a, b), turn(point, b, c), turn(point, c, a));
    bool inside = all(greaterThan(turns, vec3(0.0))) || all(lessThan(turns, vec3(0.0)));
    return inside ? -outline : outline;
}

void main() {
    float diameter = metrics.x;
    float radius = diameter * 0.5;
    float side = diameter + 2.0 * metrics.y;
    float point_size = size.x / side * press.x;
    vec2 point = ((floor(v_coords * size) + 0.5) / size - 0.5) * side / press.x;
    float depth = radius - length(point);
    float disc = clamp(depth * point_size + 0.5, 0.0, 1.0);
    float ring = 1.0 - clamp((depth - metrics.z) * point_size + 0.5, 0.0, 1.0);
    float height = clamp(point.y / diameter + 0.5, 0.0, 1.0);
    vec3 fill_steps = clamp(height * 3.0 - vec3(0.0, 1.0, 2.0), 0.0, 1.0);
    vec2 ring_steps = clamp(height * 2.0 - vec2(0.0, 1.0), 0.0, 1.0);
    vec4 fill = mix(mix(mix(fill_0, fill_1, fill_steps.x), fill_2, fill_steps.y), fill_3, fill_steps.z);
    vec4 ring_color = mix(mix(ring_0, ring_1, ring_steps.x), ring_2, ring_steps.y);

    vec2 glyph_point = point + radius;
    float glyph_distance = min(
        triangle_distance(glyph_point, glyph_starts.xy, glyph_middles.xy, glyph_ends.xy),
        triangle_distance(glyph_point, glyph_starts.zw, glyph_middles.zw, glyph_ends.zw)
    );
    float inked = clamp((glyph_radius - glyph_distance) * point_size + 0.5, 0.0, 1.0);

    vec4 body = press.y > 0.0 ? over(backdrop, 1.0, vec4(0.0)) : vec4(0.0);
    body = over(fill, 1.0, body);
    body = over(ring_color, ring, body);
    body = over(glyph, inked, body);
    body.rgb = min(body.rgb / (1.0 - press.y), vec3(body.a));

    float lowered = radius - length(point - vec2(0.0, halo_drop)) - halo_blur * halo_blur / diameter;
    float shade = 0.5 + 0.5 * erf(lowered * sqrt(0.5) / halo_blur);
    gl_FragColor = (body * disc + over(halo, shade, vec4(0.0)) * (1.0 - disc)) * alpha;
}
