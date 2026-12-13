// Funções compartilhadas pelos passes de RTGI (concatenado depois de fractal_math.wgsl)
const GI_SUN_DIR: vec3<f32> = vec3<f32>(-0.36, 0.8, 0.48);
const GI_SUN_COLOR: vec3<f32> = vec3<f32>(1.0, 0.95, 0.8);
const GI_SKY_COLOR: vec3<f32> = vec3<f32>(0.6, 0.8, 1.0);
const GI_MAX_DIST: f32 = 12.0;
const GI_MAX_RADIANCE: f32 = 4.0;

fn render_res() -> vec2<f32> {
    return vec2<f32>(f32(u.render_ctrl.z), f32(u.render_ctrl.w));
}

fn gi_fov_per_pixel() -> f32 {
    return 1.0 / max(render_res().x, 900.0);
}

// Pixel em resolução cheia correspondente a um texel do GI (meia resolução)
fn full_pixel(g: vec2<i32>) -> vec2<i32> {
    let res = vec2<i32>(i32(u.render_ctrl.z), i32(u.render_ctrl.w));
    return clamp(g * 2, vec2<i32>(0), res - 1);
}

// Mesma projeção do raymarch principal (pixel sem offset de AA)
fn camera_ray_dir(m: mat4x4<f32>, pix: vec2<f32>) -> vec3<f32> {
    let res = render_res();
    var uv = vec2<f32>(pix.x / res.x, 1.0 - pix.y / res.y) * 2.0 - 1.0;
    uv.x *= res.x / res.y;
    return (m * normalize(vec4<f32>(uv.x, uv.y, -FOCAL_DIST, 0.0))).xyz;
}
