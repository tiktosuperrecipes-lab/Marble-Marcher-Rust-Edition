//! RTGI: iluminação global por raios traçados no SDF do fractal.
//! Passes (meia resolução): trace (1 raio/texel) -> acúmulo temporal -> filtro à-trous.
use super::util::{
    Tex, bgl_storage, bgl_texture, bgl_uniform, bind_group, compute_pipeline, create_tex, layout,
};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, Buffer, BufferUsages, CommandEncoder,
    ComputePassDescriptor, ComputePipeline, Device, ShaderStages, TextureFormat, TextureView,
};

const GI_FORMAT: TextureFormat = TextureFormat::Rgba16Float;
const ALBEDO_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: TextureFormat = TextureFormat::R32Float;
const WG: u32 = 8;

/// Texturas e bind groups que dependem da resolução (recriados no resize)
struct GiTargets {
    gbuf: Tex,
    albedo: Tex,
    _raw: Tex,
    _hist: [Tex; 2],
    _hist_depth: [Tex; 2],
    _tmp_a: Tex,
    _tmp_b: Tex,
    out: Tex,
    trace_bg: BindGroup,
    temporal_bg: [BindGroup; 2],
    hist_to_a: [BindGroup; 2],
    hist_to_out: [BindGroup; 2],
    a_to_b: BindGroup,
    a_to_out: BindGroup,
    b_to_out: BindGroup,
    half_w: u32,
    half_h: u32,
}

/// Layouts e buffers fixos usados para (re)criar os bind groups
struct GiLayouts {
    trace: BindGroupLayout,
    temporal: BindGroupLayout,
    atrous: BindGroupLayout,
    /// Distância entre amostras do à-trous em cada iteração: 1, 2 e 4
    step_bufs: [Buffer; 3],
}

pub struct GiPass {
    trace: ComputePipeline,
    temporal: ComputePipeline,
    atrous: ComputePipeline,
    layouts: GiLayouts,
    targets: GiTargets,
}

impl GiPass {
    pub fn new(device: &Device, uniform_buf: &Buffer, render_w: u32, render_h: u32) -> Self {
        let c = ShaderStages::COMPUTE;
        let trace_bgl = layout(
            device,
            "GI Trace BGL",
            &[
                bgl_uniform(0, c),
                bgl_texture(1, c, false),
                bgl_storage(2, GI_FORMAT),
            ],
        );
        let temporal_bgl = layout(
            device,
            "GI Temporal BGL",
            &[
                bgl_uniform(0, c),
                bgl_texture(1, c, false),
                bgl_texture(2, c, false),
                bgl_texture(3, c, false),
                bgl_texture(4, c, false),
                bgl_storage(5, GI_FORMAT),
                bgl_storage(6, DEPTH_FORMAT),
            ],
        );
        let atrous_bgl = layout(
            device,
            "GI Atrous BGL",
            &[
                bgl_uniform(0, c),
                bgl_uniform(1, c),
                bgl_texture(2, c, false),
                bgl_texture(3, c, false),
                bgl_storage(4, GI_FORMAT),
            ],
        );

        let math = include_str!("../../shaders/fractal_math.wgsl");
        let common = include_str!("../../shaders/gi_common.wgsl");
        let src = |body: &str| format!("{math}\n{common}\n{body}");
        let trace = compute_pipeline(
            device,
            "GI Trace",
            &src(include_str!("../../shaders/gi_trace.wgsl")),
            &trace_bgl,
        );
        let temporal = compute_pipeline(
            device,
            "GI Temporal",
            &src(include_str!("../../shaders/gi_temporal.wgsl")),
            &temporal_bgl,
        );
        let atrous = compute_pipeline(
            device,
            "GI Atrous",
            &src(include_str!("../../shaders/gi_atrous.wgsl")),
            &atrous_bgl,
        );

        let step_bufs = [1i32, 2, 4].map(|step| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some("GI Atrous Step"),
                contents: bytemuck::cast_slice(&[step, 0, 0, 0]),
                usage: BufferUsages::UNIFORM,
            })
        });

        let layouts = GiLayouts {
            trace: trace_bgl,
            temporal: temporal_bgl,
            atrous: atrous_bgl,
            step_bufs,
        };
        let targets = layouts.build_targets(device, uniform_buf, render_w, render_h);
        Self {
            trace,
            temporal,
            atrous,
            layouts,
            targets,
        }
    }

    pub fn resize(&mut self, device: &Device, uniform_buf: &Buffer, render_w: u32, render_h: u32) {
        self.targets = self
            .layouts
            .build_targets(device, uniform_buf, render_w, render_h);
    }

    pub fn gbuf_view(&self) -> &TextureView {
        &self.targets.gbuf.view
    }

    pub fn albedo_view(&self) -> &TextureView {
        &self.targets.albedo.view
    }

    pub fn out_view(&self) -> &TextureView {
        &self.targets.out.view
    }

    /// Grava trace + temporal + `iterations` (1..=3) passes de à-trous. `parity` alterna o histórico.
    pub fn encode(&self, encoder: &mut CommandEncoder, parity: usize, iterations: u32) {
        let t = &self.targets;
        let (wx, wy) = (t.half_w.div_ceil(WG), t.half_h.div_ceil(WG));
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("RTGI Pass"),
            timestamp_writes: None,
        });

        pass.set_pipeline(&self.trace);
        pass.set_bind_group(0, &t.trace_bg, &[]);
        pass.dispatch_workgroups(wx, wy, 1);

        pass.set_pipeline(&self.temporal);
        pass.set_bind_group(0, &t.temporal_bg[parity], &[]);
        pass.dispatch_workgroups(wx, wy, 1);

        let chain: &[&BindGroup] = match iterations {
            0 | 1 => &[&t.hist_to_out[parity]],
            2 => &[&t.hist_to_a[parity], &t.a_to_out],
            _ => &[&t.hist_to_a[parity], &t.a_to_b, &t.b_to_out],
        };
        pass.set_pipeline(&self.atrous);
        for bg in chain {
            pass.set_bind_group(0, *bg, &[]);
            pass.dispatch_workgroups(wx, wy, 1);
        }
    }
}

impl GiLayouts {
    fn build_targets(&self, device: &Device, ubuf: &Buffer, w: u32, h: u32) -> GiTargets {
        let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
        let gbuf = create_tex(device, "GI GBuffer", w, h, GI_FORMAT);
        let albedo = create_tex(device, "GI Albedo", w, h, ALBEDO_FORMAT);
        let raw = create_tex(device, "GI Raw", hw, hh, GI_FORMAT);
        let hist = [0, 1].map(|_| create_tex(device, "GI History", hw, hh, GI_FORMAT));
        let hist_depth =
            [0, 1].map(|_| create_tex(device, "GI History Depth", hw, hh, DEPTH_FORMAT));
        let tmp_a = create_tex(device, "GI Atrous A", hw, hh, GI_FORMAT);
        let tmp_b = create_tex(device, "GI Atrous B", hw, hh, GI_FORMAT);
        let out = create_tex(device, "GI Out", hw, hh, GI_FORMAT);

        let u = || ubuf.as_entire_binding();
        fn tv(t: &Tex) -> BindingResource<'_> {
            BindingResource::TextureView(&t.view)
        }
        let trace_bg = bind_group(
            device,
            "GI Trace BG",
            &self.trace,
            &[u(), tv(&gbuf), tv(&raw)],
        );
        // Paridade p: lê o histórico de 1-p e grava em p
        let temporal_bg = [0, 1].map(|p| {
            bind_group(
                device,
                "GI Temporal BG",
                &self.temporal,
                &[
                    u(),
                    tv(&gbuf),
                    tv(&raw),
                    tv(&hist[1 - p]),
                    tv(&hist_depth[1 - p]),
                    tv(&hist[p]),
                    tv(&hist_depth[p]),
                ],
            )
        });
        let atrous = |step: usize, src: &Tex, dst: &Tex| {
            bind_group(
                device,
                "GI Atrous BG",
                &self.atrous,
                &[
                    u(),
                    self.step_bufs[step].as_entire_binding(),
                    tv(&gbuf),
                    tv(src),
                    tv(dst),
                ],
            )
        };
        let hist_to_a = [0, 1].map(|p| atrous(0, &hist[p], &tmp_a));
        let hist_to_out = [0, 1].map(|p| atrous(0, &hist[p], &out));
        let a_to_b = atrous(1, &tmp_a, &tmp_b);
        let a_to_out = atrous(1, &tmp_a, &out);
        let b_to_out = atrous(2, &tmp_b, &out);

        GiTargets {
            gbuf,
            albedo,
            _raw: raw,
            _hist: hist,
            _hist_depth: hist_depth,
            _tmp_a: tmp_a,
            _tmp_b: tmp_b,
            out,
            trace_bg,
            temporal_bg,
            hist_to_a,
            hist_to_out,
            a_to_b,
            a_to_out,
            b_to_out,
            half_w: hw,
            half_h: hh,
        }
    }
}
