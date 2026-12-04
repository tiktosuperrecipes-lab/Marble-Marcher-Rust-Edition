struct BlitUniforms {
    checkerboard: u32,
    frame_parity: u32,
    _pad0: u32,
    _pad1: u32,
};

@group(0) @binding(0) var ray_tex: texture_2d<f32>;
@group(0) @binding(1) var ray_sampler: sampler;
@group(0) @binding(2) var<uniform> blit_u: BlitUniforms;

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

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let sampled = textureSample(ray_tex, ray_sampler, in.uv).rgb;
    if (blit_u.checkerboard == 0u) {
        return vec4<f32>(sampled, 1.0);
    }

    let dims = vec2<i32>(textureDimensions(ray_tex));
    let tx = clamp(i32(in.uv.x * f32(dims.x)), 0, dims.x - 1);
    let ty = clamp(i32(in.uv.y * f32(dims.y)), 0, dims.y - 1);

    let is_fresh = ((u32(tx) ^ u32(ty) ^ blit_u.frame_parity) & 1u) == 0u;
    let center = textureLoad(ray_tex, vec2<i32>(tx, ty), 0).rgb;
    if (is_fresh) {
        return vec4<f32>(center, 1.0);
    }

    let n_l = textureLoad(ray_tex, vec2<i32>(max(tx - 1, 0), ty), 0).rgb;
    let n_r = textureLoad(ray_tex, vec2<i32>(min(tx + 1, dims.x - 1), ty), 0).rgb;
    let n_u = textureLoad(ray_tex, vec2<i32>(tx, max(ty - 1, 0)), 0).rgb;
    let n_d = textureLoad(ray_tex, vec2<i32>(tx, min(ty + 1, dims.y - 1)), 0).rgb;
    let avg = (n_l + n_r + n_u + n_d) * 0.25;

    // Filtro adaptativo: se a câmera girou rápido e o pixel antigo diverge muito, usa os vizinhos novos
    let diff = abs(dot(center - avg, vec3<f32>(0.299, 0.587, 0.114)));
    let blend_w = select(0.35, 1.0, diff > 0.12);
    return vec4<f32>(mix(center, avg, blend_w), 1.0);
}