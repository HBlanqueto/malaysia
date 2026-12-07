
uniform vec4 curve;
uniform float rise;

float slope(vec4 bezier, float t) {
    float w = 1.0 - t;
    return 3.0 * w * w * (bezier.y - bezier.x)
        + 6.0 * w * t * (bezier.z - bezier.y)
        + 3.0 * t * t * (bezier.w - bezier.z);
}

float signed_distance(vec2 edge, float corner_radius) {
    float u = max(edge.x, edge.y);
    float v = min(edge.x, edge.y);
    vec4 bezier = curve * corner_radius;
    if (u >= bezier.x) {
        return v;
    }
    if (u >= bezier.w) {
        float corner_rise = rise * corner_radius;
        float t = (bezier.x - u) / (bezier.x - bezier.w);
        for (int iteration = 0; iteration < 2; iteration++) {
            float w = 1.0 - t;
            float position = w * w * w * bezier.x
                + 3.0 * w * w * t * bezier.y
                + 3.0 * w * t * t * bezier.z
                + t * t * t * bezier.w;
            t = clamp(t - (position - u) / slope(bezier, t), 0.0, 1.0);
        }
        float tangent = slope(bezier, t);
        return (v - corner_rise * t * t * t) * abs(tangent)
            / length(vec2(tangent, 3.0 * corner_rise * t * t));
    }
    return corner_radius - length(vec2(corner_radius) - vec2(u, v));
}

float coverage(vec2 edge, float corner_radius) {
    return clamp(signed_distance(edge, corner_radius) + 0.5, 0.0, 1.0);
}

uniform vec4 arrow;
uniform float arrow_slope;
uniform float arrow_edge;

float triangle_distance(vec2 point, vec2 base) {
    point.x = abs(point.x);
    vec2 to_side = point - base * clamp(dot(point, base) / dot(base, base), 0.0, 1.0);
    vec2 to_base = point - base * vec2(clamp(point.x / base.x, 0.0, 1.0), 1.0);
    vec2 nearest = min(
        vec2(dot(to_side, to_side), point.y * base.x - point.x * base.y),
        vec2(dot(to_base, to_base), base.y - point.y)
    );
    return sqrt(nearest.x) * sign(nearest.y);
}

float smooth_max(float a, float b, float width) {
    float blend = max(width - abs(a - b), 0.0) / max(width, 0.0001);
    return max(a, b) + blend * blend * width * 0.25;
}

bool arrowed() {
    return arrow.y > 0.0;
}

float shape_distance(vec2 position, vec2 size, float corner_radius) {
    if (!arrowed()) {
        return signed_distance(min(position, size - position), corner_radius);
    }
    if (arrow_edge > 1.5) {
        position = position.yx;
        size = size.yx;
    }
    if (mod(arrow_edge, 2.0) > 0.5) {
        position.y = size.y - position.y;
    }
    vec2 body = position - vec2(0.0, arrow.y);
    vec2 body_size = size - vec2(0.0, arrow.y);
    float depth = arrow.y - arrow.z + arrow.w;
    vec2 apex = vec2(arrow.x, arrow.z);
    float spike = triangle_distance(position - apex, vec2(depth * arrow_slope, depth)) + arrow.z;
    return smooth_max(signed_distance(min(body, body_size - body), corner_radius), spike, arrow.w);
}
