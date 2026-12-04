use super::config_dir;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GraphicsApi {
    #[default]
    Auto,
    Vulkan,
    Dx12,
    OpenGl,
}

impl GraphicsApi {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Vulkan => "Vulkan",
            Self::Dx12 => "DX12",
            Self::OpenGl => "OpenGL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MarbleType {
    #[default]
    Glass,
    Rubber,
}

impl MarbleType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Glass => "Vidro Clássico",
            Self::Rubber => "Borracha Amortecida",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Áudio
    pub mute: bool,
    pub music_volume: f32,
    pub sfx_volume: f32,

    // Controles
    pub mouse_sensitivity: f32,
    pub invert_y: bool,
    pub gamepad_sensitivity: f32,

    // Vídeo e GPU
    pub graphics_api: GraphicsApi,
    pub fullscreen: bool,
    pub vsync: bool,
    pub render_scale: f32,
    pub aa_samples: u32,
    pub max_marches: u32,
    pub checkerboard_mode: bool,
    pub show_fps: bool,

    // Extras gerais
    pub enable_ghost: bool,
    pub marble_type: MarbleType,

    // Modo Bolinha Customizável
    pub custom_marble_mode: bool,
    pub can_jump: bool,
    pub jump_force: f32,
    pub marble_torque: f32,
    pub thruster_enabled: bool,
    pub thruster_power: f32,
    pub thruster_infinite: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mute: false,
            music_volume: 0.75,
            sfx_volume: 0.85,
            mouse_sensitivity: 1.0,
            invert_y: false,
            gamepad_sensitivity: 1.0,
            graphics_api: GraphicsApi::Auto,
            fullscreen: false,
            vsync: true,
            render_scale: 1.0,
            aa_samples: 1,
            max_marches: 1000,
            checkerboard_mode: false,
            show_fps: true,
            enable_ghost: true,
            marble_type: MarbleType::Glass,
            custom_marble_mode: false,
            can_jump: true,
            jump_force: 1.0,
            marble_torque: 1.0,
            thruster_enabled: true,
            thruster_power: 1.15,
            thruster_infinite: false,
        }
    }
}

impl Settings {
    pub fn file_path() -> PathBuf {
        config_dir().join("settings.ron")
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        match fs::read_to_string(&path) {
            Ok(content) => match ron::from_str(&content) {
                Ok(s) => s,
                Err(e) => {
                    log::warn!("Falha ao ler settings.ron ({e}), usando padrão.");
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let path = Self::file_path();
        let pretty = ron::ser::PrettyConfig::default();
        match ron::ser::to_string_pretty(self, pretty) {
            Ok(text) => {
                if let Err(e) = fs::write(&path, text) {
                    log::error!("Erro ao salvar settings.ron: {e}");
                }
            }
            Err(e) => log::error!("Erro ao serializar settings: {e}"),
        }
    }

    pub fn effective_music_volume(&self, paused: bool) -> f32 {
        if self.mute {
            0.0
        } else if paused {
            self.music_volume * 0.25
        } else {
            self.music_volume
        }
    }

    pub fn effective_sfx_volume(&self) -> f32 {
        if self.mute { 0.0 } else { self.sfx_volume }
    }
}