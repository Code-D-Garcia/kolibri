use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::All => "All",
            Self::One => "One",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Linked root folder containing MP3s and playlist subfolders.
    pub root_dir: Option<PathBuf>,
    /// Playback volume in range 0.0..=1.0.
    pub volume: f32,
    /// Shuffle playback enabled.
    pub shuffle: bool,
    /// Repeat mode.
    pub repeat_mode: RepeatMode,
    /// Last selected playlist folder relative to `root_dir`.
    pub last_playlist: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            root_dir: dirs::audio_dir().filter(|p| p.is_dir()),
            volume: 0.8,
            shuffle: false,
            repeat_mode: RepeatMode::Off,
            last_playlist: None,
        }
    }
}

impl AppConfig {
    /// Returns the default configuration file path (`~/.config/kolibri/config.toml`).
    pub fn default_path() -> Option<PathBuf> {
        dirs::config_dir().map(|dir| dir.join("kolibri").join("config.toml"))
    }

    /// Loads configuration from the default path, returning defaults if the file does not exist.
    pub fn load() -> io::Result<Self> {
        match Self::default_path() {
            Some(path) => Self::load_from(&path),
            None => Ok(Self::default()),
        }
    }

    /// Loads configuration from a specific path, returning defaults if the file does not exist.
    pub fn load_from(path: &Path) -> io::Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = fs::read_to_string(path)?;
        let mut cfg: Self = toml::from_str(&content)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        cfg.volume = cfg.volume.clamp(0.0, 1.0);
        Ok(cfg)
    }

    /// Saves configuration to the default path.
    pub fn save(&self) -> io::Result<()> {
        let Some(path) = Self::default_path() else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Could not determine user config directory",
            ));
        };
        self.save_to(&path)
    }

    /// Saves configuration to a specific path, creating parent directories if needed.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let serialized = toml::to_string_pretty(self)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        fs::write(path, serialized)
    }

    /// Sets and validates the root music directory.
    pub fn set_root_dir(&mut self, path: PathBuf) -> io::Result<()> {
        if !path.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Directory does not exist: {}", path.display()),
            ));
        }
        let canonical = fs::canonicalize(&path).unwrap_or(path);
        self.root_dir = Some(canonical);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("kolibri_test_{name}_{nanos}"))
    }

    #[test]
    fn roundtrip_config_toml() {
        let dir = temp_path("cfg");
        let file = dir.join("config.toml");

        let mut cfg = AppConfig {
            root_dir: Some(PathBuf::from("/tmp/music")),
            volume: 0.65,
            shuffle: true,
            repeat_mode: RepeatMode::All,
            last_playlist: Some("Rock".to_string()),
        };
        cfg.save_to(&file).unwrap();

        let loaded = AppConfig::load_from(&file).unwrap();
        assert_eq!(loaded.root_dir, Some(PathBuf::from("/tmp/music")));
        assert!((loaded.volume - 0.65).abs() < f32::EPSILON);
        assert!(loaded.shuffle);
        assert_eq!(loaded.repeat_mode, RepeatMode::All);
        assert_eq!(loaded.last_playlist.as_deref(), Some("Rock"));

        cfg.volume = 1.5;
        cfg.save_to(&file).unwrap();
        let clamped = AppConfig::load_from(&file).unwrap();
        assert!((clamped.volume - 1.0).abs() < f32::EPSILON);

        let _ = fs::remove_dir_all(dir);
    }
}
