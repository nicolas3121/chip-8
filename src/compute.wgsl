@group(0) @binding(0)
var texture: texture_storage_2d<r32uint, read_write>;

@compute @workgroup_size(8, 8)
fn main(
    @builtin(global_invocation_id) gid: vec3<u32>
) {
	if (gid.x % 2 == 0 && gid.y % 2 == 0) {
    textureStore(texture, vec2(i32(gid.x), i32(gid.y)), vec4(1, 0, 0, 1));

	}
}
