use super::data_dir;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// Um frame amostrado do Ghost Replay (posição + raio da bolinha)
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct GhostSample {
    pub pos: [f32; 3],
    pub rad: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GhostReplay {
    pub level: usize,
    pub total_ticks: u32,
    pub samples: Vec<GhostSample>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Scores {
    /// Mapa: índice da fase -> menor tempo em ticks de 60Hz
    pub best_ticks: BTreeMap<usize, u32>,
}

impl Scores {
    pub fn file_path() -> PathBuf {
        data_dir().join("scores.ron")
    }

    pub fn ghost_path(level: usize) -> PathBuf {
        data_dir()
            .join("ghosts")
            .join(format!("level_{level:02}.ron"))
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        match fs::read_to_string(&path) {
            Ok(content) => ron::from_str(&content).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let path = Self::file_path();
        let pretty = ron::ser::PrettyConfig::default();
        if let Ok(text) = ron::ser::to_string_pretty(self, pretty)
            && let Err(e) = fs::write(&path, text)
        {
            log::error!("Erro ao salvar scores.ron: {e}");
        }
    }

    pub fn has_unlocked(&self, level: usize) -> bool {
        level == 0 || self.best_ticks.contains_key(&(level - 1))
    }

    pub fn has_completed(&self, level: usize) -> bool {
        self.best_ticks.contains_key(&level)
    }

    pub fn get(&self, level: usize) -> Option<u32> {
        self.best_ticks.get(&level).copied()
    }

    pub fn start_level(&self, total_levels: usize) -> usize {
        for i in 0..total_levels {
            if !self.has_completed(i) {
                return i;
            }
        }
        0
    }

    /// Atualiza o recorde se o novo tempo for menor. Retorna true se bateu recorde.
    pub fn update(&mut self, level: usize, ticks: u32) -> bool {
        match self.best_ticks.get(&level).copied() {
            Some(best) if ticks >= best => false,
            _ => {
                self.best_ticks.insert(level, ticks);
                true
            }
        }
    }

    pub fn save_ghost(replay: &GhostReplay) {
        let path = Self::ghost_path(replay.level);
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(text) = ron::to_string(replay)
            && let Err(e) = fs::write(&path, text)
        {
            log::warn!("Erro ao salvar ghost da fase {}: {e}", replay.level);
        }
    }

    pub fn load_ghost(level: usize) -> Option<GhostReplay> {
        let path = Self::ghost_path(level);
        let content = fs::read_to_string(path).ok()?;
        ron::from_str(&content).ok()
    }

    /// Formata ticks de 60Hz no padrão MM:SS:FF do Marble Marcher original
    pub fn format_ticks(ticks: u32) -> String {
        let clamped = ticks.min(59 * (60 * 60 + 60 + 1));
        let frames = clamped % 60;
        let secs = (clamped / 60) % 60;
        let mins = clamped / (60 * 60);
        format!("{mins:02}:{secs:02}:{frames:02}")
    }
}
