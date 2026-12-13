const BACKGROUND_COLOR: vec3<f32> = vec3<f32>(0.6, 0.8, 1.0);
const LIGHT_COLOR: vec3<f32> = vec3<f32>(1.0, 0.95, 0.8);
const LIGHT_DIRECTION: vec3<f32> = vec3<f32>(-0.36, 0.8, 0.48);
const SHADOW_DARKNESS: f32 = 0.7;
const SHADOW_SHARPNESS: f32 = 10.0;
const SPECULAR_HIGHLIGHT: f32 = 40.0;
const SPECULAR_MULT: f32 = 0.25;
const SUN_SHARPNESS: f32 = 2.0;
const SUN_SIZE: f32 = 0.004;
const VIGNETTE_STRENGTH: f32 = 0.5;

@group(0) @binding(1) var out_tex: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(2) var coarse_tex: texture_2d<f32>;
// G-buffer do RTGI (só escrito com GI ligado): xyz = normal, w = distância (-1 = céu)
@group(0) @binding(3) var gbuf_out: texture_storage_2d<rgba16float, write>;
// rgb = albedo que recebe luz indireta (0 na bolinha), a = oclusão ambiente
@group(0) @binding(4) var albedo_out: texture_storage_2d<rgba8unorm, write>;

fn refraction(rd: vec3<f32>, n: vec3<f32>, p: f32) -> vec3<f32> {
    let dot_nd = dot(rd, n);
    let k = max(0.0, 1.0 - (p * p) * (1.0 - dot_nd * dot_nd));
    return p * (rd - dot_nd * n) + sqrt(k) * n;
}

fn calc_normal(p: vec4<f32>, dx: f32) -> vec3<f32> {
    let k = vec3<f32>(1.0, -1.0, 0.0);
    return normalize(
        k.xyy * de_scene(p + k.xyyz * dx) +
        k.yyx * de_scene(p + k.yyxz * dx) +
        k.yxy * de_scene(p + k.yxyz * dx) +
        k.xxx * de_scene(p + k.xxxz * dx)
    );
}

fn calc_ao(p: vec4<f32>, n: vec3<f32>, td: f32) -> f32 {
    let base = max(0.012 * td, 0.0015);
    var occ = 0.0;
    var w = 0.5;
    for (var i = 1; i <= 3; i++) {
        let h = base * f32(i * i);
        let d = de_scene(vec4<f32>(p.xyz + n * h, p.w));
        occ += max(h - d, 0.0) * w / h;
        w *= 0.5;
    }
    return clamp(1.0 - occ * 0.55, 0.4, 1.0);
}

struct MarchResult {
    p: vec4<f32>,
    d_td: vec2<f32>,
};

fn ray_march(ro_v4: vec4<f32>, ray: vec4<f32>, td_start: f32, max_steps: f32, fov_per_pixel: f32) -> MarchResult {
    var td = td_start;
    var p = ro_v4 + ray * td;
    var d = de_scene(p);

    if (d < 0.0 && td == 0.0) {
        var v: vec3<f32>;
        if (abs(u.marble_pos_rad.x) >= 999.0) {
            v = (-20.0 * u.marble_pos_rad.w) * u.cam_mat[2].xyz;
        } else {
            v = u.marble_pos_rad.xyz - u.cam_mat[3].xyz;
        }
        let denom = dot(v, ray.xyz);
        if (abs(denom) > 1e-6) {
            d = dot(v, v) / denom - u.marble_pos_rad.w;
        }
    }

    for (var s: f32 = 0.0; s < max_steps; s += 1.0) {
        let min_dist = max(fov_per_pixel * td, MIN_DIST);
        if (d < min_dist || td > MAX_DIST) {
            break;
        }
        td += d;
        p += ray * d;
        d = de_scene(p);
    }
    return MarchResult(p, vec2<f32>(d, td));
}

fn shadow_march(p_in: vec4<f32>, ray: vec4<f32>, fov_per_pixel: f32) -> f32 {
    var p = p_in;
    var d = de_scene(p);
    var td = 0.0;
    var min_d = 1.0;
    let max_shadow_steps = min(u.quality_flags.y / 6u, 140u);
    let min_k = 1.0 - SHADOW_DARKNESS;

    for (var s: u32 = 0u; s < max_shadow_steps; s++) {
        let min_dist = max(fov_per_pixel * td, MIN_DIST * 4.0);
        if (d < min_dist) {
            return min_k;
        }
        if (td > 14.0) {
            break;
        }
        td += d;
        p += ray * d;
        min_d = min(min_d, SHADOW_SHARPNESS * d / td);
        if (td >= 1.0 && min_d <= min_k) {
            return min_k;
        }
        d = de_scene(p);
    }
    return max(min_d * min(td, 1.0), min_k);
}

fn sky_color(ray_dir: vec3<f32>, vignette: f32) -> vec3<f32> {
    var sky = BACKGROUND_COLOR * vignette;
    let sun_spec = dot(ray_dir, LIGHT_DIRECTION) - 1.0 + SUN_SIZE;
    let sun_val = min(exp(sun_spec * SUN_SHARPNESS / SUN_SIZE), 1.0);
    sky += LIGHT_COLOR * sun_val;
    return sky;
}

struct SceneHit {
    col: vec4<f32>,
    p: vec4<f32>,
    td: f32,
    n: vec3<f32>,
    albedo: vec4<f32>,
    hit: bool,
};

fn sky_hit(col: vec3<f32>, p: vec4<f32>, td: f32) -> SceneHit {
    return SceneHit(vec4<f32>(col, 0.0), p, td, vec3<f32>(0.0), vec4<f32>(0.0), false);
}

fn trace_primary(ro_v4: vec4<f32>, ray: vec4<f32>, td_start: f32, vignette: f32, fov_per_pixel: f32) -> SceneHit {
    if (td_start > MAX_DIST) {
        return sky_hit(sky_color(ray.xyz, vignette), ro_v4, MAX_DIST);
    }

    let mr = ray_march(ro_v4, ray, td_start, f32(u.quality_flags.y), fov_per_pixel);
    var p = mr.p;
    let d = mr.d_td.x;
    let td = mr.d_td.y;

    let min_dist = max(fov_per_pixel * td, MIN_DIST);
    if (d >= min_dist) {
        return sky_hit(sky_color(ray.xyz, vignette), p, td);
    }

    let n = calc_normal(p, min_dist * 0.5);
    p = vec4<f32>(p.xyz - n * d, p.w);

    let orig_col = clamp(col_scene(p), vec4<f32>(0.0), vec4<f32>(1.0));
    var k = shadow_march(vec4<f32>(p.xyz + n * (MIN_DIST * 100.0), p.w), vec4<f32>(LIGHT_DIRECTION, 0.0), fov_per_pixel);
    let ao = calc_ao(p, n, td);

    let reflected = ray.xyz - 2.0 * dot(ray.xyz, n) * n;
    let spec_dot = max(dot(reflected, LIGHT_DIRECTION), 0.0);

    let is_rubber = (u.quality_flags.w & 2u) != 0u;
    if (orig_col.w > 0.5 && is_rubber) {
        // Material de borracha fosca/acetinada com faixa grafite sutil no equador
        let local_n = normalize(p.xyz - u.marble_pos_rad.xyz);
        let stripe = smoothstep(0.08, 0.13, abs(local_n.y));
        let base_rubber = mix(vec3<f32>(0.18, 0.19, 0.22), vec3<f32>(0.90, 0.26, 0.15), stripe);

        let wrap_diff = clamp((dot(n, LIGHT_DIRECTION) + 0.35) / 1.35, 0.0, 1.0);
        let light_k = max(min(k, SHADOW_DARKNESS * 0.55 * (wrap_diff - 1.0) + 1.0), 1.0 - SHADOW_DARKNESS);
        let satin_spec = pow(spec_dot, 9.0) * (0.14 * k);
        let rim = pow(1.0 - max(dot(-ray.xyz, n), 0.0), 3.0) * 0.10;

        var rgb = (base_rubber * LIGHT_COLOR * light_k + vec3<f32>(satin_spec) * LIGHT_COLOR) * ao;
        rgb += base_rubber * (0.14 + rim);
        return SceneHit(vec4<f32>(rgb, 1.0), p, td, n, vec4<f32>(0.0, 0.0, 0.0, ao), true);
    }

    let specular = pow(spec_dot, SPECULAR_HIGHLIGHT);
    var rgb = specular * LIGHT_COLOR * (k * SPECULAR_MULT);

    k = min(k, SHADOW_DARKNESS * 0.5 * (dot(n, LIGHT_DIRECTION) - 1.0) + 1.0);
    k = max(k, 1.0 - SHADOW_DARKNESS);
    rgb += orig_col.xyz * LIGHT_COLOR * k;
    // Com RTGI ligado, a luz ambiente constante é substituída pela luz indireta traçada (somada no blit)
    let gi_on = u.gi_ctrl.x != 0u;
    rgb = rgb * ao + orig_col.xyz * select(0.12, 0.0, gi_on);

    let gi_albedo = select(orig_col.xyz, vec3<f32>(0.0), orig_col.w > 0.5);
    return SceneHit(vec4<f32>(rgb, orig_col.w), p, td, n, vec4<f32>(gi_albedo, ao), true);
}

fn trace_secondary(ro_v4: vec4<f32>, ray: vec4<f32>, vignette: f32, fov_per_pixel: f32) -> vec3<f32> {
    let mr = ray_march(ro_v4, ray, 0.0, 150.0, fov_per_pixel);
    var p = mr.p;
    let d = mr.d_td.x;
    let td = mr.d_td.y;

    let min_dist = max(fov_per_pixel * td, MIN_DIST * 2.0);
    if (d >= min_dist) {
        return sky_color(ray.xyz, vignette);
    }

    let n = calc_normal(p, min_dist * 0.5);
    p = vec4<f32>(p.xyz - n * d, p.w);
    let orig_col = clamp(col_scene(p), vec4<f32>(0.0), vec4<f32>(1.0));

    let k = max(SHADOW_DARKNESS * 0.5 * (dot(n, LIGHT_DIRECTION) - 1.0) + 1.0, 1.0 - SHADOW_DARKNESS);
    return orig_col.xyz * LIGHT_COLOR * k + orig_col.xyz * 0.1;
}

fn fetch_coarse_td(px: u32, py: u32) -> f32 {
    let cdims = textureDimensions(coarse_tex);
    let max_cx = i32(cdims.x) - 1;
    let max_cy = i32(cdims.y) - 1;
    let fx = clamp(max(0, i32(px) - 2) / 4, 0, max_cx);
    let fy = clamp(max(0, i32(py) - 2) / 4, 0, max_cy);
    let fx1 = min(fx + 1, max_cx);
    let fy1 = min(fy + 1, max_cy);
    let d00 = textureLoad(coarse_tex, vec2<i32>(fx, fy), 0).x;
    let d10 = textureLoad(coarse_tex, vec2<i32>(fx1, fy), 0).x;
    let d01 = textureLoad(coarse_tex, vec2<i32>(fx, fy1), 0).x;
    let d11 = textureLoad(coarse_tex, vec2<i32>(fx1, fy1), 0).x;
    return min(min(d00, d10), min(d01, d11));
}

fn shade_ghost(ro: vec3<f32>, rd: vec3<f32>, hit_td: f32) -> vec4<f32> {
    if (u.ghost_pos_rad.w <= 0.0 || abs(u.ghost_pos_rad.x) >= 900.0) {
        return vec4<f32>(0.0);
    }
    let oc = ro - u.ghost_pos_rad.xyz;
    let b = dot(oc, rd);
    let c = dot(oc, oc) - u.ghost_pos_rad.w * u.ghost_pos_rad.w;
    let h = b * b - c;
    if (h < 0.0) {
        return vec4<f32>(0.0);
    }
    let t = -b - sqrt(h);
    if (t <= 0.0 || t >= hit_td) {
        return vec4<f32>(0.0);
    }
    let hp = ro + rd * t;
    let n = normalize(hp - u.ghost_pos_rad.xyz);
    let fresnel = pow(1.0 - abs(dot(rd, n)), 2.2);
    let alpha = clamp(0.18 + fresnel * 0.65, 0.0, 0.75);
    return vec4<f32>(vec3<f32>(0.25, 0.85, 1.0), alpha);
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dims = textureDimensions(out_tex);
    let checker = u.render_ctrl.x != 0u;
    let parity = u.render_ctrl.y;

    let py_u = gid.y;
    let px_u = select(gid.x, gid.x * 2u + ((py_u ^ parity) & 1u), checker);
    if (px_u >= dims.x || py_u >= dims.y) {
        return;
    }

    let res = vec2<f32>(f32(dims.x), f32(dims.y));
    let fov_per_pixel = 1.0 / max(res.x, 900.0);
    let td_start = fetch_coarse_td(px_u, py_u);
    let aa = i32(u.quality_flags.x);
    let aa_f = f32(aa);
    let thruster_on = (u.quality_flags.w & 1u) != 0u;
    let is_rubber = (u.quality_flags.w & 2u) != 0u;

    var col = vec3<f32>(0.0);
    for (var i = 0; i < aa; i++) {
        for (var j = 0; j < aa; j++) {
            let delta = vec2<f32>(f32(i), f32(j)) / aa_f;
            let sx = (f32(px_u) + delta.x) / res.x;
            let sy = 1.0 - ((f32(py_u) + delta.y) / res.y);
            let screen_pos = vec2<f32>(sx, sy);

            var uv = 2.0 * screen_pos - 1.0;
            uv.x *= res.x / res.y;

            let ray = u.cam_mat * normalize(vec4<f32>(uv.x, uv.y, -FOCAL_DIST, 0.0));
            let r = ray.xyz;
            let ro_v4 = u.cam_mat[3];
            let ro = ro_v4.xyz;

            let vignette = 1.0 - VIGNETTE_STRENGTH * length(screen_pos - vec2<f32>(0.5));
            let hit = trace_primary(ro_v4, ray, td_start, vignette, fov_per_pixel);
            let col_r = hit.col;
            let p_hit = hit.p;

            var sample_col: vec3<f32>;
            if (col_r.w > 0.5) {
                if (is_rubber) {
                    sample_col = col_r.xyz;
                    if (thruster_on) {
                        let n_rb = normalize(p_hit.xyz - u.marble_pos_rad.xyz);
                        let fres = pow(1.0 - abs(dot(r, n_rb)), 2.0);
                        sample_col += vec3<f32>(0.18, 0.8, 1.0) * (0.2 + fres * 0.85);
                    }
                } else {
                    var n = normalize(u.marble_pos_rad.xyz - p_hit.xyz);
                    var q = refraction(r, n, 1.0 / 1.5);
                    let p2 = p_hit.xyz + (dot(q, n) * 2.0 * u.marble_pos_rad.w) * q;
                    n = normalize(p2 - u.marble_pos_rad.xyz);
                    q = (dot(q, r) * 2.0) * q - r;
                    let refr = trace_secondary(
                        vec4<f32>(p2 + n * (MIN_DIST * 10.0), 1.0),
                        vec4<f32>(q, 0.0),
                        0.8,
                        fov_per_pixel,
                    );

                    n = normalize(p_hit.xyz - u.marble_pos_rad.xyz);
                    q = r - n * (2.0 * dot(r, n));
                    let refl = trace_secondary(
                        vec4<f32>(p_hit.xyz + n * (MIN_DIST * 10.0), 1.0),
                        vec4<f32>(q, 0.0),
                        0.8,
                        fov_per_pixel,
                    );

                    sample_col = refr * 0.6 + refl * 0.4 + col_r.xyz;

                    if (thruster_on) {
                        let fres = pow(1.0 - abs(dot(r, n)), 2.0);
                        sample_col += vec3<f32>(0.18, 0.8, 1.0) * (0.2 + fres * 0.85);
                    }
                }
            } else {
                sample_col = col_r.xyz;
            }

            if (i == 0 && j == 0 && u.gi_ctrl.x != 0u) {
                let pix = vec2<i32>(i32(px_u), i32(py_u));
                textureStore(gbuf_out, pix, vec4<f32>(hit.n, select(-1.0, hit.td, hit.hit)));
                textureStore(albedo_out, pix, hit.albedo);
            }

            let ghost = shade_ghost(ro, r, hit.td);
            sample_col = mix(sample_col, ghost.rgb, ghost.a);
            col += sample_col;
        }
    }

    col *= u.frac_col_exp.w / (aa_f * aa_f);
    textureStore(out_tex, vec2<i32>(i32(px_u), i32(py_u)), vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0));
}