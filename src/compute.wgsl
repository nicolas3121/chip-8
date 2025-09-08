@group(0) @binding(0)
var texture: texture_storage_2d<r32uint, read_write>;
@group(0) @binding(1)
var<uniform> uv: vec2<u32>;
@group(0) @binding(2)
var<uniform> sprite: vec4<u32>;
// @group(1) @binding(0)
// var<uniform> sprite: SpriteUniform;

@compute @workgroup_size(8, 8, 1)
fn draw_sprite(
    @builtin(global_invocation_id) gid: vec3<u32>,
) {
    let dims: vec2<u32> = textureDimensions(texture);
    let row = (sprite[gid.y / 4u] >> ((gid.y % 4u) * 8u)) & 255u;
    let pixel = (row >> (7u - gid.x)) & 1u;

    if gid.x < dims.x && gid.y < dims.y {
        let current = textureLoad(texture, vec2(i32(uv[0] + gid.x), i32(uv[1] + gid.y)))[0];
        let next = pixel ^ current;
        textureStore(texture, vec2(i32(uv[0] + gid.x), i32(uv[1] + gid.y)), vec4(next, 0u, 0u, 1u));
    }
}

@compute @workgroup_size(8, 8, 1)
fn clear_screen(
    @builtin(global_invocation_id) gid: vec3<u32>,
) {
    textureStore(texture, vec2(i32(gid.x), i32(gid.y)), vec4(0, 0, 0, 1));
}