mod gi;
pub mod pipeline;
pub mod uniforms;
mod util;

use crate::config::settings::GraphicsApi;
use std::sync::Arc;
use wgpu::{
    Adapter, Backend, Backends, CurrentSurfaceTexture, Device, DeviceDescriptor, DeviceType,
    Features, Instance, InstanceDescriptor, Limits, MemoryHints, PollType, PowerPreference,
    PresentMode, Queue, RequestAdapterOptions, Surface, SurfaceColorSpace, SurfaceConfiguration,
    SurfaceTexture, TextureFormat, TextureUsages,
};
use winit::dpi::PhysicalSize;
use winit::window::Window;

pub struct GpuContext {
    pub surface: Surface<'static>,
    pub device: Device,
    pub queue: Queue,
    pub config: SurfaceConfiguration,
    pub size: PhysicalSize<u32>,
    pub gpu_name: String,
    pub backend_name: String,
    pub active_api: GraphicsApi,
}

impl GpuContext {
    pub fn new(
        window: Arc<Window>,
        vsync: bool,
        preferred_api: GraphicsApi,
    ) -> Result<Self, String> {
        let size = window.inner_size();
        let (surface, adapter) =
            pick_surface_and_adapter(window, preferred_api).ok_or_else(|| {
                "Nenhuma GPU compatível encontrada (Vulkan, DX12 ou OpenGL).".to_string()
            })?;

        let info = adapter.get_info();
        let active_api = match info.backend {
            Backend::Vulkan => GraphicsApi::Vulkan,
            Backend::Dx12 => GraphicsApi::Dx12,
            Backend::Gl => GraphicsApi::OpenGl,
            _ => GraphicsApi::Auto,
        };
        let backend_name = active_api.label().to_string();
        let gpu_name = info.name.clone();
        log::info!(
            "GPU selecionada: {} ({:?}, {})",
            gpu_name,
            info.device_type,
            backend_name
        );

        let mut limits = Limits::downlevel_defaults();
        limits.max_texture_dimension_2d = adapter.limits().max_texture_dimension_2d;

        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            label: Some("MarbleMarcher Device"),
            required_features: Features::empty(),
            required_limits: limits,
            memory_hints: MemoryHints::Performance,
            ..Default::default()
        }))
        .map_err(|e| format!("Falha ao abrir o dispositivo da GPU: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let present_mode = pick_present_mode(&caps.present_modes, vsync);
        let config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        Ok(Self {
            surface,
            device,
            queue,
            config,
            size,
            gpu_name,
            backend_name,
            active_api,
        })
    }

    pub fn format(&self) -> TextureFormat {
        self.config.format
    }

    pub fn gpu_label(&self) -> String {
        format!("{} - {}", self.backend_name, self.gpu_name)
    }

    pub fn wait_idle(&self) {
        let _ = self.device.poll(PollType::wait_indefinitely());
    }

    pub fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width == 0 || new_size.height == 0 {
            return;
        }
        self.wait_idle();
        self.size = new_size;
        self.config.width = new_size.width;
        self.config.height = new_size.height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn set_vsync(&mut self, vsync: bool) {
        self.wait_idle();
        self.config.present_mode = if vsync {
            PresentMode::Fifo
        } else {
            PresentMode::Immediate
        };
        self.surface.configure(&self.device, &self.config);
    }

    pub fn acquire_frame(&mut self) -> Option<SurfaceTexture> {
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) => Some(frame),
            CurrentSurfaceTexture::Suboptimal(frame) => {
                self.surface.configure(&self.device, &self.config);
                Some(frame)
            }
            CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                None
            }
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => None,
            CurrentSurfaceTexture::Lost | CurrentSurfaceTexture::Validation => {
                self.surface.configure(&self.device, &self.config);
                None
            }
        }
    }
}

fn create_surface_and_adapter(
    window: Arc<Window>,
    backends: Backends,
) -> Option<(Surface<'static>, Adapter)> {
    let desc = InstanceDescriptor {
        backends,
        ..InstanceDescriptor::new_with_display_handle(Box::new(window.clone()))
    };
    let instance = Instance::new(desc);
    let surface = instance.create_surface(window).ok()?;
    let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
        power_preference: PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
        apply_limit_buckets: true,
    }))
    .ok()?;
    Some((surface, adapter))
}

fn pick_surface_and_adapter(
    window: Arc<Window>,
    preferred: GraphicsApi,
) -> Option<(Surface<'static>, Adapter)> {
    let specific = match preferred {
        GraphicsApi::Vulkan => Some(Backends::VULKAN),
        GraphicsApi::OpenGl => Some(Backends::GL),
        #[cfg(target_os = "windows")]
        GraphicsApi::Dx12 => Some(Backends::DX12),
        _ => None,
    };

    if let Some(backends) = specific {
        if let Some(res) = create_surface_and_adapter(window.clone(), backends) {
            return Some(res);
        }
        log::warn!(
            "API {} indisponível nesta máquina, voltando para Auto.",
            preferred.label()
        );
    }

    #[cfg(target_os = "windows")]
    let auto_backends = Backends::VULKAN | Backends::DX12 | Backends::GL;
    #[cfg(not(target_os = "windows"))]
    let auto_backends = Backends::VULKAN | Backends::GL;

    if let Some((surface, adapter)) = create_surface_and_adapter(window.clone(), auto_backends) {
        if adapter.get_info().device_type != DeviceType::Cpu {
            return Some((surface, adapter));
        }
        drop(surface);
        if let Some(gl) = create_surface_and_adapter(window.clone(), Backends::GL) {
            return Some(gl);
        }
        return create_surface_and_adapter(window, auto_backends);
    }

    None
}

fn pick_present_mode(modes: &[PresentMode], vsync: bool) -> PresentMode {
    if vsync {
        PresentMode::Fifo
    } else if modes.contains(&PresentMode::Immediate) {
        PresentMode::Immediate
    } else if modes.contains(&PresentMode::Mailbox) {
        PresentMode::Mailbox
    } else {
        PresentMode::Fifo
    }
}
