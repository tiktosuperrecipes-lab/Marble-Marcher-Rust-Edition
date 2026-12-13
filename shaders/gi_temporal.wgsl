// RTGI passo 2: reprojeta o histórico do frame anterior e acumula a amostra nova
@group(0) @binding(1) var gbuf_tex: texture_2d<f32>;
@group(0) @binding(2) var raw_tex: texture_2d<f32>;
@group(0) @binding(3) var hist_prev: texture_2d<f32>;
@group(0) @binding(4) var hist_depth_prev: texture_2d<f32>;
@group(0) @binding(5) var hist_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var depth_out: texture_storage_2d<r32float, write>;

// Projeta um ponto do mundo na tela da câmera anterior (coordenadas de pixel em resolução cheia)
fn project_prev(world: vec3<f32>) -> vec3<f32> {
    let m = u.prev_cam_mat;
    let rot = mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz);
    let local = transpose(rot) * (world - m[3].xyz);
    if (local.z > -1e-6) {
        return vec3<f32>(-1.0);
    }
    let res = render_res();
    let uv = local.xy * (FOCAL_DIST / -local.z);
    let sx = (uv.x * res.y / res.x + 1.0) * 0.5;
    let sy = (uv.y + 1.0) * 0.5;
    return vec3<f32>(sx * res.x, (1.0 - sy) * res.y, 1.0);
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dims = vec2<i32>(textureDimensions(hist_out));
    let c = vec2<i32>(gid.xy);
    if (c.x >= dims.x || c.y >= dims.y) {
        return;
    }

    let raw = textureLoad(raw_tex, c, 0);
    let depth = raw.w;
    if (depth < 0.0) {
        textureStore(hist_out, c, vec4<f32>(0.0));
        textureStore(depth_out, c, vec4<f32>(-1.0));
        return;
    }

    let rd = camera_ray_dir(u.cam_mat, vec2<f32>(full_pixel(c)));
    let world = u.cam_mat[3].xyz + rd * depth;

    var hist = vec4<f32>(0.0);
    var wsum = 0.0;
    if (u.gi_params.y < 0.5) {
        let prev = project_prev(world);
        if (prev.z > 0.0) {
            let expected = length(world - u.prev_cam_mat[3].xyz);
            let tol = expected * 0.03 + 1e-4;
            let hp = prev.xy * 0.5;
            let base = vec2<i32>(floor(hp));
            let f = hp - floor(hp);
            for (var oy = 0; oy < 2; oy++) {
                for (var ox = 0; ox < 2; ox++) {
                    let q = base + vec2<i32>(ox, oy);
                    if (q.x < 0 || q.y < 0 || q.x >= dims.x || q.y >= dims.y) {
                        continue;
                    }
                    let d_prev = textureLoad(hist_depth_prev, q, 0).x;
                    if (d_prev < 0.0 || abs(d_prev - expected) > tol) {
                        continue;
                    }
                    let w = select(1.0 - f.x, f.x, ox == 1) * select(1.0 - f.y, f.y, oy == 1);
                    hist += textureLoad(hist_prev, q, 0) * w;
                    wsum += w;
                }
            }
        }
    }

    var col = raw.rgb;
    var len = 1.0;
    if (wsum > 1e-3) {
        hist /= wsum;
        len = min(hist.a + 1.0, u.gi_params.x);
        col = mix(hist.rgb, raw.rgb, 1.0 / len);
    }
    textureStore(hist_out, c, vec4<f32>(col, len));
    textureStore(depth_out, c, vec4<f32>(depth));
}
