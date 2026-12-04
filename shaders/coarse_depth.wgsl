@group(0) @binding(1) var coarse_out: texture_storage_2d<r32float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let cdims = textureDimensions(coarse_out);
    if (gid.x >= cdims.x || gid.y >= cdims.y) {
        return;
    }

    let res = vec2<f32>(f32(u.render_ctrl.z), f32(u.render_ctrl.w));
    let px = min(f32(gid.x * 4u) + 2.0, res.x - 0.5);
    let py = min(f32(gid.y * 4u) + 2.0, res.y - 0.5);

    let sx = px / res.x;
    let sy = 1.0 - (py / res.y);
    var uv = vec2<f32>(sx, sy) * 2.0 - 1.0;
    uv.x *= res.x / res.y;

    let ray = u.cam_mat * normalize(vec4<f32>(uv.x, uv.y, -FOCAL_DIST, 0.0));
    let ro = u.cam_mat[3];

    let cone_tan = 5.0 / (FOCAL_DIST * res.y);
    var td = 0.0;
    var d = de_scene(ro);

    if (d <= 0.0) {
        textureStore(coarse_out, vec2<i32>(gid.xy), vec4<f32>(0.0));
        return;
    }

    for (var s = 0; s < 140; s++) {
        let cone_r = td * cone_tan;
        if (d <= cone_r + 1e-4) {
            break;
        }
        if (td > MAX_DIST) {
            textureStore(coarse_out, vec2<i32>(gid.xy), vec4<f32>(MAX_DIST + 2.0));
            return;
        }
        td += (d - cone_r) * 0.75;
        d = de_scene(ro + ray * td);
    }

    let safe_td = max(0.0, td - td * cone_tan * 2.5 - 0.004);
    textureStore(coarse_out, vec2<i32>(gid.xy), vec4<f32>(safe_td));
}