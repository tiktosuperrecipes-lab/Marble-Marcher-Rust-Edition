use super::GpuContext;
use super::gi::GiPass;
use super::uniforms::{BlitUniforms, RaymarchUniforms};
use super::util::{
    Tex, bgl_storage, bgl_texture, bgl_uniform, bind_group, compute_pipeline, create_tex, layout,
    scaled_dims, uniform_buffer,
};
use egui::{ClippedPrimitive, TexturesDelta};
use egui_wgpu::{Renderer as EguiRenderer, RendererOptions, ScreenDescriptor};
use wgpu::{
    AddressMode, BindGroup, BindGroupLayout, BindGroupLayoutEntry, BindingResource, BindingType,
    BlendState, Buffer, Color, ColorTargetState, ColorWrites, CommandEncoderDescriptor,
    ComputePassDescriptor, ComputePipeline, Device, FilterMode, FragmentState, LoadOp,
    MipmapFilterMode, MultisampleState, Operations, PipelineCompilationOptions,
    PipelineLayoutDescriptor, PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor,
    ShaderModuleDescriptor, ShaderSource, ShaderStages, StoreOp, TextureFormat,
    TextureViewDescriptor, VertexState,
};

/// Layouts, buffers e sampler que não mudam com a resolução
struct FixedResources {
    coarse_bgl: BindGroupLayout,
    compute_bgl: BindGroupLayout,
    blit_bgl: BindGroupLayout,
    uniform_buf: Buffer,
    blit_uniform_buf: Buffer,
    blit_sampler: Sampler,
}

/// Texturas e bind groups que dependem da resolução de render
struct SizedTargets {
    _coarse: Tex,
    _ray: Tex,
    coarse_bg: BindGroup,
    compute_bg: BindGroup,
    blit_bg: BindGroup,
    coarse_w: u32,
    coarse_h: u32,
}

pub struct RenderPipelineManager {
    coarse_pipeline: ComputePipeline,
    compute_pipeline: ComputePipeline,
    blit_pipeline: RenderPipeline,
    res: FixedResources,
    gi: GiPass,
    targets: SizedTargets,

    pub render_width: u32,
    pub render_height: u32,
    last_scale: f32,
    frame_index: u32,
    frames_since_resize: u32,
    prev_cam_mat: Option<[[f32; 4]; 4]>,
    gi_was_on: bool,

    pub egui_renderer: EguiRenderer,
}

impl RenderPipelineManager {
    pub fn new(gpu: &GpuContext, render_scale: f32) -> Self {
        let device = &gpu.device;
        let (render_width, render_height) =
            scaled_dims(gpu.size.width, gpu.size.height, render_scale);
        let math = include_str!("../../shaders/fractal_math.wgsl");
        let c = ShaderStages::COMPUTE;
        let f = ShaderStages::FRAGMENT;

        let res = FixedResources {
            // 1) Pre-pass de profundidade 1/4 res
            coarse_bgl: layout(
                device,
                "Coarse BGL",
                &[bgl_uniform(0, c), bgl_storage(1, TextureFormat::R32Float)],
            ),
            // 2) Raymarch principal (+ G-buffer do RTGI)
            compute_bgl: layout(
                device,
                "Compute BGL",
                &[
                    bgl_uniform(0, c),
                    bgl_storage(1, TextureFormat::Rgba8Unorm),
                    bgl_texture(2, c, false),
                    bgl_storage(3, TextureFormat::Rgba16Float),
                    bgl_storage(4, TextureFormat::Rgba8Unorm),
                ],
            ),
            // 3) Blit / Xadrez / composição do RTGI + egui
            blit_bgl: layout(
                device,
                "Blit BGL",
                &[
                    bgl_texture(0, f, true),
                    BindGroupLayoutEntry {
                        binding: 1,
                        visibility: f,
                        ty: BindingType::Sampler(SamplerBindingType::Filtering),
                        count: None,
                    },
                    bgl_uniform(2, f),
                    bgl_texture(3, f, false),
                    bgl_texture(4, f, false),
                    bgl_texture(5, f, false),
                ],
            ),
            uniform_buf: uniform_buffer(
                device,
                "Raymarch Uniform Buffer",
                size_of::<RaymarchUniforms>(),
            ),
            blit_uniform_buf: uniform_buffer(
                device,
                "Blit Uniform Buffer",
                size_of::<BlitUniforms>(),
            ),
            blit_sampler: device.create_sampler(&SamplerDescriptor {
                label: Some("Blit Linear Sampler"),
                address_mode_u: AddressMode::ClampToEdge,
                address_mode_v: AddressMode::ClampToEdge,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Nearest,
                ..Default::default()
            }),
        };

        let coarse_pipeline = compute_pipeline(
            device,
            "Coarse Depth",
            &format!(
                "{math}\n{}",
                include_str!("../../shaders/coarse_depth.wgsl")
            ),
            &res.coarse_bgl,
        );
        let compute_pipeline = compute_pipeline(
            device,
            "Raymarch Compute",
            &format!("{math}\n{}", include_str!("../../shaders/raymarch.wgsl")),
            &res.compute_bgl,
        );
        let blit_pipeline = create_blit_pipeline(device, &res.blit_bgl, gpu.format());

        let gi = GiPass::new(device, &res.uniform_buf, render_width, render_height);
        let targets = res.build_targets(device, &gi, render_width, render_height);
        let egui_renderer = EguiRenderer::new(device, gpu.format(), RendererOptions::default());

        Self {
            coarse_pipeline,
            compute_pipeline,
            blit_pipeline,
            res,
            gi,
            targets,
            render_width,
            render_height,
            last_scale: render_scale,
            frame_index: 0,
            frames_since_resize: 0,
            prev_cam_mat: None,
            gi_was_on: false,
            egui_renderer,
        }
    }

    pub fn ensure_render_target(&mut self, gpu: &GpuContext, render_scale: f32) {
        let (w, h) = scaled_dims(gpu.size.width, gpu.size.height, render_scale);
        if w == self.render_width
            && h == self.render_height
            && (render_scale - self.last_scale).abs() < 1e-4
        {
            return;
        }
        self.render_width = w;
        self.render_height = h;
        self.last_scale = render_scale;
        self.frames_since_resize = 0;

        self.gi.resize(&gpu.device, &self.res.uniform_buf, w, h);
        self.targets = self.res.build_targets(&gpu.device, &self.gi, w, h);
    }

    pub fn render_frame(
        &mut self,
        gpu: &mut GpuContext,
        uniforms: &RaymarchUniforms,
        textures_delta: &TexturesDelta,
        paint_jobs: &[ClippedPrimitive],
        screen_descriptor: &ScreenDescriptor,
    ) {
        let Some(frame) = gpu.acquire_frame() else {
            return;
        };
        let frame_view = frame.texture.create_view(&TextureViewDescriptor::default());

        // Nos 2 primeiros frames pós-resize, renderiza cheio para popular o buffer do Xadrez
        let want_checker = uniforms.render_ctrl[0] != 0 && self.frames_since_resize >= 2;
        let parity = self.frame_index & 1;
        let gi_level = uniforms.gi_ctrl[0];
        let gi_on = gi_level > 0;

        let mut u = *uniforms;
        u.render_ctrl = [
            u32::from(want_checker),
            parity,
            self.render_width,
            self.render_height,
        ];
        // Histórico do RTGI é descartado ao ligar o GI ou após resize
        let reset = !self.gi_was_on || self.frames_since_resize == 0 || self.prev_cam_mat.is_none();
        u.prev_cam_mat = self.prev_cam_mat.unwrap_or(u.cam_mat);
        u.gi_ctrl[1] = self.frame_index;
        u.gi_params[1] = if reset { 1.0 } else { 0.0 };
        self.prev_cam_mat = Some(u.cam_mat);
        self.gi_was_on = gi_on;

        let blit_u = BlitUniforms {
            checkerboard: u32::from(want_checker),
            frame_parity: parity,
            gi_enabled: u32::from(gi_on),
            _pad: 0,
            gi_scale: [u.gi_params[3] * u.frac_col_exp[3], 0.0, 0.0, 0.0],
        };

        gpu.queue
            .write_buffer(&self.res.uniform_buf, 0, bytemuck::bytes_of(&u));
        gpu.queue
            .write_buffer(&self.res.blit_uniform_buf, 0, bytemuck::bytes_of(&blit_u));

        for (id, deltas) in &textures_delta.set {
            for delta in deltas {
                self.egui_renderer
                    .update_texture(&gpu.device, &gpu.queue, *id, delta);
            }
        }

        let mut encoder = gpu
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("Main Frame Encoder"),
            });

        {
            let t = &self.targets;
            let mut cpass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("Coarse + Raymarch Pass"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(&self.coarse_pipeline);
            cpass.set_bind_group(0, &t.coarse_bg, &[]);
            cpass.dispatch_workgroups(t.coarse_w.div_ceil(8), t.coarse_h.div_ceil(8), 1);

            cpass.set_pipeline(&self.compute_pipeline);
            cpass.set_bind_group(0, &t.compute_bg, &[]);
            let wg_x = if want_checker {
                self.render_width.div_ceil(2).div_ceil(8)
            } else {
                self.render_width.div_ceil(8)
            };
            cpass.dispatch_workgroups(wg_x, self.render_height.div_ceil(8), 1);
        }

        if gi_on {
            self.gi.encode(&mut encoder, parity as usize, gi_level);
        }

        self.egui_renderer.update_buffers(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            paint_jobs,
            screen_descriptor,
        );

        {
            let rpass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Blit + UI Render Pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &frame_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut rpass = rpass.forget_lifetime();
            rpass.set_pipeline(&self.blit_pipeline);
            rpass.set_bind_group(0, &self.targets.blit_bg, &[]);
            rpass.draw(0..3, 0..1);
            self.egui_renderer
                .render(&mut rpass, paint_jobs, screen_descriptor);
        }

        gpu.queue.submit(std::iter::once(encoder.finish()));
        gpu.queue.present(frame);

        self.frame_index = self.frame_index.wrapping_add(1);
        self.frames_since_resize = self.frames_since_resize.saturating_add(1);

        for id in &textures_delta.free {
            self.egui_renderer.free_texture(id);
        }
    }
}

impl FixedResources {
    fn build_targets(&self, device: &Device, gi: &GiPass, w: u32, h: u32) -> SizedTargets {
        let (coarse_w, coarse_h) = (w.div_ceil(4), h.div_ceil(4));
        let coarse = create_tex(
            device,
            "Coarse Depth",
            coarse_w,
            coarse_h,
            TextureFormat::R32Float,
        );
        let ray = create_tex(device, "Raymarch Output", w, h, TextureFormat::Rgba8Unorm);
        let ubuf = || self.uniform_buf.as_entire_binding();
        let tv = BindingResource::TextureView;

        let coarse_bg = bind_group(
            device,
            "Coarse BG",
            &self.coarse_bgl,
            &[ubuf(), tv(&coarse.view)],
        );
        let compute_bg = bind_group(
            device,
            "Compute BG",
            &self.compute_bgl,
            &[
                ubuf(),
                tv(&ray.view),
                tv(&coarse.view),
                tv(gi.gbuf_view()),
                tv(gi.albedo_view()),
            ],
        );
        let blit_bg = bind_group(
            device,
            "Blit BG",
            &self.blit_bgl,
            &[
                tv(&ray.view),
                BindingResource::Sampler(&self.blit_sampler),
                self.blit_uniform_buf.as_entire_binding(),
                tv(gi.out_view()),
                tv(gi.albedo_view()),
                tv(gi.gbuf_view()),
            ],
        );

        SizedTargets {
            _coarse: coarse,
            _ray: ray,
            coarse_bg,
            compute_bg,
            blit_bg,
            coarse_w,
            coarse_h,
        }
    }
}

fn create_blit_pipeline(
    device: &Device,
    bgl: &BindGroupLayout,
    format: TextureFormat,
) -> RenderPipeline {
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("Post Blit Shader"),
        source: ShaderSource::Wgsl(include_str!("../../shaders/post_blit.wgsl").into()),
    });
    let pl = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("Blit Layout"),
        bind_group_layouts: &[Some(bgl)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("Post Blit Pipeline"),
        layout: Some(&pl),
        vertex: VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: PipelineCompilationOptions::default(),
        },
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[Some(ColorTargetState {
                format,
                blend: Some(BlendState::REPLACE),
                write_mask: ColorWrites::ALL,
            })],
            compilation_options: PipelineCompilationOptions::default(),
        }),
        primitive: PrimitiveState::default(),
        depth_stencil: None,
        multisample: MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
