use super::{UiAction, UiManager, menu_text_button, outlined_text};
use crate::config::settings::{GraphicsApi, MarbleType};
use crate::config::{Scores, Settings};
use crate::game::Scene;
use egui::{Align2, Area, Color32, FontId, Id, Pos2, ScrollArea, Ui, Vec2, Window};

const LEVELS_PER_PAGE: usize = 15;

pub fn draw_main_menu(ui: &mut Ui, ui_mgr: &mut UiManager, hover_sfx: &mut bool) -> UiAction {
    let mut action = UiAction::None;
    let screen = ui.ctx().content_rect();
    let scale = (screen.width() / 1280.0).clamp(0.65, 1.5);

    outlined_text(
        ui.painter(),
        Pos2::new(60.0 * scale, 24.0 * scale),
        Align2::LEFT_TOP,
        "Marble\nMarcher",
        FontId::proportional(64.0 * scale),
        Color32::WHITE,
    );
    outlined_text(
        ui.painter(),
        Pos2::new(16.0 * scale, screen.height() - 16.0 * scale),
        Align2::LEFT_BOTTOM,
        "2019 CodeParade | Rust + Vulkan Update\nMusic by PettyTheft",
        FontId::monospace(20.0 * scale),
        Color32::WHITE,
    );

    Area::new(Id::unique("main_menu_area"))
        .fixed_pos(Pos2::new(72.0 * scale, 195.0 * scale))
        .show(ui.ctx(), |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 8.0 * scale);
            if menu_text_button(ui, ui_mgr, "mm_play", "Play", 44.0 * scale, hover_sfx) {
                action = UiAction::Play;
            }
            if menu_text_button(ui, ui_mgr, "mm_levels", "Levels", 44.0 * scale, hover_sfx) {
                action = UiAction::OpenLevels;
            }
            if menu_text_button(ui, ui_mgr, "mm_settings", "Settings", 44.0 * scale, hover_sfx) {
                action = UiAction::OpenSettings;
            }
            if menu_text_button(ui, ui_mgr, "mm_controls", "Controls", 44.0 * scale, hover_sfx) {
                action = UiAction::OpenControls;
            }
            if menu_text_button(ui, ui_mgr, "mm_ssaver", "Screen Saver", 44.0 * scale, hover_sfx) {
                action = UiAction::OpenScreenSaver;
            }
            if menu_text_button(ui, ui_mgr, "mm_exit", "Exit", 44.0 * scale, hover_sfx) {
                action = UiAction::Exit;
            }
        });

    action
}

pub fn draw_controls(ui: &mut Ui, ui_mgr: &mut UiManager, hover_sfx: &mut bool) -> UiAction {
    let mut action = UiAction::None;
    let screen = ui.ctx().content_rect();
    let scale = (screen.width() / 1280.0).clamp(0.65, 1.5);

    Area::new(Id::unique("controls_area"))
        .fixed_pos(Pos2::new(60.0 * scale, 120.0 * scale))
        .show(ui.ctx(), |ui| {
            outlined_text(
                ui.painter(),
                Pos2::new(60.0 * scale, 50.0 * scale),
                Align2::LEFT_TOP,
                "Controls",
                FontId::proportional(48.0 * scale),
                Color32::WHITE,
            );

            egui::Grid::new("ctrl_grid")
                .spacing(Vec2::new(40.0 * scale, 12.0 * scale))
                .show(ui, |ui| {
                    let rows = [
                        ("Roll", "WASD / Setas / Analógico Esq."),
                        ("Camera", "Mouse / Analógico Dir."),
                        ("Zoom", "Scroll / Gatilhos LT-RT"),
                        ("Jump (Custom Mode)", "Space / Botão A"),
                        ("Thruster (Custom Mode)", "Shift / Space caindo / Botão X"),
                        ("Restart", "R / Botão Dir. / Botão B"),
                        ("Pause", "Esc / Start"),
                        ("Fractal Editor", "F2"),
                        ("Cheats (unlocked)", "F1"),
                    ];
                    for (k, v) in rows {
                        ui.label(
                            egui::RichText::new(k)
                                .font(FontId::proportional(24.0 * scale))
                                .color(Color32::LIGHT_GRAY),
                        );
                        ui.label(
                            egui::RichText::new(v)
                                .font(FontId::monospace(22.0 * scale))
                                .color(Color32::WHITE),
                        );
                        ui.end_row();
                    }
                });

            ui.add_space(32.0 * scale);
            if menu_text_button(ui, ui_mgr, "ctrl_back", "Back", 36.0 * scale, hover_sfx) {
                action = UiAction::BackToMenu;
            }
        });

    action
}

pub fn draw_levels(
    ui: &mut Ui,
    ui_mgr: &mut UiManager,
    scene: &Scene,
    scores: &Scores,
    hover_sfx: &mut bool,
) -> UiAction {
    let mut action = UiAction::None;
    let total = scene.levels.len();
    let num_pages = 1 + total.saturating_sub(1) / LEVELS_PER_PAGE;
    ui_mgr.level_page = ui_mgr.level_page.min(num_pages.saturating_sub(1));

    let screen = ui.ctx().content_rect();
    let scale = (screen.width() / 1280.0).clamp(0.65, 1.5);
    let page_start = ui_mgr.level_page * LEVELS_PER_PAGE;

    Area::new(Id::unique("levels_area"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            egui::Grid::new("levels_grid")
                .spacing(Vec2::new(40.0 * scale, 28.0 * scale))
                .show(ui, |ui| {
                    for slot in 0..LEVELS_PER_PAGE {
                        let lvl = page_start + slot;
                        ui.vertical(|ui| {
                            if lvl < total {
                                let unlocked = scores.has_unlocked(lvl);
                                let title = if unlocked {
                                    format!("{}. {}", lvl + 1, scene.levels.get(lvl).name)
                                } else {
                                    format!("{}. ???", lvl + 1)
                                };
                                let id_str = format!("lvl_btn_{lvl}");
                                if unlocked {
                                    if menu_text_button(ui, ui_mgr, &id_str, &title, 22.0 * scale, hover_sfx) {
                                        action = UiAction::StartLevel(lvl);
                                    }
                                } else {
                                    ui.label(
                                        egui::RichText::new(title)
                                            .font(FontId::proportional(22.0 * scale))
                                            .color(Color32::GRAY),
                                    );
                                }
                                if let Some(best) = scores.get(lvl) {
                                    ui.label(
                                        egui::RichText::new(Scores::format_ticks(best))
                                            .font(FontId::monospace(22.0 * scale))
                                            .color(Color32::from_rgb(64, 255, 64)),
                                    );
                                }
                            }
                        });
                        if slot % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });

            ui.add_space(24.0 * scale);
            ui.horizontal(|ui| {
                if ui_mgr.level_page > 0
                    && menu_text_button(ui, ui_mgr, "lvl_prev", "< Prev", 28.0 * scale, hover_sfx)
                {
                    ui_mgr.level_page -= 1;
                }
                ui.add_space(24.0 * scale);
                if menu_text_button(ui, ui_mgr, "lvl_back", "Back", 28.0 * scale, hover_sfx) {
                    action = UiAction::BackToMenu;
                }
                ui.add_space(24.0 * scale);
                if ui_mgr.level_page + 1 < num_pages
                    && menu_text_button(ui, ui_mgr, "lvl_next", "Next >", 28.0 * scale, hover_sfx)
                {
                    ui_mgr.level_page += 1;
                }
            });
        });

    action
}

pub fn draw_settings_screen(
    ui: &mut Ui,
    ui_mgr: &mut UiManager,
    settings: &mut Settings,
    render_dims: (u32, u32),
    gpu_label: &str,
    active_api: GraphicsApi,
    hover_sfx: &mut bool,
) -> UiAction {
    let mut action = UiAction::None;

    Window::new("Settings")
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .default_width(500.0)
        .show(ui.ctx(), |ui| {
            ScrollArea::vertical().max_height(540.0).show(ui, |ui| {
                action = draw_settings_body(
                    ui,
                    settings,
                    render_dims,
                    gpu_label,
                    active_api,
                    &mut ui_mgr.api_restart_pending,
                );
            });
            ui.separator();
            if menu_text_button(ui, ui_mgr, "set_back", "Back", 26.0, hover_sfx) {
                action = UiAction::BackToMenu;
            }
        });

    action
}

pub fn draw_paused(
    ui: &mut Ui,
    ui_mgr: &mut UiManager,
    settings: &mut Settings,
    render_dims: (u32, u32),
    gpu_label: &str,
    active_api: GraphicsApi,
    hover_sfx: &mut bool,
) -> UiAction {
    let mut action = UiAction::None;

    Window::new("Paused")
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .collapsible(false)
        .resizable(false)
        .default_width(500.0)
        .show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                if menu_text_button(ui, ui_mgr, "p_cont", "Continue", 26.0, hover_sfx) {
                    action = UiAction::Resume;
                }
                ui.add_space(16.0);
                if menu_text_button(ui, ui_mgr, "p_rest", "Restart", 26.0, hover_sfx) {
                    action = UiAction::Restart;
                }
                ui.add_space(16.0);
                if menu_text_button(ui, ui_mgr, "p_quit", "Quit", 26.0, hover_sfx) {
                    action = UiAction::QuitToMenuOrLevels;
                }
            });

            ui.separator();
            ScrollArea::vertical().max_height(500.0).show(ui, |ui| {
                let body_action = draw_settings_body(
                    ui,
                    settings,
                    render_dims,
                    gpu_label,
                    active_api,
                    &mut ui_mgr.api_restart_pending,
                );
                if action == UiAction::None {
                    action = body_action;
                }
            });
        });

    action
}

fn draw_settings_body(
    ui: &mut Ui,
    settings: &mut Settings,
    render_dims: (u32, u32),
    gpu_label: &str,
    active_api: GraphicsApi,
    api_restart_pending: &mut bool,
) -> UiAction {
    let mut action = UiAction::None;
    let mut changed = false;

    ui.heading("Tipo de Bolinha");
    ui.horizontal(|ui| {
        for mt in [MarbleType::Glass, MarbleType::Rubber] {
            if ui
                .selectable_value(&mut settings.marble_type, mt, mt.label())
                .changed()
            {
                changed = true;
            }
        }
    });
    if settings.marble_type == MarbleType::Rubber {
        ui.label(
            egui::RichText::new("Opaca, mais aderência e camada elástica que amortece impactos.")
                .small()
                .color(Color32::from_rgb(255, 165, 120)),
        );
    }

    ui.separator();
    ui.heading("Modo Bolinha Customizável");
    changed |= ui
        .checkbox(
            &mut settings.custom_marble_mode,
            "Ativar Modo Custom (desativa recordes oficiais)",
        )
        .changed();

    if settings.custom_marble_mode {
        ui.indent("custom_marble_indent", |ui| {
            changed |= ui.checkbox(&mut settings.can_jump, "Pode Pular (Space / A)").changed();
            changed |= ui
                .add_enabled(
                    settings.can_jump,
                    egui::Slider::new(&mut settings.jump_force, 0.4..=3.0)
                        .step_by(0.05)
                        .text("Força do Pulo"),
                )
                .changed();

            changed |= ui
                .add(
                    egui::Slider::new(&mut settings.marble_torque, 0.4..=4.0)
                        .step_by(0.05)
                        .text("Torque / Potência"),
                )
                .changed();

            changed |= ui
                .checkbox(
                    &mut settings.thruster_enabled,
                    "Propulsor de Queda (Shift / Space caindo / X)",
                )
                .changed();
            changed |= ui
                .add_enabled(
                    settings.thruster_enabled,
                    egui::Slider::new(&mut settings.thruster_power, 0.3..=2.5)
                        .step_by(0.05)
                        .text("Força do Propulsor"),
                )
                .changed();
            changed |= ui
                .add_enabled(
                    settings.thruster_enabled,
                    egui::Checkbox::new(&mut settings.thruster_infinite, "Combustível Infinito"),
                )
                .changed();

            if ui.button("Restaurar Padrão da Bolinha").clicked() {
                settings.can_jump = true;
                settings.jump_force = 1.0;
                settings.marble_torque = 1.0;
                settings.thruster_enabled = true;
                settings.thruster_power = 1.15;
                settings.thruster_infinite = false;
                changed = true;
            }
        });
    }

    ui.separator();
    ui.heading(format!("Vídeo & GPU ({gpu_label})"));

    ui.horizontal(|ui| {
        ui.label("API Gráfica:");
        #[cfg(target_os = "windows")]
        let apis = [
            GraphicsApi::Auto,
            GraphicsApi::Vulkan,
            GraphicsApi::Dx12,
            GraphicsApi::OpenGl,
        ];
        #[cfg(not(target_os = "windows"))]
        let apis = [GraphicsApi::Auto, GraphicsApi::Vulkan, GraphicsApi::OpenGl];

        for api in apis {
            if ui
                .selectable_value(&mut settings.graphics_api, api, api.label())
                .changed()
            {
                *api_restart_pending = settings.graphics_api != active_api;
                changed = true;
            }
        }
    });

    if *api_restart_pending {
        ui.horizontal(|ui| {
            ui.colored_label(
                Color32::from_rgb(255, 210, 80),
                format!("Reinicie para aplicar {}", settings.graphics_api.label()),
            );
            if ui.button("Reiniciar Agora").clicked() {
                action = UiAction::RestartApp;
            }
        });
    }

    changed |= ui
        .add(
            egui::Slider::new(&mut settings.render_scale, 0.25..=2.0)
                .step_by(0.05)
                .text(format!("Render Scale ({}x{})", render_dims.0, render_dims.1)),
        )
        .changed();

    changed |= ui
        .checkbox(
            &mut settings.checkerboard_mode,
            "Modo Performance / Xadrez 50% (~2x FPS p/ PC fraco)",
        )
        .changed();

    ui.horizontal(|ui| {
        ui.label("Anti-Aliasing:");
        for aa in [1_u32, 2, 4] {
            if ui.selectable_value(&mut settings.aa_samples, aa, format!("{aa}x")).changed() {
                changed = true;
            }
        }
    });

    changed |= ui
        .add(egui::Slider::new(&mut settings.max_marches, 300..=1500).text("Raymarch Steps"))
        .changed();

    ui.horizontal(|ui| {
        if ui.checkbox(&mut settings.fullscreen, "Fullscreen").changed() {
            action = UiAction::ToggleFullscreen;
            changed = true;
        }
        if ui.checkbox(&mut settings.vsync, "VSync").changed() {
            action = UiAction::ToggleVsync;
            changed = true;
        }
        changed |= ui.checkbox(&mut settings.show_fps, "FPS").changed();
    });

    ui.separator();
    ui.heading("Áudio & Controles");
    changed |= ui.checkbox(&mut settings.mute, "Mute").changed();
    changed |= ui.add(egui::Slider::new(&mut settings.music_volume, 0.0..=1.0).text("Music Vol")).changed();
    changed |= ui.add(egui::Slider::new(&mut settings.sfx_volume, 0.0..=1.0).text("SFX Vol")).changed();
    changed |= ui.add(egui::Slider::new(&mut settings.mouse_sensitivity, 0.1..=3.0).text("Mouse Sens")).changed();
    changed |= ui.checkbox(&mut settings.invert_y, "Invert Y").changed();
    changed |= ui.checkbox(&mut settings.enable_ghost, "Show Best-Run Ghost").changed();

    if changed && action == UiAction::None {
        action = UiAction::SettingsChanged;
    }
    action
}