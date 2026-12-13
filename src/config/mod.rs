pub mod scores;
pub mod settings;

use std::fs;
use std::path::PathBuf;

pub use scores::Scores;
pub use settings::Settings;

/// Diretório de configuração (~/.config/marble-marcher no Linux, %APPDATA%\MarbleMarcher no Windows)
pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    let dir = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MarbleMarcher");

    #[cfg(not(target_os = "windows"))]
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("marble-marcher");

    let _ = fs::create_dir_all(&dir);
    dir
}

/// Diretório de dados/saves (~/.local/share/marble-marcher no Linux, %LOCALAPPDATA%\MarbleMarcher no Windows)
pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    let dir = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MarbleMarcher");

    #[cfg(not(target_os = "windows"))]
    let dir = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("marble-marcher");

    let _ = fs::create_dir_all(&dir);
    dir
}

/// Resolve o caminho de um arquivo dentro da pasta assets/ do jogo
pub fn asset_path(relative: &str) -> PathBuf {
    let local = PathBuf::from("assets").join(relative);
    if local.exists() {
        return local;
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        for ancestor in parent.ancestors().take(4) {
            let candidate = ancestor.join("assets").join(relative);
            if candidate.exists() {
                return candidate;
            }
        }
    }

    local
}
