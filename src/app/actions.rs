use super::App;
use crate::audio::MusicId;
use crate::game::CamMode;
use crate::ui::{AppScreen, UiAction};
use std::time::Instant;
use winit::event_loop::ActiveEventLoop;
use winit::window::Fullscreen;

impl App {
    pub(super) fn apply_ui_action(
        &mut self,
        action: UiAction,
        now_sec: f64,
        event_loop: &ActiveEventLoop,
    ) {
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
                self.apply_volumes();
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
                self.apply_volumes();
                self.settings_dirty_at = Some(Instant::now());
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
                        Ok(path) => {
                            ui.set_status(format!("Fase salva em {}", path.display()), now_sec)
                        }
                        Err(e) => ui.set_status(e, now_sec),
                    }
                }
            }
            UiAction::AddCurrentAsNewLevel => {
                let mut copy = self.scene.level_copy.clone();
                copy.name = format!("{} (Custom)", copy.name);
                copy.custom = true;
                self.scene.levels.levels.push(copy);
                self.scene.cur_level = self.scene.levels.len() - 1;
                if let Some(ui) = &mut self.ui_mgr {
                    match self.scene.levels.save() {
                        Ok(path) => ui.set_status(
                            format!("Nova fase adicionada em {}", path.display()),
                            now_sec,
                        ),
                        Err(e) => ui.set_status(e, now_sec),
                    }
                }
            }
            UiAction::None => {}
        }
    }
}
