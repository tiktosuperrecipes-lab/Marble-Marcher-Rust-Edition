pub mod editor;
pub mod hud;
pub mod menus;

use crate::config::asset_path;
use egui::{
    Align2, Color32, ColorImage, Context, FontData, FontDefinitions, FontFamily, FontId, Id,
    Painter, Pos2, TextureHandle, TextureOptions, Ui, Vec2, ViewportId,
};
use std::sync::Arc;
use winit::window::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppScreen {
    MainMenu,
    Playing,
    Paused,
    ScreenSaver,
    Controls,
    Levels,
    Settings,
    Credits,
    Midpoint,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UiAction {
    None,
    Play,
    OpenLevels,
    OpenSettings,
    OpenControls,
    OpenScreenSaver,
    Exit,
    BackToMenu,
    StartLevel(usize),
    Resume,
    Restart,
    QuitToMenuOrLevels,
    ToggleFullscreen,
    ToggleVsync,
    SettingsChanged,
    RestartApp,
    SaveLevels,
    AddCurrentAsNewLevel,
}

pub struct UiManager {
    pub state: egui_winit::State,
    pub arrow_tex: Option<TextureHandle>,
    pub level_page: usize,
    pub editor_open: bool,
    pub show_cheats: bool,
    pub api_restart_pending: bool,
    last_hovered_id: Option<Id>,
    pub status_msg: Option<(String, f64)>,
}

impl UiManager {
    pub fn new(window: &Window) -> Self {
        let ctx = Context::default();
        install_fonts(&ctx);
        apply_style(&ctx);

        let arrow_tex = load_arrow_texture(&ctx);
        let state = egui_winit::State::new(
            ctx,
            ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );

        Self {
            state,
            arrow_tex,
            level_page: 0,
            editor_open: false,
            show_cheats: false,
            api_restart_pending: false,
            last_hovered_id: None,
            status_msg: None,
        }
    }

    pub fn ctx(&self) -> &Context {
        self.state.egui_ctx()
    }

    pub fn set_status(&mut self, msg: impl Into<String>, now_sec: f64) {
        self.status_msg = Some((msg.into(), now_sec + 3.0));
    }

    pub fn track_hover(&mut self, id: Id, hovered: bool) -> bool {
        if hovered {
            if self.last_hovered_id != Some(id) {
                self.last_hovered_id = Some(id);
                return true;
            }
        } else if self.last_hovered_id == Some(id) {
            self.last_hovered_id = None;
        }
        false
    }
}

pub fn outlined_text(
    painter: &Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let alpha = color.a();
    let outline = Color32::from_rgba_unmultiplied(0, 0, 0, alpha);
    for dx in [-2.0_f32, 2.0] {
        for dy in [-2.0_f32, 2.0] {
            painter.text(
                pos + Vec2::new(dx, dy),
                align,
                text,
                font.clone(),
                outline,
            );
        }
    }
    painter.text(pos, align, text, font, color);
}

pub fn menu_text_button(
    ui: &mut Ui,
    ui_mgr: &mut UiManager,
    id_salt: &str,
    label: &str,
    font_size: f32,
    hover_sfx: &mut bool,
) -> bool {
    let id = Id::unique(id_salt);
    let font = FontId::proportional(font_size);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let desired = galley.size() + Vec2::new(12.0, 6.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());

    let hovered = resp.hovered();
    if ui_mgr.track_hover(id, hovered) {
        *hover_sfx = true;
    }

    let color = if hovered {
        Color32::from_rgb(255, 64, 64)
    } else {
        Color32::WHITE
    };
    outlined_text(
        ui.painter(),
        rect.left_center() + Vec2::new(4.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        font,
        color,
    );
    resp.clicked()
}

fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    if let Ok(bytes) = std::fs::read(asset_path("Orbitron-Bold.ttf")) {
        fonts
            .font_data
            .insert("orbitron".to_owned(), Arc::new(FontData::from_owned(bytes)));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, "orbitron".to_owned());
        }
    }

    if let Ok(bytes) = std::fs::read(asset_path("Inconsolata-Bold.ttf")) {
        fonts
            .font_data
            .insert("inconsolata".to_owned(), Arc::new(FontData::from_owned(bytes)));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
            fam.insert(0, "inconsolata".to_owned());
        }
    }

    ctx.set_fonts(fonts);
}

fn apply_style(ctx: &Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgba_unmultiplied(12, 14, 22, 220);
    visuals.panel_fill = Color32::from_rgba_unmultiplied(12, 14, 22, 205);
    ctx.set_visuals(visuals);
}

fn load_arrow_texture(ctx: &Context) -> Option<TextureHandle> {
    let img = image::open(asset_path("arrow.png")).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("goal_arrow", color_img, TextureOptions::LINEAR))
}