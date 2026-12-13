use super::{UiAction, UiManager, menu_text_button, outlined_text};
use crate::config::Scores;
use crate::game::Scene;
use egui::{Align2, Area, Color32, FontId, Id, Pos2, Ui, Vec2};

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
            if menu_text_button(
                ui,
                ui_mgr,
                "mm_settings",
                "Settings",
                44.0 * scale,
                hover_sfx,
            ) {
                action = UiAction::OpenSettings;
            }
            if menu_text_button(
                ui,
                ui_mgr,
                "mm_controls",
                "Controls",
                44.0 * scale,
                hover_sfx,
            ) {
                action = UiAction::OpenControls;
            }
            if menu_text_button(
                ui,
                ui_mgr,
                "mm_ssaver",
                "Screen Saver",
                44.0 * scale,
                hover_sfx,
            ) {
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
                                    if menu_text_button(
                                        ui,
                                        ui_mgr,
                                        &id_str,
                                        &title,
                                        22.0 * scale,
                                        hover_sfx,
                                    ) {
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
