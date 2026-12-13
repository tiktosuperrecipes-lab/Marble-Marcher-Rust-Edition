const FRACTAL_ITER: i32 = 16;
const FOCAL_DIST: f32 = 1.73205080757;
const MAX_DIST: f32 = 30.0;
const MIN_DIST: f32 = 1e-5;

struct Uniforms {
    cam_mat: mat4x4<f32>,
    marble_pos_rad: vec4<f32>,   // xyz = iMarblePos, w = iMarbleRad
    flag_pos_scale: vec4<f32>,   // xyz = iFlagPos,   w = iFlagScale
    frac_shift_scale: vec4<f32>, // xyz = iFracShift, w = iFracScale
    frac_col_exp: vec4<f32>,     // xyz = iFracCol,   w = iExposure
    frac_trig: vec4<f32>,        // x = sin1, y = cos1, z = sin2, w = cos2
    ghost_pos_rad: vec4<f32>,    // xyz = ghostPos,   w = ghostRad
    quality_flags: vec4<u32>,    // x = aa, y = max_marches, z = free_cam, w = thruster_active
    render_ctrl: vec4<u32>,      // x = checkerboard, y = parity, z = full_w, w = full_h
    prev_cam_mat: mat4x4<f32>,   // câmera do frame anterior (reprojeção do RTGI)
    gi_ctrl: vec4<u32>,          // x = nível RTGI (0 = off), y = frame_index, z = passos do raio, w = passos da sombra
    gi_params: vec4<f32>,        // x = histórico máx., y = reset (1 = descarta histórico), z = cone, w = intensidade
};

@group(0) @binding(0) var<uniform> u: Uniforms;

fn de_sphere(p: vec4<f32>, r: f32) -> f32 {
    return (length(p.xyz) - r) / p.w;
}

fn de_box(p: vec4<f32>, s: vec3<f32>) -> f32 {
    let a = abs(p.xyz) - s;
    return (min(max(max(a.x, a.y), a.z), 0.0) + length(max(a, vec3<f32>(0.0)))) / p.w;
}

fn de_capsule(p_in: vec4<f32>, h: f32, r: f32) -> f32 {
    let py = p_in.y - clamp(p_in.y, -h, h);
    return (length(vec3<f32>(p_in.x, py, p_in.z)) - r) / p_in.w;
}

fn de_fractal(p_in: vec4<f32>) -> f32 {
    var px = p_in.xyz;
    var pw = p_in.w;
    let s1 = u.frac_trig.x;
    let c1 = u.frac_trig.y;
    let s2 = u.frac_trig.z;
    let c2 = u.frac_trig.w;
    let scale = u.frac_shift_scale.w;
    let shift = u.frac_shift_scale.xyz;

    for (var i = 0; i < FRACTAL_ITER; i++) {
        px = abs(px);

        let rx = c1 * px.x + s1 * px.y;
        let ry = c1 * px.y - s1 * px.x;
        px.x = rx;
        px.y = ry;

        var a = min(px.x - px.y, 0.0);
        px.x -= a;
        px.y += a;
        a = min(px.x - px.z, 0.0);
        px.x -= a;
        px.z += a;
        a = min(px.y - px.z, 0.0);
        px.y -= a;
        px.z += a;

        let ry2 = c2 * px.y + s2 * px.z;
        let rz2 = c2 * px.z - s2 * px.y;
        px.y = ry2;
        px.z = rz2;

        px = px * scale + shift;
        pw *= scale;
    }

    let d = abs(px) - vec3<f32>(6.0);
    return (min(max(max(d.x, d.y), d.z), 0.0) + length(max(d, vec3<f32>(0.0)))) / pw;
}

fn col_fractal(p_in: vec4<f32>) -> vec4<f32> {
    var px = p_in.xyz;
    var pw = p_in.w;
    var orbit = vec3<f32>(0.0);
    let s1 = u.frac_trig.x;
    let c1 = u.frac_trig.y;
    let s2 = u.frac_trig.z;
    let c2 = u.frac_trig.w;
    let scale = u.frac_shift_scale.w;
    let shift = u.frac_shift_scale.xyz;
    let col_mul = u.frac_col_exp.xyz;

    for (var i = 0; i < FRACTAL_ITER; i++) {
        px = abs(px);

        let rx = c1 * px.x + s1 * px.y;
        let ry = c1 * px.y - s1 * px.x;
        px.x = rx;
        px.y = ry;

        var a = min(px.x - px.y, 0.0);
        px.x -= a;
        px.y += a;
        a = min(px.x - px.z, 0.0);
        px.x -= a;
        px.z += a;
        a = min(px.y - px.z, 0.0);
        px.y -= a;
        px.z += a;

        let ry2 = c2 * px.y + s2 * px.z;
        let rz2 = c2 * px.z - s2 * px.y;
        px.y = ry2;
        px.z = rz2;

        px = px * scale + shift;
        pw *= scale;
        orbit = max(orbit, px * col_mul);
    }

    let d = abs(px) - vec3<f32>(6.0);
    let dist = (min(max(max(d.x, d.y), d.z), 0.0) + length(max(d, vec3<f32>(0.0)))) / pw;
    return vec4<f32>(orbit, dist);
}

fn de_marble(p: vec4<f32>) -> f32 {
    return de_sphere(p - vec4<f32>(u.marble_pos_rad.xyz, 0.0), u.marble_pos_rad.w);
}

fn col_marble(p: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, de_marble(p));
}

fn de_flag(p: vec4<f32>) -> f32 {
    let m_rad = u.marble_pos_rad.w;
    let f_pos = u.flag_pos_scale.xyz + vec3<f32>(1.5, 4.0, 0.0) * u.flag_pos_scale.w;
    let d1 = de_box(p - vec4<f32>(f_pos, 0.0), vec3<f32>(1.5, 0.8, 0.08) * m_rad);
    let pole_pos = u.flag_pos_scale.xyz + vec3<f32>(0.0, u.flag_pos_scale.w * 2.4, 0.0);
    let d2 = de_capsule(p - vec4<f32>(pole_pos, 0.0), m_rad * 2.4, m_rad * 0.18);
    return min(d1, d2);
}

fn col_flag(p: vec4<f32>) -> vec4<f32> {
    let m_rad = u.marble_pos_rad.w;
    let f_pos = u.flag_pos_scale.xyz + vec3<f32>(1.5, 4.0, 0.0) * u.flag_pos_scale.w;
    let d1 = de_box(p - vec4<f32>(f_pos, 0.0), vec3<f32>(1.5, 0.8, 0.08) * m_rad);
    let pole_pos = u.flag_pos_scale.xyz + vec3<f32>(0.0, u.flag_pos_scale.w * 2.4, 0.0);
    let d2 = de_capsule(p - vec4<f32>(pole_pos, 0.0), m_rad * 2.4, m_rad * 0.18);
    if (d1 < d2) {
        return vec4<f32>(1.0, 0.2, 0.1, d1);
    }
    return vec4<f32>(0.9, 0.9, 0.1, d2);
}

fn de_scene(p: vec4<f32>) -> f32 {
    var d = de_fractal(p);
    d = min(d, de_marble(p));
    d = min(d, de_flag(p));
    return d;
}

fn col_scene(p: vec4<f32>) -> vec4<f32> {
    var col = col_fractal(p);
    let col_f = col_flag(p);
    if (col_f.w < col.w) {
        col = col_f;
    }
    let col_m = col_marble(p);
    if (col_m.w < col.w) {
        return vec4<f32>(col_m.xyz, 1.0);
    }
    return vec4<f32>(col.xyz, 0.0);
}