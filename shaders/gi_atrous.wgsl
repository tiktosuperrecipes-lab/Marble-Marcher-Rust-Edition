// RTGI passo 3: filtro à-trous 5x5 (spline B3) com parada de borda por profundidade e normal
struct AtrousStep {
    step: vec4<i32>, // x = distância entre amostras (1, 2, 4)
};

@group(0) @binding(1) var<uniform> atrous: AtrousStep;
@group(0) @binding(2) var gbuf_tex: texture_2d<f32>;
@group(0) @binding(3) var src_tex: texture_2d<f32>;
@group(0) @binding(4) var dst_tex: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dims = vec2<i32>(textureDimensions(dst_tex));
    let c = vec2<i32>(gid.xy);
    if (c.x >= dims.x || c.y >= dims.y) {
        return;
    }

    let gc = textureLoad(gbuf_tex, full_pixel(c), 0);
    if (gc.w < 0.0) {
        textureStore(dst_tex, c, vec4<f32>(0.0, 0.0, 0.0, -1.0));
        return;
    }

    var kernel = array<f32, 3>(0.375, 0.25, 0.0625);
    let step = atrous.step.x;
    let depth_tol = gc.w * 0.02 * f32(step) + 1e-5;

    var sum = vec3<f32>(0.0);
    var wsum = 0.0;
    for (var dy = -2; dy <= 2; dy++) {
        for (var dx = -2; dx <= 2; dx++) {
            let q = c + vec2<i32>(dx, dy) * step;
            if (q.x < 0 || q.y < 0 || q.x >= dims.x || q.y >= dims.y) {
                continue;
            }
            let gq = textureLoad(gbuf_tex, full_pixel(q), 0);
            if (gq.w < 0.0) {
                continue;
            }
            let wd = exp(-abs(gq.w - gc.w) / depth_tol);
            let wn = pow(max(dot(gq.xyz, gc.xyz), 0.0), 32.0);
            let w = kernel[abs(dx)] * kernel[abs(dy)] * wd * wn;
            sum += textureLoad(src_tex, q, 0).rgb * w;
            wsum += w;
        }
    }
    // Alpha leva a profundidade para o upsampling bilateral no blit
    textureStore(dst_tex, c, vec4<f32>(sum / max(wsum, 1e-5), gc.w));
}
