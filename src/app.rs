use crate::audio::{AudioEngine, MusicId};
use crate::config::{Scores, Settings, asset_path};
use crate::game::{CamMode, Scene, SceneEvents};
use crate::input::InputState;
use crate::math::LevelSet;
use crate::render::GpuContext;
use crate::render::pipeline::RenderPipelineManager;
use crate::render::uniforms::RaymarchUniforms;
use crate::ui::editor::draw_fractal_editor;
use crate::ui::hud::{draw_end_screen, draw_playing_hud};
use crate::ui::menus::{
    draw_controls, draw_levels, draw_main_menu, draw_paused, draw_settings_screen,
};
use crate::ui::{AppScreen, UiAction, UiManager};
use egui_wgpu::ScreenDescriptor;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::KeyCode;
use winit::window::{CursorGrabMode, Fullscreen, Icon, Window, WindowId};

const FIXED_DT: f64 = 1.0 / 60.0;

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

    fn pause_game(&mut self) {
        self.screen = AppScreen::Paused;
        self.scene.exposure = 0.5;
        self.audio.set_volumes(
            self.settings.effective_music_volume(true),
            self.settings.effective_sfx_volume(),
        );
        self.set_cursor_locked(false);
    }

    fn resume_game(&mut self) {
        self.screen = AppScreen::Playing;
        self.scene.exposure = 1.0;
        self.audio.set_volumes(
            self.settings.effective_music_volume(false),
            self.settings.effective_sfx_volume(),
        );
        let lock = !self.ui_mgr.as_ref().is_some_and(|u| u.editor_open);
        self.set_cursor_locked(lock);
    }

    fn next_rand_color(&mut self) -> f32 {
        self.rng_seed ^= self.rng_seed << 13;
        self.rng_seed ^= self.rng_seed >> 17;
        self.rng_seed ^= self.rng_seed << 5;
        ((self.rng_seed % 201) as f32 - 100.0) * 0.01
    }

    fn handle_hotkeys(&mut self, event_loop: &ActiveEventLoop) {
        if matches!(self.screen, AppScreen::Credits | AppScreen::Midpoint) {
            if self.input.was_key_pressed(KeyCode::Space)
                || self.input.was_key_pressed(KeyCode::Enter)
                || self.input.was_key_pressed(KeyCode::Escape)
            {
                if self.screen == AppScreen::Credits {
                    self.screen = AppScreen::MainMenu;
                    self.scene.set_mode(CamMode::Intro);
                    self.scene.exposure = 1.0;
                    self.audio.play_music(MusicId::Menu);
                    self.set_cursor_locked(false);
                } else {
                    self.screen = AppScreen::Playing;
                    self.scene.exposure = 1.0;
                    let mut ev = SceneEvents::default();
                    self.scene.start_next_level(&mut ev);
                    self.audio
                        .play_music(MusicId::Level(self.scene.current_music_index()));
                    self.set_cursor_locked(true);
                }
            }
            return;
        }

        if self.input.pause_pressed() {
            match self.screen {
                AppScreen::MainMenu => {
                    self.settings.save();
                    self.scores.save();
                    event_loop.exit();
                }
                AppScreen::Controls | AppScreen::Levels | AppScreen::Settings => {
                    self.screen = AppScreen::MainMenu;
                    self.scene.exposure = 1.0;
                }
                AppScreen::ScreenSaver => {
                    self.screen = AppScreen::MainMenu;
                    self.scene.set_mode(CamMode::Intro);
                }
                AppScreen::Paused => self.resume_game(),
                AppScreen::Playing => self.pause_game(),
                _ => {}
            }
        }

        if self.screen != AppScreen::Playing {
            return;
        }

        if self.input.restart_pressed() {
            self.scene.reset_level();
        }

        if self.input.was_key_pressed(KeyCode::F2) {
            self.scene.enable_cheats = true;
            let mut lock_cursor = None;
            if let Some(ui) = &mut self.ui_mgr {
                ui.editor_open = !ui.editor_open;
                lock_cursor = Some(!ui.editor_open);
            }
            if let Some(lock) = lock_cursor {
                self.set_cursor_locked(lock);
            }
        }

        let total = self.scene.levels.len();
        if self.input.was_key_pressed(KeyCode::F1)
            && total > 0
            && self.scores.has_completed(total - 1)
        {
            self.scene.enable_cheats = true;
            if let Some(ui) = &mut self.ui_mgr {
                ui.show_cheats = !ui.show_cheats;
            }
        }

        if self.scene.enable_cheats {
            if self.input.was_key_pressed(KeyCode::KeyC) {
                let c = [
                    self.next_rand_color(),
                    self.next_rand_color(),
                    self.next_rand_color(),
                ];
                self.scene.level_copy.params.color = c;
                self.scene.frac_params.color = c;
                self.scene.frac_params_smooth.color = c;
            }
            if self.input.was_key_pressed(KeyCode::KeyF) {
                self.scene.free_camera = !self.scene.free_camera;
            }
            if self.input.was_key_pressed(KeyCode::KeyG) {
                self.scene.gravity_mode = (self.scene.gravity_mode + 1) % 3;
            }
            if self.input.was_key_pressed(KeyCode::KeyH) {
                self.scene.hyper_speed = !self.scene.hyper_speed;
            }
            if self.input.was_key_pressed(KeyCode::KeyI) {
                self.scene.ignore_goal = !self.scene.ignore_goal;
            }
            if self.input.was_key_pressed(KeyCode::KeyM) {
                self.scene.disable_motion = !self.scene.disable_motion;
            }
            if self.input.was_key_pressed(KeyCode::KeyP) {
                self.scene.level_copy.planet = !self.scene.level_copy.planet;
            }
            if self.input.was_key_pressed(KeyCode::KeyZ) {
                if self.scene.param_mod.is_some() {
                    self.scene.param_mod = None;
                } else {
                    self.scene.zoom_to_scale = !self.scene.zoom_to_scale;
                }
            }
            if let Some(idx) = self.input.pressed_cheat_param() {
                self.scene.param_mod = Some(idx);
            }
        }
    }

    fn tick_and_render(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        if dt > 0.0 {
            let inst_fps = (1.0 / dt as f32).min(240.0);
            self.smooth_fps = self.smooth_fps * 0.9 + inst_fps * 0.1;
        }

        self.input.poll_gamepad();
        self.handle_hotkeys(event_loop);

        let editor_open = self.ui_mgr.as_ref().is_some_and(|u| u.editor_open);
        if self.screen != AppScreen::Paused {
            self.accumulator += dt;
        }

        let mut first_step = true;
        let sens = 0.003 * self.settings.mouse_sensitivity;
        let y_sign = if self.settings.invert_y { 1.0 } else { -1.0 };

        while self.accumulator >= FIXED_DT && self.screen != AppScreen::Paused {
            let (pad_look, pad_zoom) = self.input.gamepad_look_and_zoom(FIXED_DT as f32);
            let (cam_dx, cam_dy, cam_dz) = if self.screen == AppScreen::Playing && !editor_open {
                let md = if first_step {
                    self.input.mouse_delta
                } else {
                    glam::Vec2::ZERO
                };
                let sd = if first_step {
                    self.input.scroll_delta
                } else {
                    0.0
                };
                (
                    -md.x * sens + pad_look.x * self.settings.gamepad_sensitivity,
                    md.y * sens * y_sign + pad_look.y * self.settings.gamepad_sensitivity,
                    sd * 0.2 + pad_zoom,
                )
            } else {
                (0.0, 0.0, 0.0)
            };

            let move_in = if self.screen == AppScreen::Playing && !editor_open {
                self.input.move_axes()
            } else {
                glam::Vec2::ZERO
            };

            let active_play = self.screen == AppScreen::Playing && !editor_open;
            let events = self.scene.step_tick(
                move_in,
                cam_dx,
                cam_dy,
                cam_dz,
                self.input.jump_pressed() && active_play,
                self.input.jump_held() && active_play,
                self.input.thruster_held() && active_play,
                self.input.speedup_held() && active_play,
                &self.settings,
                &mut self.scores,
            );

            if events.shattered {
                self.audio.play_shatter();
            } else if events.bounce_intensity > 0.1 {
                self.audio.play_bounce(events.bounce_intensity);
            }
            if events.goal_reached {
                self.audio.play_goal();
                self.scores.save();
            }
            if let Some((_, is_go)) = events.countdown_tick {
                self.audio.play_countdown(is_go);
            }
            if let Some(track_idx) = events.music_track {
                self.audio.play_music(MusicId::Level(track_idx));
            }

            if self.scene.cam_mode == CamMode::Final && self.screen != AppScreen::Credits {
                self.screen = AppScreen::Credits;
                self.scene.exposure = 0.5;
                self.audio.play_music(MusicId::Credits);
                self.set_cursor_locked(false);
            } else if self.scene.cam_mode == CamMode::Midpoint && self.screen != AppScreen::Midpoint
            {
                self.screen = AppScreen::Midpoint;
                self.scene.exposure = 0.5;
                self.audio.play_music(MusicId::Credits);
                self.set_cursor_locked(false);
            }

            first_step = false;
            self.accumulator -= FIXED_DT;
        }
        self.input.clear_frame_deltas();

        let (Some(window), Some(gpu), Some(pipeline), Some(ui_mgr)) =
            (&self.window, &mut self.gpu, &mut self.pipeline, &mut self.ui_mgr)
        else {
            return;
        };

        pipeline.ensure_render_target(gpu, self.settings.render_scale);
        let render_dims = (pipeline.render_width, pipeline.render_height);
        let gpu_label = gpu.gpu_label();
        let active_api = gpu.active_api;
        let now_sec = now.duration_since(self.start_time).as_secs_f64();

        let raw_input = ui_mgr.state.take_egui_input(window);
        let mut ui_action = UiAction::None;
        let mut hover_sfx = false;
        let ctx = ui_mgr.ctx().clone();

        let full_output = ctx.run_ui(raw_input, |ui| match self.screen {
            AppScreen::MainMenu => {
                ui_action = draw_main_menu(ui, ui_mgr, &mut hover_sfx);
            }
            AppScreen::Controls => {
                ui_action = draw_controls(ui, ui_mgr, &mut hover_sfx);
            }
            AppScreen::Levels => {
                ui_action = draw_levels(ui, ui_mgr, &self.scene, &self.scores, &mut hover_sfx);
            }
            AppScreen::Settings => {
                ui_action = draw_settings_screen(
                    ui,
                    ui_mgr,
                    &mut self.settings,
                    render_dims,
                    &gpu_label,
                    active_api,
                    &mut hover_sfx,
                );
            }
            AppScreen::Playing => {
                draw_playing_hud(ui, ui_mgr, &self.scene, &self.settings, self.smooth_fps);
                let ed_act = draw_fractal_editor(ui, ui_mgr, &mut self.scene, now_sec);
                if ed_act != UiAction::None {
                    ui_action = ed_act;
                }
            }
            AppScreen::Paused => {
                ui_action = draw_paused(
                    ui,
                    ui_mgr,
                    &mut self.settings,
                    render_dims,
                    &gpu_label,
                    active_api,
                    &mut hover_sfx,
                );
            }
            AppScreen::Credits => draw_end_screen(ui, &self.scene, false),
            AppScreen::Midpoint => draw_end_screen(ui, &self.scene, true),
            AppScreen::ScreenSaver => {}
        });

        ui_mgr
            .state
            .handle_platform_output(window, full_output.platform_output);
        let paint_jobs = ctx.tessellate(full_output.shapes, full_output.pixels_per_point);

        if hover_sfx {
            self.audio.play_hover();
        }
        if ui_action != UiAction::None {
            self.apply_ui_action(ui_action, now_sec, event_loop);
        }

        if self.skip_render_frames > 0 {
            self.skip_render_frames -= 1;
            return;
        }

        let Some(gpu) = &mut self.gpu else { return };
        let Some(pipeline) = &mut self.pipeline else { return };
        let Some(window) = &self.window else { return };

        let uniforms = RaymarchUniforms::from_scene(
            &self.scene,
            &self.settings,
            pipeline.render_width,
            pipeline.render_height,
        );
        let screen_desc = ScreenDescriptor {
            size_in_pixels: [gpu.size.width.max(1), gpu.size.height.max(1)],
            pixels_per_point: window.scale_factor() as f32,
        };

        pipeline.render_frame(
            gpu,
            &uniforms,
            &full_output.textures_delta,
            &paint_jobs,
            &screen_desc,
        );
    }

    fn apply_ui_action(&mut self, action: UiAction, now_sec: f64, event_loop: &ActiveEventLoop) {
        match action {
            UiAction::Play => {
                self.audio.play_click();
                self.screen = AppScreen::Playing;
                self.scene.start_new_game(&self.scores);
                self.audio
                    .play_music(MusicId::Level(self.scene.current_music_index()));
                self.set_cursor_locked(true);
            }
            UiAction::OpenLevels => {
                self.audio.play_click();
                self.screen = AppScreen::Levels;
                self.scene.exposure = 0.5;
            }
            UiAction::OpenSettings => {
                self.audio.play_click();
                self.screen = AppScreen::Settings;
                self.scene.exposure = 0.5;
            }
            UiAction::OpenControls => {
                self.audio.play_click();
                self.screen = AppScreen::Controls;
            }
            UiAction::OpenScreenSaver => {
                self.audio.play_click();
                self.screen = AppScreen::ScreenSaver;
                self.scene.set_mode(CamMode::ScreenSaver);
            }
            UiAction::Exit => {
                self.audio.play_click();
                self.settings.save();
                self.scores.save();
                event_loop.exit();
            }
            UiAction::BackToMenu => {
                self.audio.play_click();
                self.screen = AppScreen::MainMenu;
                self.scene.exposure = 1.0;
            }
            UiAction::StartLevel(lvl) => {
                self.audio.play_click();
                self.screen = AppScreen::Playing;
                self.scene.exposure = 1.0;
                self.scene.start_single(lvl);
                self.audio
                    .play_music(MusicId::Level(self.scene.current_music_index()));
                self.set_cursor_locked(true);
            }
            UiAction::Resume => {
                self.audio.play_click();
                self.resume_game();
            }
            UiAction::Restart => {
                self.audio.play_click();
                self.scene.reset_level();
                self.resume_game();
            }
            UiAction::QuitToMenuOrLevels => {
                self.audio.play_click();
                if self.scene.play_single {
                    self.screen = AppScreen::Levels;
                    self.scene.exposure = 0.5;
                } else {
                    self.screen = AppScreen::MainMenu;
                    self.scene.exposure = 1.0;
                }
                self.scene.set_mode(CamMode::Intro);
                self.audio.set_volumes(
                    self.settings.effective_music_volume(false),
                    self.settings.effective_sfx_volume(),
                );
                self.audio.play_music(MusicId::Menu);
                self.set_cursor_locked(false);
            }
            UiAction::ToggleFullscreen => {
                if let Some(gpu) = &self.gpu {
                    gpu.wait_idle();
                }
                if let Some(w) = &self.window {
                    let fs = if self.settings.fullscreen {
                        Some(Fullscreen::Borderless(w.current_monitor()))
                    } else {
                        None
                    };
                    w.set_fullscreen(fs);
                    let new_size = w.inner_size();
                    if let Some(gpu) = &mut self.gpu {
                        gpu.resize(new_size);
                    }
                }
                self.skip_render_frames = 2;
                self.settings.save();
            }
            UiAction::ToggleVsync => {
                if let Some(gpu) = &mut self.gpu {
                    gpu.set_vsync(self.settings.vsync);
                }
                self.settings.save();
            }
            UiAction::SettingsChanged => {
                self.audio.set_volumes(
                    self.settings
                        .effective_music_volume(self.screen == AppScreen::Paused),
                    self.settings.effective_sfx_volume(),
                );
                self.settings.save();
            }
            UiAction::RestartApp => {
                self.settings.save();
                self.scores.save();
                self.audio.stop_music();
                self.pipeline.take();
                self.gpu.take();
                self.ui_mgr.take();
                self.window.take();
                self.skip_render_frames = 2;
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).spawn();
                }
                event_loop.exit();
            }
            UiAction::SaveLevels => {
                let idx = self.scene.cur_level;
                self.scene.levels.levels[idx] = self.scene.level_copy.clone();
                if let Some(ui) = &mut self.ui_mgr {
                    match self.scene.levels.save() {
                        Ok(()) => ui.set_status("Fase salva em assets/levels.ron!", now_sec),
                        Err(e) => ui.set_status(e, now_sec),
                    }
                }
            }
            UiAction::AddCurrentAsNewLevel => {
                let mut copy = self.scene.level_copy.clone();
                copy.name = format!("{} (Custom)", copy.name);
                self.scene.levels.levels.push(copy);
                self.scene.cur_level = self.scene.levels.len() - 1;
                if let Some(ui) = &mut self.ui_mgr {
                    match self.scene.levels.save() {
                        Ok(()) => {
                            ui.set_status("Nova fase adicionada em assets/levels.ron!", now_sec)
                        }
                        Err(e) => ui.set_status(e, now_sec),
                    }
                }
            }
            UiAction::None => {}
        }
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
        let gpu = GpuContext::new(window.clone(), self.settings.vsync, self.settings.graphics_api);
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
                let editor_open = self.ui_mgr.as_ref().is_some_and(|u| u.editor_open);
                if self.screen == AppScreen::Playing && !editor_open {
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
                    self.screen = AppScreen::MainMenu;
                    self.scene.set_mode(CamMode::Intro);
                } else if matches!(self.screen, AppScreen::Credits | AppScreen::Midpoint)
                    && state == ElementState::Pressed
                {
                    if self.screen == AppScreen::Credits {
                        self.screen = AppScreen::MainMenu;
                        self.scene.set_mode(CamMode::Intro);
                        self.scene.exposure = 1.0;
                        self.audio.play_music(MusicId::Menu);
                    } else {
                        self.screen = AppScreen::Playing;
                        self.scene.exposure = 1.0;
                        let mut ev = SceneEvents::default();
                        self.scene.start_next_level(&mut ev);
                        self.audio
                            .play_music(MusicId::Level(self.scene.current_music_index()));
                        self.set_cursor_locked(true);
                    }
                } else {
                    self.input.handle_mouse_button(button, state);
                    if button == MouseButton::Left
                        && state == ElementState::Pressed
                        && self.screen == AppScreen::Playing
                        && !self.ui_mgr.as_ref().is_some_and(|u| u.editor_open)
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
        let editor_open = self.ui_mgr.as_ref().is_some_and(|u| u.editor_open);
        if self.screen == AppScreen::Playing && !editor_open {
            if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
                self.input.handle_mouse_motion(dx, dy);
            }
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

fn load_window_icon() -> Option<Icon> {
    let img = image::open(asset_path("MarbleMarcher.png")).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}