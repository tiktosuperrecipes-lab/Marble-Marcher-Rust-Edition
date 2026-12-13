use super::App;
use crate::ui::AppScreen;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::KeyCode;

impl App {
    pub(super) fn handle_hotkeys(&mut self, event_loop: &ActiveEventLoop) {
        if matches!(self.screen, AppScreen::Credits | AppScreen::Midpoint) {
            if self.input.was_key_pressed(KeyCode::Space)
                || self.input.was_key_pressed(KeyCode::Enter)
                || self.input.was_key_pressed(KeyCode::Escape)
            {
                self.leave_end_screen();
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
                AppScreen::ScreenSaver => self.exit_screensaver(),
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
            self.scene.cheats.enabled = true;
            let mut lock_cursor = None;
            if let Some(ui) = &mut self.ui_mgr {
                ui.editor_open = !ui.editor_open;
                lock_cursor = Some(!ui.editor_open);
            }
            if let Some(lock) = lock_cursor {
                self.set_cursor_locked(lock);
            }
        }

        let total = self.scene.levels.campaign_len();
        if self.input.was_key_pressed(KeyCode::F1)
            && total > 0
            && self.scores.has_completed(total - 1)
        {
            self.scene.cheats.enabled = true;
            if let Some(ui) = &mut self.ui_mgr {
                ui.show_cheats = !ui.show_cheats;
            }
        }

        if self.scene.cheats.enabled {
            self.handle_cheat_keys();
        }
    }

    fn handle_cheat_keys(&mut self) {
        let pressed = |k| self.input.was_key_pressed(k);
        let (color, free, grav, hyper, ignore, motion, planet, zoom) = (
            pressed(KeyCode::KeyC),
            pressed(KeyCode::KeyF),
            pressed(KeyCode::KeyG),
            pressed(KeyCode::KeyH),
            pressed(KeyCode::KeyI),
            pressed(KeyCode::KeyM),
            pressed(KeyCode::KeyP),
            pressed(KeyCode::KeyZ),
        );

        if color {
            let c = [
                self.next_rand_color(),
                self.next_rand_color(),
                self.next_rand_color(),
            ];
            self.scene.set_fractal_color(c);
        }
        if planet {
            self.scene.level_copy.planet = !self.scene.level_copy.planet;
        }

        let cheats = &mut self.scene.cheats;
        cheats.free_camera ^= free;
        cheats.hyper_speed ^= hyper;
        cheats.ignore_goal ^= ignore;
        cheats.disable_motion ^= motion;
        if grav {
            cheats.cycle_gravity();
        }
        if zoom {
            cheats.toggle_zoom_or_clear_param();
        }
        if let Some(idx) = self.input.pressed_cheat_param() {
            cheats.param_mod = Some(idx);
        }
    }
}
