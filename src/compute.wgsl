struct SpriteUniform {
    uv: vec2<u32>,
    // data: vec4<u32>,
};

@group(0) @binding(0)
var texture: texture_storage_2d<r32uint, read_write>;

// @group(1) @binding(0)
// var<uniform> sprite: SpriteUniform;

@compute @workgroup_size(8, 8, 1)
fn main(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
        textureStore(texture, vec2(i32(gid.x), i32(gid.y)), vec4(1, 0, 0, 1));
}
