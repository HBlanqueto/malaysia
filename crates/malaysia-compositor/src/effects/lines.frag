precision highp float;

varying vec2 v_coords;
uniform vec2 size;
uniform float width;
uniform float radius;
uniform vec4 outline;
uniform vec4 inner_line;
uniform vec4 side_outline;
uniform vec4 rim;
uniform float rim_last;
uniform float alpha;

float coverage(vec2 edge, float corner_radius);
float shape_distance(vec2 position, vec2 size, float corner_radius);
bool arrowed();

float rim_share(float depth) {
    float row = floor(depth / width);
    return dot(rim, vec4(equal(vec4(row), vec4(0.0, 1.0, 2.0, 3.0)))) + rim_last * float(row == 4.0);
}

void main() {
    vec2 position = floor(v_coords * size) + 0.5;
    vec2 edge = min(position, size - position);
    float outer_shape = coverage(edge, radius + width);
    float frame_shape = coverage(edge - width, radius);
    float inner_shape = coverage(edge - 2.0 * width, radius - width);
    float depth = edge.y - width;
    if (arrowed()) {
        float frame_distance = shape_distance(position - width, size - 2.0 * width, radius);
        outer_shape = clamp(frame_distance + width + 0.5, 0.0, 1.0);
        frame_shape = clamp(frame_distance + 0.5, 0.0, 1.0);
        inner_shape = clamp(frame_distance - width + 0.5, 0.0, 1.0);
        depth = frame_distance;
    }
    vec4 ring = edge.x < edge.y ? side_outline : outline;
    gl_FragColor = (ring * (outer_shape - frame_shape) + inner_line * (frame_shape - inner_shape)
        + vec4(vec3(rim_share(depth) * frame_shape), 0.0)) * alpha;
}
