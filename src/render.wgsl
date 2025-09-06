// Vertex
struct AspectRatioUniform {
    matrix: mat4x4<f32>,
};

@group(0) @binding(0)
var texture: texture_storage_2d<r32uint, read>;

@group(1) @binding(0)
var<uniform> aspect_ratio: AspectRatioUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) tex_coord: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coord: vec2<f32>,
};

@vertex
fn vs_main(
    model: VertexInput,
) -> VertexOutput {
    var out: VertexOutput;
    out.tex_coord = model.tex_coord;
    out.clip_position = aspect_ratio.matrix * vec4<f32>(model.position, 1.0);
    return out;
}


@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let size: vec2<u32> = textureDimensions(texture);
    let loadCoord: vec2<i32> = vec2<i32>(
        i32(in.tex_coord[0] * f32(size.x - 1u)),
        i32(in.tex_coord[1] * f32(size.y - 1u)),
    );
    let value: f32 = f32(textureLoad(texture, loadCoord).x);
    return vec4<f32>(value, 0.0, 0.0, 1.0);
}

