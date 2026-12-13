mod actions;
mod frame;
mod hotkeys;

use crate::audio::{AudioEngine, MusicId};
use crate::config::{Scores, Settings, asset_path};
use crate::fatal::show_fatal_error;
use crate::game::{CamMode, Scene, SceneEvents};
use crate::input::InputState;
use crate::math::LevelSet;
use crate::render::GpuContext;
use crate::render::pipeline::RenderPipelineManager;
use crate::ui::{AppScreen, UiManager};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorGrabMode, Fullscreen, Icon, Window, WindowId};

const FIXED_DT: f64 = 1.0 / 60.0;
/// Espera após a última mudança nas configurações antes de gravar em disco
const SETTINGS_SAVE_DELAY: Duration = Duration::from_millis(500);

pub struct App {
    pipeline: Option<RenderPipelineManager>,
    gpu: Option<GpuContext>,
    ui_mgr: Option<UiManager>,
    window: Option<Arc<Window>>,

    settings: Settings,
    scores: Scores,
    scene: Scene,
    audio: AudioEngine,
    input: InputState,
    screen: AppScreen,

    start_time: Instant,
    last_frame: Instant,
    accumulator: f64,
    smooth_fps: f32,
    rng_seed: u32,
    skip_render_frames: u8,
    settings_dirty_at: Option<Instant>,
}

impl Drop for App {
    fn drop(&mut self) {
        self.pipeline.take();
        self.gpu.take();
        self.ui_mgr.take();
        self.window.take();
    }
}

impl App {
    pub fn new() -> Self {
        let settings = Settings::load();
        let scores = Scores::load();
        let levels = LevelSet::load();
        let scene = Scene::new(levels);
        let mut audio = AudioEngine::new();
        audio.set_volumes(
            settings.effective_music_volume(false),
            settings.effective_sfx_volume(),
        );
        audio.play_music(MusicId::Menu);

        let now = Instant::now();
        Self {
            pipeline: None,
            gpu: None,
            ui_mgr: None,
            window: None,
            settings,
            scores,
            scene,
            audio,
            input: InputState::new(),
            screen: AppScreen::MainMenu,
            start_time: now,
            last_frame: now,
            accumulator: 0.0,
            smooth_fps: 60.0,
            rng_seed: 0x1234_5678,
            skip_render_frames: 0,
            settings_dirty_at: None,
        }
    }

    fn set_cursor_locked(&self, locked: bool) {
        let Some(window) = &self.window else { return };
        if locked {
            let _ = window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
            window.set_cursor_visible(false);
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            window.set_cursor_visible(true);
        }
    }

    fn editor_open(&self) -> bool {
        self.ui_mgr.as_ref().is_some_and(|u| u.editor_open)
    }

    /// Aplica os volumes das configurações (música mais baixa quando pausado)
    fn apply_volumes(&mut self) {
        let paused = self.screen == AppScreen::Paused;
        self.audio.set_volumes(
            self.settings.effective_music_volume(paused),
            self.settings.effective_sfx_volume(),
        );
    }

    fn pause_game(&mut self) {
        self.screen = AppScreen::Paused;
        self.scene.exposure = 0.5;
        self.apply_volumes();
        self.set_cursor_locked(false);
    }

    fn resume_game(&mut self) {
        self.screen = AppScreen::Playing;
        self.scene.exposure = 1.0;
        self.apply_volumes();
        let lock = !self.editor_open();
        self.set_cursor_locked(lock);
    }

    fn exit_screensaver(&mut self) {
        self.screen = AppScreen::MainMenu;
        self.scene.set_mode(CamMode::Intro);
    }

    /// Sai da tela de créditos (volta ao menu) ou do midpoint (segue para a próxima fase)
    fn leave_end_screen(&mut self) {
        self.scene.exposure = 1.0;
        if self.screen == AppScreen::Credits {
            self.screen = AppScreen::MainMenu;
            self.scene.set_mode(CamMode::Intro);
            self.audio.play_music(MusicId::Menu);
            self.set_cursor_locked(false);
        } else {
            self.screen = AppScreen::Playing;
            let mut ev = SceneEvents::default();
            self.scene.start_next_level(&mut ev);
            self.audio
                .play_music(MusicId::Level(self.scene.current_music_index()));
            self.set_cursor_locked(true);
        }
    }

    fn next_rand_color(&mut self) -> f32 {
        self.rng_seed ^= self.rng_seed << 13;
        self.rng_seed ^= self.rng_seed >> 17;
        self.rng_seed ^= self.rng_seed << 5;
        ((self.rng_seed % 201) as f32 - 100.0) * 0.01
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let icon = load_window_icon();
        let mut attrs = Window::default_attributes()
            .with_title("Marble Marcher - Vulkan Edition")
            .with_inner_size(LogicalSize::new(1280.0, 720.0))
            .with_window_icon(icon);

        if self.settings.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("Falha ao criar janela"),
        );
        let gpu = match GpuContext::new(
            window.clone(),
            self.settings.vsync,
            self.settings.graphics_api,
        ) {
            Ok(gpu) => gpu,
            Err(e) => {
                show_fatal_error(&e);
                event_loop.exit();
                return;
            }
        };
        let pipeline = RenderPipelineManager::new(&gpu, self.settings.render_scale);
        let ui_mgr = UiManager::new(&window);

        self.pipeline = Some(pipeline);
        self.gpu = Some(gpu);
        self.ui_mgr = Some(ui_mgr);
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(window), Some(ui_mgr)) = (&self.window, &mut self.ui_mgr) {
            let _ = ui_mgr.state.on_window_event(window, &event);
        }

        match event {
            WindowEvent::CloseRequested => {
                self.settings.save();
                self.scores.save();
                event_loop.exit();
            }
            WindowEvent::Focused(false) => {
                if self.screen == AppScreen::Playing && !self.editor_open() {
                    self.pause_game();
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(gpu) = &mut self.gpu
                    && gpu.size != size
                {
                    gpu.resize(size);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                self.input.handle_key(&event);
            }
            WindowEvent::MouseInput { button, state, .. } => {
                if self.screen == AppScreen::ScreenSaver && state == ElementState::Pressed {
                    self.exit_screensaver();
                } else if matches!(self.screen, AppScreen::Credits | AppScreen::Midpoint)
                    && state == ElementState::Pressed
                {
                    self.leave_end_screen();
                } else {
                    self.input.handle_mouse_button(button, state);
                    if button == MouseButton::Left
                        && state == ElementState::Pressed
                        && self.screen == AppScreen::Playing
                        && !self.editor_open()
                    {
                        self.set_cursor_locked(true);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.input.handle_cursor_moved(position.x, position.y);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.input.handle_mouse_wheel(delta);
            }
            WindowEvent::RedrawRequested => {
                self.tick_and_render(event_loop);
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if self.screen == AppScreen::Playing
            && !self.editor_open()
            && let DeviceEvent::MouseMotion { delta: (dx, dy) } = event
        {
            self.input.handle_mouse_motion(dx, dy);
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

fn load_window_icon() -> Option<Icon> {
    let img = image::open(asset_path("MarbleMarcher.png"))
        .ok()?
        .to_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}
