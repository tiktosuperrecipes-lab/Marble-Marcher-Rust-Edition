// RTGI passo 1: 1 raio difuso (amostragem cosseno) por texel em meia resolução, traçado pelo SDF do fractal
@group(0) @binding(1) var gbuf_tex: texture_2d<f32>;
@group(0) @binding(2) var raw_out: texture_storage_2d<rgba16float, write>;

fn pcg(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn rand01(seed: ptr<function, u32>) -> f32 {
    *seed = pcg(*seed);
    return f32(*seed >> 8u) * (1.0 / 16777216.0);
}

// Direção com distribuição cosseno no hemisfério de n (base ortonormal sem branches, Duff et al. 2017)
fn cosine_dir(n: vec3<f32>, r1: f32, r2: f32) -> vec3<f32> {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    let t = vec3<f32>(1.0 + s * n.x * n.x * a, s * b, -s * n.x);
    let bt = vec3<f32>(b, s + n.y * n.y * a, -n.y);
    let phi = 6.28318530718 * r1;
    let r = sqrt(r2);
    return normalize(t * (r * cos(phi)) + bt * (r * sin(phi)) + n * sqrt(max(1.0 - r2, 0.0)));
}

fn gi_normal(p: vec4<f32>, dx: f32) -> vec3<f32> {
    let k = vec3<f32>(1.0, -1.0, 0.0);
    return normalize(
        k.xyy * de_scene(p + k.xyyz * dx) +
        k.yyx * de_scene(p + k.yyxz * dx) +
        k.yxy * de_scene(p + k.yxyz * dx) +
        k.xxx * de_scene(p + k.xxxz * dx)
    );
}

// Sombra do sol no ponto secundário (curta e dura: o filtro suaviza)
fn gi_sun_visibility(p: vec3<f32>, eps: f32) -> f32 {
    var t = eps;
    for (var s = 0u; s < u.gi_ctrl.w; s++) {
        let d = de_scene(vec4<f32>(p + GI_SUN_DIR * t, 1.0));
        if (d < eps + t * u.gi_params.z) {
            return 0.0;
        }
        t += d;
        if (t > GI_MAX_DIST) {
            break;
        }
    }
    return 1.0;
}

fn sky_radiance(rd: vec3<f32>) -> vec3<f32> {
    // Sem o disco do sol: a luz direta já é calculada no passe principal
    return GI_SKY_COLOR * (0.55 + 0.45 * clamp(rd.y, 0.0, 1.0));
}

fn shade_gi_hit(p: vec3<f32>, eps: f32) -> vec3<f32> {
    let p4 = vec4<f32>(p, 1.0);
    let n = gi_normal(p4, eps * 0.5);
    let albedo = clamp(col_scene(p4).xyz, vec3<f32>(0.0), vec3<f32>(1.0));
    var sun = max(dot(n, GI_SUN_DIR), 0.0);
    if (sun > 0.0 && u.gi_ctrl.w > 0u) {
        sun *= gi_sun_visibility(p + n * (eps * 2.0), eps);
    }
    // Termo ambiente aproxima os rebotes seguintes
    return albedo * (GI_SUN_COLOR * sun + GI_SKY_COLOR * 0.12);
}

fn trace_gi_ray(ro: vec3<f32>, rd: vec3<f32>, footprint: f32) -> vec3<f32> {
    var t = 0.0;
    for (var s = 0u; s < u.gi_ctrl.z; s++) {
        let p = ro + rd * t;
        let d = de_scene(vec4<f32>(p, 1.0));
        // Cone: a precisão exigida relaxa com a distância (luz indireta é de baixa frequência)
        let eps = footprint + t * u.gi_params.z;
        if (d < eps) {
            return shade_gi_hit(p, eps);
        }
        t += d;
        if (t > GI_MAX_DIST) {
            return sky_radiance(rd);
        }
    }
    // Passos esgotados: quase sempre um vão estreito, trata como ocluído
    return vec3<f32>(0.0);
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dims = textureDimensions(raw_out);
    if (gid.x >= dims.x || gid.y >= dims.y) {
        return;
    }
    let fp = full_pixel(vec2<i32>(gid.xy));
    let g = textureLoad(gbuf_tex, fp, 0);
    if (g.w < 0.0) {
        textureStore(raw_out, vec2<i32>(gid.xy), vec4<f32>(0.0, 0.0, 0.0, -1.0));
        return;
    }

    let n = normalize(g.xyz);
    let td = g.w;
    let rd = camera_ray_dir(u.cam_mat, vec2<f32>(fp));
    let footprint = max(td * gi_fov_per_pixel(), MIN_DIST * 10.0);
    let p0 = u.cam_mat[3].xyz + rd * td + n * (footprint * 4.0);

    var seed = pcg(gid.x + pcg(gid.y + pcg(u.gi_ctrl.y)));
    let dir = cosine_dir(n, rand01(&seed), rand01(&seed));
    var radiance = trace_gi_ray(p0, dir, footprint);
    if (any(radiance != radiance)) {
        radiance = vec3<f32>(0.0);
    }
    radiance = min(radiance, vec3<f32>(GI_MAX_RADIANCE));
    textureStore(raw_out, vec2<i32>(gid.xy), vec4<f32>(radiance, td));
}
