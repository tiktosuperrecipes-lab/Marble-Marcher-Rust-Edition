use super::GpuContext;
use super::uniforms::{BlitUniforms, RaymarchUniforms};
use egui::{ClippedPrimitive, TexturesDelta};
use egui_wgpu::{Renderer as EguiRenderer, RendererOptions, ScreenDescriptor};
use wgpu::{
    AddressMode, BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout,
    BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource, BindingType, BlendState,
    Buffer, BufferBindingType, BufferDescriptor, BufferUsages, Color, ColorTargetState,
    ColorWrites, CommandEncoderDescriptor, ComputePassDescriptor, ComputePipeline,
    ComputePipelineDescriptor, Device, Extent3d, FilterMode, FragmentState, LoadOp,
    MipmapFilterMode, MultisampleState, Operations, PipelineCompilationOptions,
    PipelineLayoutDescriptor, PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor,
    ShaderModuleDescriptor, ShaderSource, ShaderStages, StorageTextureAccess, StoreOp, Texture,
    TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
    TextureView, TextureViewDescriptor, TextureViewDimension, VertexState,
};

pub struct RenderPipelineManager {
    coarse_pipeline: ComputePipeline,
    coarse_bgl: BindGroupLayout,
    coarse_bg: BindGroup,

    compute_pipeline: ComputePipeline,
    compute_bgl: BindGroupLayout,
    compute_bg: BindGroup,
    uniform_buf: Buffer,

    blit_pipeline: RenderPipeline,
    blit_bgl: BindGroupLayout,
    blit_bg: BindGroup,
    blit_uniform_buf: Buffer,
    blit_sampler: Sampler,

    _coarse_tex: Texture,
    coarse_view: TextureView,
    _ray_tex: Texture,
    ray_view: TextureView,
    pub render_width: u32,
    pub render_height: u32,
    coarse_width: u32,
    coarse_height: u32,
    last_scale: f32,
    frame_index: u32,
    frames_since_resize: u32,

    pub egui_renderer: EguiRenderer,
}

impl RenderPipelineManager {
    pub fn new(gpu: &GpuContext, render_scale: f32) -> Self {
        let device = &gpu.device;

        let uniform_buf = device.create_buffer(&BufferDescriptor {
            label: Some("Raymarch Uniform Buffer"),
            size: std::mem::size_of::<RaymarchUniforms>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let blit_uniform_buf = device.create_buffer(&BufferDescriptor {
            label: Some("Blit Uniform Buffer"),
            size: std::mem::size_of::<BlitUniforms>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (render_width, render_height) =
            scaled_dims(gpu.size.width, gpu.size.height, render_scale);
        let (coarse_width, coarse_height) = (render_width.div_ceil(4), render_height.div_ceil(4));

        let (coarse_tex, coarse_view) = create_tex(
            device,
            "Coarse Depth",
            coarse_width,
            coarse_height,
            TextureFormat::R32Float,
        );
        let (ray_tex, ray_view) = create_tex(
            device,
            "Raymarch Output",
            render_width,
            render_height,
            TextureFormat::Rgba8Unorm,
        );

        // 1) Pre-pass de profundidade 1/4 res
        let coarse_src = concat!(
            include_str!("../../shaders/fractal_math.wgsl"),
            "\n",
            include_str!("../../shaders/coarse_depth.wgsl")
        );
        let coarse_module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Coarse Depth Shader"),
            source: ShaderSource::Wgsl(coarse_src.into()),
        });
        let coarse_bgl = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Coarse BGL"),
            entries: &[
                bgl_uniform(0, ShaderStages::COMPUTE),
                bgl_storage(1, TextureFormat::R32Float),
            ],
        });
        let coarse_bg = make_coarse_bg(device, &coarse_bgl, &uniform_buf, &coarse_view);
        let coarse_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Coarse Layout"),
            bind_group_layouts: &[Some(&coarse_bgl)],
            immediate_size: 0,
        });
        let coarse_pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("Coarse Pipeline"),
            layout: Some(&coarse_layout),
            module: &coarse_module,
            entry_point: Some("main"),
            compilation_options: PipelineCompilationOptions::default(),
            cache: None,
        });

        // 2) Raymarch principal
        let raymarch_src = concat!(
            include_str!("../../shaders/fractal_math.wgsl"),
            "\n",
            include_str!("../../shaders/raymarch.wgsl")
        );
        let compute_module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Raymarch Compute Shader"),
            source: ShaderSource::Wgsl(raymarch_src.into()),
        });
        let compute_bgl = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Compute BGL"),
            entries: &[
                bgl_uniform(0, ShaderStages::COMPUTE),
                bgl_storage(1, TextureFormat::Rgba8Unorm),
                bgl_texture(2, ShaderStages::COMPUTE, false),
            ],
        });
        let compute_bg = make_compute_bg(device, &compute_bgl, &uniform_buf, &ray_view, &coarse_view);
        let compute_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Compute Layout"),
            bind_group_layouts: &[Some(&compute_bgl)],
            immediate_size: 0,
        });
        let compute_pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("Raymarch Compute Pipeline"),
            layout: Some(&compute_layout),
            module: &compute_module,
            entry_point: Some("main"),
            compilation_options: PipelineCompilationOptions::default(),
            cache: None,
        });

        // 3) Blit / Checkerboard + egui
        let blit_module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Post Blit Shader"),
            source: ShaderSource::Wgsl(include_str!("../../shaders/post_blit.wgsl").into()),
        });
        let blit_sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("Blit Linear Sampler"),
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let blit_bgl = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Blit BGL"),
            entries: &[
                bgl_texture(0, ShaderStages::FRAGMENT, true),
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
                bgl_uniform(2, ShaderStages::FRAGMENT),
            ],
        });
        let blit_bg = make_blit_bg(device, &blit_bgl, &ray_view, &blit_sampler, &blit_uniform_buf);
        let blit_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Blit Layout"),
            bind_group_layouts: &[Some(&blit_bgl)],
            immediate_size: 0,
        });
        let blit_pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Post Blit Pipeline"),
            layout: Some(&blit_layout),
            vertex: VertexState {
                module: &blit_module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: PipelineCompilationOptions::default(),
            },
            fragment: Some(FragmentState {
                module: &blit_module,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format: gpu.format(),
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
        });

        let egui_renderer = EguiRenderer::new(device, gpu.format(), RendererOptions::default());

        Self {
            coarse_pipeline,
            coarse_bgl,
            coarse_bg,
            compute_pipeline,
            compute_bgl,
            compute_bg,
            uniform_buf,
            blit_pipeline,
            blit_bgl,
            blit_bg,
            blit_uniform_buf,
            blit_sampler,
            _coarse_tex: coarse_tex,
            coarse_view,
            _ray_tex: ray_tex,
            ray_view,
            render_width,
            render_height,
            coarse_width,
            coarse_height,
            last_scale: render_scale,
            frame_index: 0,
            frames_since_resize: 0,
            egui_renderer,
        }
    }

    pub fn ensure_render_target(&mut self, gpu: &GpuContext, render_scale: f32) {
        let (w, h) = scaled_dims(gpu.size.width, gpu.size.height, render_scale);
        if w == self.render_width && h == self.render_height && (render_scale - self.last_scale).abs() < 1e-4 {
            return;
        }
        self.render_width = w;
        self.render_height = h;
        self.coarse_width = w.div_ceil(4);
        self.coarse_height = h.div_ceil(4);
        self.last_scale = render_scale;
        self.frames_since_resize = 0;

        let (ctex, cview) = create_tex(&gpu.device, "Coarse Depth", self.coarse_width, self.coarse_height, TextureFormat::R32Float);
        let (rtex, rview) = create_tex(&gpu.device, "Raymarch Output", w, h, TextureFormat::Rgba8Unorm);
        self._coarse_tex = ctex;
        self.coarse_view = cview;
        self._ray_tex = rtex;
        self.ray_view = rview;

        self.coarse_bg = make_coarse_bg(&gpu.device, &self.coarse_bgl, &self.uniform_buf, &self.coarse_view);
        self.compute_bg = make_compute_bg(&gpu.device, &self.compute_bgl, &self.uniform_buf, &self.ray_view, &self.coarse_view);
        self.blit_bg = make_blit_bg(&gpu.device, &self.blit_bgl, &self.ray_view, &self.blit_sampler, &self.blit_uniform_buf);
    }

    pub fn render_frame(
        &mut self,
        gpu: &mut GpuContext,
        uniforms: &RaymarchUniforms,
        textures_delta: &TexturesDelta,
        paint_jobs: &[ClippedPrimitive],
        screen_descriptor: &ScreenDescriptor,
    ) {
        let Some(frame) = gpu.acquire_frame() else { return };
        let frame_view = frame.texture.create_view(&TextureViewDescriptor::default());

        // Nos 2 primeiros frames pós-resize, renderiza cheio para popular o buffer do Xadrez
        let want_checker = uniforms.render_ctrl[0] != 0 && self.frames_since_resize >= 2;
        let parity = self.frame_index & 1;

        let mut u = *uniforms;
        u.render_ctrl = [u32::from(want_checker), parity, self.render_width, self.render_height];
        let blit_u = BlitUniforms {
            checkerboard: u32::from(want_checker),
            frame_parity: parity,
            _pad: [0; 2],
        };

        gpu.queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&u));
        gpu.queue.write_buffer(&self.blit_uniform_buf, 0, bytemuck::bytes_of(&blit_u));

        for (id, deltas) in &textures_delta.set {
            for delta in deltas {
                self.egui_renderer.update_texture(&gpu.device, &gpu.queue, *id, delta);
            }
        }

        let mut encoder = gpu.device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("Main Frame Encoder"),
        });

        {
            let mut cpass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("Coarse Depth Pass"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(&self.coarse_pipeline);
            cpass.set_bind_group(0, &self.coarse_bg, &[]);
            cpass.dispatch_workgroups(self.coarse_width.div_ceil(8), self.coarse_height.div_ceil(8), 1);
        }

        {
            let mut cpass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("Raymarch Compute Pass"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(&self.compute_pipeline);
            cpass.set_bind_group(0, &self.compute_bg, &[]);
            let wg_x = if want_checker {
                self.render_width.div_ceil(2).div_ceil(8)
            } else {
                self.render_width.div_ceil(8)
            };
            cpass.dispatch_workgroups(wg_x, self.render_height.div_ceil(8), 1);
        }

        self.egui_renderer.update_buffers(&gpu.device, &gpu.queue, &mut encoder, paint_jobs, screen_descriptor);

        {
            let rpass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Blit + UI Render Pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &frame_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut rpass = rpass.forget_lifetime();
            rpass.set_pipeline(&self.blit_pipeline);
            rpass.set_bind_group(0, &self.blit_bg, &[]);
            rpass.draw(0..3, 0..1);
            self.egui_renderer.render(&mut rpass, paint_jobs, screen_descriptor);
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

fn scaled_dims(w: u32, h: u32, scale: f32) -> (u32, u32) {
    let s = scale.clamp(0.25, 2.0);
    (
        ((w.max(1) as f32) * s).round().max(64.0) as u32,
        ((h.max(1) as f32) * s).round().max(36.0) as u32,
    )
}

fn bgl_uniform(binding: u32, visibility: ShaderStages) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn bgl_storage(binding: u32, format: TextureFormat) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::COMPUTE,
        ty: BindingType::StorageTexture {
            access: StorageTextureAccess::WriteOnly,
            format,
            view_dimension: TextureViewDimension::D2,
        },
        count: None,
    }
}

fn bgl_texture(binding: u32, visibility: ShaderStages, filterable: bool) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility,
        ty: BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn create_tex(device: &Device, label: &str, width: u32, height: u32, format: TextureFormat) -> (Texture, TextureView) {
    let tex = device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = tex.create_view(&TextureViewDescriptor::default());
    (tex, view)
}

fn make_coarse_bg(device: &Device, layout: &BindGroupLayout, buf: &Buffer, view: &TextureView) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("Coarse BG"),
        layout,
        entries: &[
            BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            BindGroupEntry { binding: 1, resource: BindingResource::TextureView(view) },
        ],
    })
}

fn make_compute_bg(device: &Device, layout: &BindGroupLayout, buf: &Buffer, out_view: &TextureView, coarse_view: &TextureView) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("Compute BG"),
        layout,
        entries: &[
            BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            BindGroupEntry { binding: 1, resource: BindingResource::TextureView(out_view) },
            BindGroupEntry { binding: 2, resource: BindingResource::TextureView(coarse_view) },
        ],
    })
}

fn make_blit_bg(device: &Device, layout: &BindGroupLayout, view: &TextureView, sampler: &Sampler, buf: &Buffer) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("Blit BG"),
        layout,
        entries: &[
            BindGroupEntry { binding: 0, resource: BindingResource::TextureView(view) },
            BindGroupEntry { binding: 1, resource: BindingResource::Sampler(sampler) },
            BindGroupEntry { binding: 2, resource: buf.as_entire_binding() },
        ],
    })
}