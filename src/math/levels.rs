use super::FractalParams;
use crate::config::{asset_path, data_dir};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Level {
    pub name: String,
    pub params: FractalParams,
    pub marble_rad: f32,
    pub start_look_x: f32,
    pub orbit_dist: f32,
    pub start_pos: [f32; 3],
    pub end_pos: [f32; 3],
    pub kill_y: f32,
    pub planet: bool,
    #[serde(default)]
    pub anim_1: f32,
    #[serde(default)]
    pub anim_2: f32,
    #[serde(default)]
    pub anim_3: f32,
    /// Fase criada no editor: fica fora da campanha (sempre depois das fases oficiais)
    #[serde(default)]
    pub custom: bool,
}

impl Level {
    #[inline]
    pub fn start_vec(&self) -> Vec3 {
        Vec3::from_array(self.start_pos)
    }

    #[inline]
    pub fn end_vec(&self) -> Vec3 {
        Vec3::from_array(self.end_pos)
    }

    /// Fallback de emergência caso assets/levels.ron não exista
    pub fn fallback_level_1() -> Self {
        Self {
            name: "Jump The Crater".to_string(),
            params: FractalParams {
                scale: 1.8,
                angle1: -0.12,
                angle2: 0.5,
                shift: [-2.12, -2.75, 0.49],
                color: [0.42, 0.38, 0.19],
            },
            marble_rad: 0.035,
            start_look_x: -2.0,
            orbit_dist: 3.3,
            start_pos: [-2.95862, 2.68825, -1.11868],
            end_pos: [2.95227, 2.65057, 1.11848],
            kill_y: -4.0,
            planet: false,
            anim_1: 0.0,
            anim_2: 0.0,
            anim_3: 0.0,
            custom: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelSet {
    pub levels: Vec<Level>,
}

impl LevelSet {
    /// Cópia editável das fases, gravada pelo editor fora da pasta assets/
    fn user_path() -> PathBuf {
        data_dir().join("levels.ron")
    }

    /// Carrega as fases do editor (se existirem e forem válidas) ou as oficiais de assets/
    pub fn load() -> Self {
        let user = Self::user_path();
        if let Ok(content) = fs::read_to_string(&user) {
            match ron::from_str::<LevelSet>(&content) {
                Ok(set) if !set.levels.is_empty() => {
                    log::info!(
                        "Carregadas {} fases de {}",
                        set.levels.len(),
                        user.display()
                    );
                    return set;
                }
                Ok(_) => log::warn!("{} vazio; usando assets/levels.ron.", user.display()),
                Err(e) => log::error!("Erro de parse em {}: {e}", user.display()),
            }
        }

        let path = asset_path("levels.ron");
        match fs::read_to_string(&path) {
            Ok(content) => match ron::from_str::<LevelSet>(&content) {
                Ok(set) if !set.levels.is_empty() => {
                    log::info!(
                        "Carregadas {} fases de {}",
                        set.levels.len(),
                        path.display()
                    );
                    set
                }
                Ok(_) => {
                    log::warn!("levels.ron vazio; usando fase fallback.");
                    Self {
                        levels: vec![Level::fallback_level_1()],
                    }
                }
                Err(e) => {
                    log::error!("Erro de parse em {}: {e}", path.display());
                    Self {
                        levels: vec![Level::fallback_level_1()],
                    }
                }
            },
            Err(e) => {
                log::warn!(
                    "Não encontrou {} ({e}); usando fase fallback.",
                    path.display()
                );
                Self {
                    levels: vec![Level::fallback_level_1()],
                }
            }
        }
    }

    /// Salva as fases editadas na pasta de dados do usuário; retorna o caminho gravado
    pub fn save(&self) -> Result<PathBuf, String> {
        let path = Self::user_path();
        let pretty = ron::ser::PrettyConfig::new()
            .depth_limit(4)
            .struct_names(false);
        let text = ron::ser::to_string_pretty(self, pretty)
            .map_err(|e| format!("Erro ao serializar levels.ron: {e}"))?;
        fs::write(&path, text).map_err(|e| format!("Erro ao salvar {}: {e}", path.display()))?;
        Ok(path)
    }

    pub fn len(&self) -> usize {
        self.levels.len()
    }

    /// Quantidade de fases da campanha (exclui as fases custom do editor)
    pub fn campaign_len(&self) -> usize {
        self.levels.iter().take_while(|l| !l.custom).count().max(1)
    }

    pub fn get(&self, idx: usize) -> &Level {
        &self.levels[idx.min(self.levels.len().saturating_sub(1))]
    }
}
