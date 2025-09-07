struct SpriteUniform {
    uv: vec2<u32>,
    // data: vec4<u32>,
};

@group(0) @binding(0)
var texture: texture_storage_2d<r32uint, read_write>;
@group(0) @binding(1)
var<uniform> uv: vec2<u32>;
@group(0) @binding(2)
var<uniform> sprite: vec4<u32>;
// @group(1) @binding(0)
// var<uniform> sprite: SpriteUniform;

@compute @workgroup_size(8, 8, 1)
fn main(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let row = (sprite[gid.y / 4u] >> ((gid.y % 4u) * 8u)) & 255u;
    let col = row & (128u >> gid.x);
    if col != 0 {
        textureStore(texture, vec2(i32(uv[0] + gid.x), i32(uv[1] + gid.y)), vec4(1, 0, 0, 1));

    }
}
