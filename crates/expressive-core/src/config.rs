use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Clean typed configuration for Expressive Shell v2 (`~/.config/expressive-shell/config.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellConfig {
    pub appearance: AppearanceConfig,
    pub motion: MotionConfig,
    pub media: MediaConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    pub dark_mode: bool,
    pub use_24h_clock: bool,
    pub font_sans: String,
    pub font_mono: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MotionConfig {
    /// Damping ratio for M3E morph springs (< 1.0 gives expressive overshoot).
    pub morph_damping_ratio: f64,
    /// Stiffness for M3E morph springs.
    pub morph_stiffness: f64,
    /// Damping ratio for shade pop-in springs.
    pub pop_damping_ratio: f64,
    /// Stiffness for shade pop-in springs.
    pub pop_stiffness: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaConfig {
    pub visualizer_enabled: bool,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            appearance: AppearanceConfig::default(),
            motion: MotionConfig::default(),
            media: MediaConfig::default(),
        }
    }
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            use_24h_clock: false,
            font_sans: "Poppins".to_string(),
            font_mono: "JetBrainsMono Nerd Font".to_string(),
        }
    }
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self {
            morph_damping_ratio: 0.72,
            morph_stiffness: 420.0,
            pop_damping_ratio: 0.68,
            pop_stiffness: 480.0,
        }
    }
}

impl Default for MediaConfig {
    fn default() -> Self {
        Self {
            visualizer_enabled: true,
        }
    }
}

impl ShellConfig {
    pub fn config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("expressive-shell")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }

    pub fn colors_path() -> PathBuf {
        Self::config_dir().join("colors.json")
    }

    pub fn load_or_default() -> Self {
        let path = Self::config_path();
        match std::fs::read_to_string(&path) {
            Ok(raw) => match toml::from_str(&raw) {
                Ok(cfg) => cfg,
                Err(err) => {
                    tracing::warn!("Failed to parse {}: {err}; using defaults", path.display());
                    Self::default()
                }
            },
            Err(_) => {
                let cfg = Self::default();
                let _ = cfg.save();
                cfg
            }
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let dir = Self::config_dir();
        std::fs::create_dir_all(&dir)?;
        let content = toml::to_string_pretty(self)?;
        std::fs::write(Self::config_path(), content)?;
        Ok(())
    }
}
