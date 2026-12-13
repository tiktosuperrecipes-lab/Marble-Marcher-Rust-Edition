use super::{App, FIXED_DT, SETTINGS_SAVE_DELAY};
use crate::audio::MusicId;
use crate::config::Scores;
use crate::game::physics::MarbleInput;
use crate::game::{CamMode, SceneEvents, TickInput};
use crate::render::uniforms::RaymarchUniforms;
use crate::ui::editor::draw_fractal_editor;
use crate::ui::hud::{draw_end_screen, draw_playing_hud};
use crate::ui::menus::{draw_controls, draw_levels, draw_main_menu};
use crate::ui::settings_menu::{draw_paused, draw_settings_screen};
use crate::ui::{AppScreen, UiAction};
use egui_wgpu::ScreenDescriptor;
use glam::{Vec2, Vec3};
use std::time::Instant;
use winit::event_loop::ActiveEventLoop;

impl App {
    pub(super) fn tick_and_render(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        if dt > 0.0 {
            let inst_fps = (1.0 / dt as f32).min(240.0);
            self.smooth_fps = self.smooth_fps * 0.9 + inst_fps * 0.1;
        }

        if self
            .settings_dirty_at
            .is_some_and(|t| now.duration_since(t) >= SETTINGS_SAVE_DELAY)
        {
            self.settings.save();
            self.settings_dirty_at = None;
        }

        self.input.poll_gamepad();
        self.handle_hotkeys(event_loop);

        let active_play = self.screen == AppScreen::Playing && !self.editor_open();
        if self.screen != AppScreen::Paused {
            self.accumulator += dt;
        }

        let mut steps_run = 0u32;
        while self.accumulator >= FIXED_DT && self.screen != AppScreen::Paused {
            let input = self.build_tick_input(steps_run == 0, active_play);
            self.scene.store_prev();
            let events = self
                .scene
                .step_tick(&input, &self.settings, &mut self.scores);
            self.handle_scene_events(events);
            steps_run += 1;
            self.accumulator -= FIXED_DT;
        }
        // Mouse/scroll/pulo acumulam até um tick consumi-los (frames sem tick em monitores >60Hz)
        if steps_run > 0 || !active_play {
            self.input.clear_tick_input();
        }
        self.input.clear_frame_events();

        let (Some(window), Some(gpu), Some(pipeline), Some(ui_mgr)) = (
            &self.window,
            &mut self.gpu,
            &mut self.pipeline,
            &mut self.ui_mgr,
        ) else {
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
        let Some(pipeline) = &mut self.pipeline else {
            return;
        };
        let Some(window) = &self.window else { return };

        let alpha = (self.accumulator / FIXED_DT) as f32;
        let uniforms = RaymarchUniforms::from_scene(&self.scene, &self.settings, alpha);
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

    /// Monta o input de um tick: mouse/scroll/pulo só entram no primeiro tick do frame
    fn build_tick_input(&self, first_step: bool, active_play: bool) -> TickInput {
        if !active_play {
            return TickInput::default();
        }
        let sens = 0.003 * self.settings.mouse_sensitivity;
        let y_sign = if self.settings.invert_y { 1.0 } else { -1.0 };
        let pad_sens = self.settings.gamepad_sensitivity;
        let (pad_look, pad_zoom) = self.input.gamepad_look_and_zoom(FIXED_DT as f32);
        let (md, sd) = if first_step {
            (self.input.mouse_delta, self.input.scroll_delta)
        } else {
            (Vec2::ZERO, 0.0)
        };

        TickInput {
            marble: MarbleInput {
                move_input: self.input.move_axes(),
                jump_pressed: first_step && self.input.jump_pressed(),
                jump_held: self.input.jump_held(),
                thruster_held: self.input.thruster_held(),
            },
            cam_delta: Vec3::new(
                -md.x * sens + pad_look.x * pad_sens,
                md.y * sens * y_sign + pad_look.y * pad_sens,
                sd * 0.2 + pad_zoom,
            ),
            speedup: self.input.speedup_held(),
        }
    }

    /// Toca sons, grava recordes e troca de tela conforme os eventos do tick
    fn handle_scene_events(&mut self, events: SceneEvents) {
        if events.shattered {
            self.audio.play_shatter();
        } else if events.bounce_intensity > 0.1 {
            self.audio.play_bounce(events.bounce_intensity);
        }
        if events.goal_reached {
            self.audio.play_goal();
            self.scores.save();
        }
        if let Some(replay) = events.new_ghost {
            std::thread::spawn(move || Scores::save_ghost(&replay));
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
        } else if self.scene.cam_mode == CamMode::Midpoint && self.screen != AppScreen::Midpoint {
            self.screen = AppScreen::Midpoint;
            self.scene.exposure = 0.5;
            self.audio.play_music(MusicId::Credits);
            self.set_cursor_locked(false);
        }
    }
}
