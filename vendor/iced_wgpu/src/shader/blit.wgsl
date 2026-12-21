// Fuseau: meshes are drawn at `factor` times the window's resolution on
// each axis. Average the block of texels under each pixel of the window;
// with a factor of 1 that copies the texture, as the sampler used to.
var<private> uvs: array<vec2<f32>, 6> = array<vec2<f32>, 6>(
    vec2<f32>(0.0, 0.0),
    vec2<f32>(1.0, 0.0),
    vec2<f32>(1.0, 1.0),
    vec2<f32>(0.0, 0.0),
    vec2<f32>(0.0, 1.0),
    vec2<f32>(1.0, 1.0)
);

// x: the factor. The rest pads the binding to 16 bytes.
@group(0) @binding(0) var<uniform> u_constants: vec4<u32>;
@group(1) @binding(0) var u_texture: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let uv = uvs[vertex_index];

    return vec4<f32>(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let factor = i32(u_constants.x);
    let corner = vec2<i32>(position.xy) * factor;

    var sum = vec4<f32>(0.0);

    for (var y = 0; y < factor; y++) {
        for (var x = 0; x < factor; x++) {
            sum += textureLoad(u_texture, corner + vec2<i32>(x, y), 0);
        }
    }

    return sum / f32(factor * factor);
}
