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

/// Qualidade do RTGI (iluminação global por raios traçados no fractal)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GiQuality {
    Off,
    Low,
    #[default]
    Medium,
    High,
}

impl GiQuality {
    pub const ALL: [Self; 4] = [Self::Off, Self::Low, Self::Medium, Self::High];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Low => "Baixo",
            Self::Medium => "Médio",
            Self::High => "Alto",
        }
    }

    /// 0 = desligado; também é o número de iterações do filtro à-trous
    pub fn level(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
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
    pub gi_quality: GiQuality,
    pub gi_strength: f32,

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
            gi_quality: GiQuality::Medium,
            gi_strength: 1.0,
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
            Ok(content) => match ron::from_str::<Self>(&content) {
                Ok(s) => s.sanitized(),
                Err(e) => {
                    log::warn!("Falha ao ler settings.ron ({e}), usando padrão.");
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        }
    }

    /// Limita valores lidos do disco às mesmas faixas aceitas pela UI
    fn sanitized(mut self) -> Self {
        let fix =
            |v: f32, lo: f32, hi: f32, def: f32| if v.is_finite() { v.clamp(lo, hi) } else { def };
        let d = Self::default();
        self.music_volume = fix(self.music_volume, 0.0, 1.0, d.music_volume);
        self.sfx_volume = fix(self.sfx_volume, 0.0, 1.0, d.sfx_volume);
        self.mouse_sensitivity = fix(self.mouse_sensitivity, 0.1, 3.0, d.mouse_sensitivity);
        self.gamepad_sensitivity = fix(self.gamepad_sensitivity, 0.1, 3.0, d.gamepad_sensitivity);
        self.render_scale = fix(self.render_scale, 0.25, 2.0, d.render_scale);
        self.gi_strength = fix(self.gi_strength, 0.0, 2.0, d.gi_strength);
        self.jump_force = fix(self.jump_force, 0.4, 3.0, d.jump_force);
        self.marble_torque = fix(self.marble_torque, 0.4, 4.0, d.marble_torque);
        self.thruster_power = fix(self.thruster_power, 0.3, 2.5, d.thruster_power);
        self.aa_samples = self.aa_samples.clamp(1, 4);
        self.max_marches = self.max_marches.clamp(300, 1500);
        self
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
