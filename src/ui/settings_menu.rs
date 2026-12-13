use super::{UiAction, UiManager, menu_text_button};
use crate::config::Settings;
use crate::config::settings::{GiQuality, GraphicsApi, MarbleType};
use egui::{Align2, Color32, ScrollArea, Ui, Vec2, Window};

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
            changed |= ui
                .checkbox(&mut settings.can_jump, "Pode Pular (Space / A)")
                .changed();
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
                .text(format!(
                    "Render Scale ({}x{})",
                    render_dims.0, render_dims.1
                )),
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
            if ui
                .selectable_value(&mut settings.aa_samples, aa, format!("{aa}x"))
                .changed()
            {
                changed = true;
            }
        }
    });

    changed |= ui
        .add(egui::Slider::new(&mut settings.max_marches, 300..=1500).text("Raymarch Steps"))
        .changed();

    ui.horizontal(|ui| {
        ui.label("RTGI (luz indireta):");
        for q in GiQuality::ALL {
            changed |= ui
                .selectable_value(&mut settings.gi_quality, q, q.label())
                .changed();
        }
    });
    if settings.gi_quality != GiQuality::Off {
        changed |= ui
            .add(egui::Slider::new(&mut settings.gi_strength, 0.0..=2.0).text("Intensidade GI"))
            .changed();
    }

    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut settings.fullscreen, "Fullscreen")
            .changed()
        {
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
    changed |= ui
        .add(egui::Slider::new(&mut settings.music_volume, 0.0..=1.0).text("Music Vol"))
        .changed();
    changed |= ui
        .add(egui::Slider::new(&mut settings.sfx_volume, 0.0..=1.0).text("SFX Vol"))
        .changed();
    changed |= ui
        .add(egui::Slider::new(&mut settings.mouse_sensitivity, 0.1..=3.0).text("Mouse Sens"))
        .changed();
    changed |= ui.checkbox(&mut settings.invert_y, "Invert Y").changed();
    changed |= ui
        .checkbox(&mut settings.enable_ghost, "Show Best-Run Ghost")
        .changed();

    if changed && action == UiAction::None {
        action = UiAction::SettingsChanged;
    }
    action
}
