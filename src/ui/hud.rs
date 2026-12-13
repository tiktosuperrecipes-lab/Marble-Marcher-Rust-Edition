use super::{UiManager, outlined_text};
use crate::config::{Scores, Settings};
use crate::game::{CamMode, Scene};
use egui::epaint::Vertex;
use egui::{Align2, Color32, CornerRadius, FontId, Mesh, Pos2, Rect, Shape, Ui, Vec2};
use std::f32::consts::FRAC_PI_2;

pub fn draw_playing_hud(
    ui: &mut Ui,
    ui_mgr: &mut UiManager,
    scene: &Scene,
    settings: &Settings,
    fps: f32,
) {
    let screen = ui.ctx().content_rect();
    let scale = (screen.width() / 1280.0).clamp(0.65, 1.5);
    let painter = ui.painter();

    // Descrição da fase durante Orbit
    if scene.cam_mode == CamMode::Orbit && scene.marble.pos.x < 998.0 {
        outlined_text(
            painter,
            Pos2::new(screen.width() * 0.5, 60.0 * scale),
            Align2::CENTER_CENTER,
            &scene.level_copy.name,
            FontId::proportional(44.0 * scale),
            Color32::WHITE,
        );
    }

    // Seta de direção para a bandeira
    if scene.cam_mode == CamMode::Marble && !scene.cheats.free_camera {
        draw_goal_arrow(ui, ui_mgr, scene, screen.size(), scale);
    }

    // Barra de combustível do propulsor (quando ativado no Modo Custom)
    if scene.cam_mode == CamMode::Marble
        && !scene.cheats.free_camera
        && settings.custom_marble_mode
        && settings.thruster_enabled
    {
        draw_thruster_bar(painter, scene, settings, screen.size(), scale);
    }

    // Contagem 3, 2, 1, GO! e Timer
    if (!scene.cheats.enabled || scene.countdown_ticks().is_some_and(|t| t < 4 * 60))
        && let Some(t) = scene.countdown_ticks()
    {
        draw_timer(painter, t, scene, settings, screen.width(), scale);
    }

    // Tempo acumulado de fullrun
    let mut bottom_left_y = screen.height() - 12.0 * scale;
    if !scene.cheats.enabled && scene.is_fullrun && !scene.cheats.free_camera {
        outlined_text(
            painter,
            Pos2::new(12.0 * scale, bottom_left_y),
            Align2::LEFT_BOTTOM,
            &Scores::format_ticks(scene.sum_time),
            FontId::monospace(28.0 * scale),
            Color32::WHITE,
        );
        bottom_left_y -= 32.0 * scale;
    }

    // Indicador de Modo Custom ativo
    if settings.custom_marble_mode && !scene.cheats.free_camera {
        outlined_text(
            painter,
            Pos2::new(12.0 * scale, bottom_left_y),
            Align2::LEFT_BOTTOM,
            "Custom Marble Mode (No Records)",
            FontId::proportional(20.0 * scale),
            Color32::from_rgb(90, 220, 255),
        );
        bottom_left_y -= 26.0 * scale;
    }

    // Cheats ativos
    if scene.cheats.enabled && !scene.cheats.free_camera {
        outlined_text(
            painter,
            Pos2::new(12.0 * scale, bottom_left_y),
            Align2::LEFT_BOTTOM,
            "Cheats Enabled (F1 help | F2 Editor)",
            FontId::proportional(20.0 * scale),
            Color32::from_rgb(255, 220, 90),
        );
    }

    if ui_mgr.show_cheats {
        let cheats_txt = "[ C ] Color change\n\
                          [ F ] Free camera\n\
                          [ G ] Gravity strength\n\
                          [ H ] Hyperspeed toggle\n\
                          [ I ] Ignore goal\n\
                          [ M ] Motion disable\n\
                          [ P ] Planet toggle\n\
                          [ Z ] Zoom to scale\n\
                          [1-9] Scroll fractal param\n\
                          [ F2 ] Fractal Editor";
        outlined_text(
            painter,
            Pos2::new(screen.width() * 0.5, 160.0 * scale),
            Align2::CENTER_TOP,
            cheats_txt,
            FontId::monospace(22.0 * scale),
            Color32::WHITE,
        );
    }

    // FPS no canto inferior direito
    if settings.show_fps && !scene.cheats.free_camera {
        let fps_int = fps.round() as i32;
        let col = if fps_int < 50 {
            Color32::from_rgb(255, 70, 70)
        } else {
            Color32::WHITE
        };
        outlined_text(
            painter,
            Pos2::new(
                screen.width() - 12.0 * scale,
                screen.height() - 10.0 * scale,
            ),
            Align2::RIGHT_BOTTOM,
            &format!("{fps_int} fps"),
            FontId::monospace(20.0 * scale),
            col,
        );
    }
}

pub fn draw_end_screen(ui: &mut Ui, scene: &Scene, is_midpoint: bool) {
    let screen = ui.ctx().content_rect();
    let scale = (screen.width() / 1280.0).clamp(0.65, 1.5);
    let painter = ui.painter();

    let body = if is_midpoint {
        "You've done well so far.\n\n\
         But this is only the beginning.\n\
         If you need a quick break, take it now.\n\
         The challenge levels are coming up...\n\n\
         Press any key to continue."
    } else {
        "Congratulations, you beat all the levels!\n\n\
         Cheats (F1) and Fractal Editor (F2) unlocked!\n\n\
         Press any key to return to menu."
    };

    outlined_text(
        painter,
        Pos2::new(screen.width() * 0.5, screen.height() * 0.42),
        Align2::CENTER_CENTER,
        body,
        FontId::proportional(34.0 * scale),
        Color32::WHITE,
    );

    if scene.is_fullrun && !scene.cheats.enabled {
        outlined_text(
            painter,
            Pos2::new(screen.width() * 0.5, screen.height() * 0.72),
            Align2::CENTER_CENTER,
            &format!("Run Time: {}", Scores::format_ticks(scene.sum_time)),
            FontId::monospace(44.0 * scale),
            Color32::from_rgb(64, 255, 64),
        );
    }
}

fn draw_thruster_bar(
    painter: &egui::Painter,
    scene: &Scene,
    settings: &Settings,
    screen_size: Vec2,
    scale: f32,
) {
    let w = 220.0 * scale;
    let h = 12.0 * scale;
    let cx = screen_size.x * 0.5;
    let cy = screen_size.y - 34.0 * scale;

    let outer = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(w + 4.0, h + 4.0));
    painter.rect_filled(
        outer,
        CornerRadius::same(4),
        Color32::from_rgba_unmultiplied(0, 0, 0, 180),
    );

    let fuel = scene.marble.thruster_fuel.clamp(0.0, 1.0);
    if fuel > 0.01 {
        let fill_w = w * fuel;
        let fill_rect =
            Rect::from_min_size(Pos2::new(cx - w * 0.5, cy - h * 0.5), Vec2::new(fill_w, h));
        let col = if scene.marble.thruster_active {
            Color32::from_rgb(80, 235, 255)
        } else if fuel < 0.25 {
            Color32::from_rgb(255, 130, 50)
        } else {
            Color32::from_rgb(50, 175, 235)
        };
        painter.rect_filled(fill_rect, CornerRadius::same(3), col);
    }

    let label = if settings.thruster_infinite {
        "THRUSTER [INF]"
    } else {
        "THRUSTER"
    };
    outlined_text(
        painter,
        Pos2::new(cx, cy - h - 4.0 * scale),
        Align2::CENTER_BOTTOM,
        label,
        FontId::monospace(14.0 * scale),
        Color32::WHITE,
    );
}

fn draw_timer(
    painter: &egui::Painter,
    t: u32,
    scene: &Scene,
    settings: &Settings,
    width: f32,
    scale: f32,
) {
    if t < 4 * 60 {
        let label = if t < 3 * 60 {
            format!("{}", 3 - (t / 60))
        } else {
            "GO!".to_string()
        };
        let fpart = ((t % 60) as f32) / 60.0;
        let zoom = 0.8 + fpart * 0.2;
        let alpha = (255.0 * (1.0 - fpart * fpart)).clamp(0.0, 255.0) as u8;
        outlined_text(
            painter,
            Pos2::new(width * 0.5, 76.0 * scale),
            Align2::CENTER_CENTER,
            &label,
            FontId::proportional(110.0 * scale * zoom),
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
        );
    } else {
        let score = t - 3 * 60;
        let is_best = scene.cam_mode == CamMode::Goal
            && !scene.cheats.enabled
            && !settings.custom_marble_mode;
        let col = if is_best {
            Color32::from_rgb(64, 255, 64)
        } else {
            Color32::WHITE
        };
        outlined_text(
            painter,
            Pos2::new(width * 0.5, 24.0 * scale),
            Align2::CENTER_TOP,
            &Scores::format_ticks(score),
            FontId::monospace(48.0 * scale),
            col,
        );
    }
}

fn draw_goal_arrow(ui: &Ui, ui_mgr: &UiManager, scene: &Scene, screen_size: Vec2, scale: f32) {
    let Some(tex) = &ui_mgr.arrow_tex else {
        return;
    };
    let v3 = scene.goal_direction();
    let alpha = (102.0 * ((v3.z - 5.0) / 30.0).clamp(0.0, 1.0)) as u8;
    if alpha == 0 {
        return;
    }

    let x_scale = (250.0 * v3.y + 520.0 * (1.0 - v3.y)) * (screen_size.x / 1280.0);
    let y_scale = 250.0 * (screen_size.y / 720.0);
    let center = Pos2::new(
        screen_size.x * 0.5 + x_scale * v3.x.cos(),
        screen_size.y * 0.5 + y_scale * v3.x.sin(),
    );

    let tex_sz = tex.size_vec2() * (0.1 * scale);
    let half = tex_sz * 0.5;
    let angle = FRAC_PI_2 + v3.x;
    let (sn, cs) = angle.sin_cos();

    let rotate = |lx: f32, ly: f32| -> Pos2 {
        Pos2::new(center.x + lx * cs - ly * sn, center.y + lx * sn + ly * cs)
    };

    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
    let mut mesh = Mesh::with_texture(tex.id());
    mesh.vertices.extend_from_slice(&[
        Vertex {
            pos: rotate(-half.x, -half.y),
            uv: Pos2::new(0.0, 0.0),
            color: tint,
        },
        Vertex {
            pos: rotate(half.x, -half.y),
            uv: Pos2::new(1.0, 0.0),
            color: tint,
        },
        Vertex {
            pos: rotate(half.x, half.y),
            uv: Pos2::new(1.0, 1.0),
            color: tint,
        },
        Vertex {
            pos: rotate(-half.x, half.y),
            uv: Pos2::new(0.0, 1.0),
            color: tint,
        },
    ]);
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    ui.painter().add(Shape::mesh(mesh));
}
