use super::{UiAction, UiManager};
use crate::game::Scene;
use crate::math::fractal_de;
use egui::{DragValue, Slider, Ui, Window};

pub fn draw_fractal_editor(
    ui: &mut Ui,
    ui_mgr: &mut UiManager,
    scene: &mut Scene,
    now_sec: f64,
) -> UiAction {
    if !ui_mgr.editor_open {
        return UiAction::None;
    }

    let mut action = UiAction::None;
    let mut open = ui_mgr.editor_open;

    Window::new("Fractal Editor (F2)")
        .open(&mut open)
        .default_width(320.0)
        .resizable(true)
        .show(ui.ctx(), |ui| {
            ui.label(format!(
                "Fase {}: {}",
                scene.cur_level + 1,
                scene.level_copy.name
            ));
            ui.text_edit_singleline(&mut scene.level_copy.name);

            ui.separator();
            ui.strong("Parâmetros do Fractal");
            let p = &mut scene.level_copy.params;
            let mut touched = false;
            touched |= ui
                .add(Slider::new(&mut p.scale, 1.1..=2.8).text("Scale"))
                .changed();
            touched |= ui
                .add(Slider::new(&mut p.angle1, -10.0..=10.0).text("Angle 1"))
                .changed();
            touched |= ui
                .add(Slider::new(&mut p.angle2, -10.0..=10.0).text("Angle 2"))
                .changed();

            ui.horizontal(|ui| {
                ui.label("Shift:");
                touched |= ui
                    .add(DragValue::new(&mut p.shift[0]).speed(0.01))
                    .changed();
                touched |= ui
                    .add(DragValue::new(&mut p.shift[1]).speed(0.01))
                    .changed();
                touched |= ui
                    .add(DragValue::new(&mut p.shift[2]).speed(0.01))
                    .changed();
            });

            ui.horizontal(|ui| {
                ui.label("Color:");
                touched |= ui
                    .add(DragValue::new(&mut p.color[0]).speed(0.01))
                    .changed();
                touched |= ui
                    .add(DragValue::new(&mut p.color[1]).speed(0.01))
                    .changed();
                touched |= ui
                    .add(DragValue::new(&mut p.color[2]).speed(0.01))
                    .changed();
            });

            if touched {
                scene.apply_level_params();
            }

            ui.separator();
            ui.strong("Animação & Física");
            ui.add(
                DragValue::new(&mut scene.level_copy.anim_1)
                    .speed(0.002)
                    .prefix("Anim1: "),
            );
            ui.add(
                DragValue::new(&mut scene.level_copy.anim_2)
                    .speed(0.002)
                    .prefix("Anim2: "),
            );
            ui.add(
                DragValue::new(&mut scene.level_copy.anim_3)
                    .speed(0.002)
                    .prefix("Anim3: "),
            );
            ui.add(Slider::new(&mut scene.level_copy.marble_rad, 0.003..=0.1).text("Marble Rad"));
            ui.add(
                DragValue::new(&mut scene.level_copy.kill_y)
                    .speed(0.1)
                    .prefix("Kill Y: "),
            );
            ui.checkbox(&mut scene.level_copy.planet, "Planet Gravity");

            let de = fractal_de(scene.marble.pos, &scene.frac_params_smooth);
            ui.label(format!("DE(marble): {de:.5}"));

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Set Start = Pos Atual").clicked() {
                    let pos = if scene.cheats.free_camera {
                        scene.cam.pos_smooth
                    } else {
                        scene.marble.pos
                    };
                    scene.level_copy.start_pos = pos.to_array();
                    scene.level_copy.start_look_x = scene.cam.look_x;
                    scene.marble.pos = pos;
                    scene.marble.rad = scene.level_copy.marble_rad;
                }
                if ui.button("Set Flag = Pos Atual").clicked() {
                    let pos = if scene.cheats.free_camera {
                        scene.cam.pos_smooth
                    } else {
                        scene.marble.pos
                    };
                    scene.level_copy.end_pos = pos.to_array();
                    scene.flag_pos = pos;
                }
            });

            ui.horizontal(|ui| {
                if ui.button("Salvar Fase no levels.ron").clicked() {
                    action = UiAction::SaveLevels;
                }
                if ui.button("Salvar como Nova Fase").clicked() {
                    action = UiAction::AddCurrentAsNewLevel;
                }
            });

            if let Some((msg, until)) = &ui_mgr.status_msg
                && now_sec < *until
            {
                ui.colored_label(egui::Color32::GREEN, msg);
            }
        });

    ui_mgr.editor_open = open;
    action
}
