struct BlitUniforms {
    checkerboard: u32,
    frame_parity: u32,
    gi_enabled: u32,
    _pad0: u32,
    gi_scale: vec4<f32>, // x = intensidade do GI * exposição
};

@group(0) @binding(0) var ray_tex: texture_2d<f32>;
@group(0) @binding(1) var ray_sampler: sampler;
@group(0) @binding(2) var<uniform> blit_u: BlitUniforms;
@group(0) @binding(3) var gi_tex: texture_2d<f32>;     // meia resolução: rgb = luz indireta, a = distância
@group(0) @binding(4) var albedo_tex: texture_2d<f32>; // rgb = albedo, a = oclusão ambiente
@group(0) @binding(5) var gbuf_tex: texture_2d<f32>;   // w = distância (-1 = céu)

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    let x = f32((vid & 1u) << 2u) - 1.0;
    let y = f32((vid & 2u) << 1u) - 1.0;

    var out: VsOut;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

fn checkerboard_resolve(t: vec2<i32>, dims: vec2<i32>) -> vec3<f32> {
    let is_fresh = ((u32(t.x) ^ u32(t.y) ^ blit_u.frame_parity) & 1u) == 0u;
    let center = textureLoad(ray_tex, t, 0).rgb;
    if (is_fresh) {
        return center;
    }

    let n_l = textureLoad(ray_tex, vec2<i32>(max(t.x - 1, 0), t.y), 0).rgb;
    let n_r = textureLoad(ray_tex, vec2<i32>(min(t.x + 1, dims.x - 1), t.y), 0).rgb;
    let n_u = textureLoad(ray_tex, vec2<i32>(t.x, max(t.y - 1, 0)), 0).rgb;
    let n_d = textureLoad(ray_tex, vec2<i32>(t.x, min(t.y + 1, dims.y - 1)), 0).rgb;
    let avg = (n_l + n_r + n_u + n_d) * 0.25;

    // Filtro adaptativo: se a câmera girou rápido e o pixel antigo diverge muito, usa os vizinhos novos
    let diff = abs(dot(center - avg, vec3<f32>(0.299, 0.587, 0.114)));
    let blend_w = select(0.35, 1.0, diff > 0.12);
    return mix(center, avg, blend_w);
}

// Upsampling bilateral: só mistura texels do GI com profundidade parecida com a do pixel
fn gi_upsample(t: vec2<i32>, depth: f32) -> vec3<f32> {
    let gdims = vec2<i32>(textureDimensions(gi_tex));
    let hp = vec2<f32>(t) * 0.5;
    let base = vec2<i32>(floor(hp));
    let f = hp - floor(hp);
    let tol = depth * 0.04 + 1e-4;

    var sum = vec3<f32>(0.0);
    var wsum = 0.0;
    for (var oy = 0; oy < 2; oy++) {
        for (var ox = 0; ox < 2; ox++) {
            let q = clamp(base + vec2<i32>(ox, oy), vec2<i32>(0), gdims - 1);
            let g = textureLoad(gi_tex, q, 0);
            let wb = select(1.0 - f.x, f.x, ox == 1) * select(1.0 - f.y, f.y, oy == 1);
            let w = wb * select(0.0, 1.0, g.w >= 0.0 && abs(g.w - depth) < tol) + 1e-4 * wb;
            sum += g.rgb * w;
            wsum += w;
        }
    }
    return sum / wsum;
}

fn gi_contribution(t: vec2<i32>) -> vec3<f32> {
    let alb = textureLoad(albedo_tex, t, 0);
    if (max(alb.r, max(alb.g, alb.b)) <= 0.0) {
        return vec3<f32>(0.0);
    }
    let depth = textureLoad(gbuf_tex, t, 0).w;
    if (depth < 0.0) {
        return vec3<f32>(0.0);
    }
    return alb.rgb * gi_upsample(t, depth) * (alb.a * blit_u.gi_scale.x);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(ray_tex));
    let t = clamp(vec2<i32>(in.uv * vec2<f32>(dims)), vec2<i32>(0), dims - 1);

    var col: vec3<f32>;
    if (blit_u.checkerboard == 0u) {
        col = textureSample(ray_tex, ray_sampler, in.uv).rgb;
    } else {
        col = checkerboard_resolve(t, dims);
    }

    if (blit_u.gi_enabled != 0u) {
        col = min(col + gi_contribution(t), vec3<f32>(1.0));
    }
    return vec4<f32>(col, 1.0);
}
