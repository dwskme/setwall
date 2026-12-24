use crate::cli::{Cli, EffectType};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: ThemeConfig,
    pub settings: SettingsConfig,
    pub effects: EffectsConfig,
    pub theme_sync: ThemeSyncConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub bg: [u8; 4],
    pub idle: [u8; 4],
    pub hover: [u8; 4],
    pub border: [u8; 4],
    pub ripple: [u8; 4],
    pub overlay: [u8; 4],
    pub text: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperFit {
    #[default]
    Fill,
    Fit,
    Stretch,
    Center,
}

impl WallpaperFit {
    pub fn next(self) -> Self {
        match self {
            Self::Fill => Self::Fit,
            Self::Fit => Self::Stretch,
            Self::Stretch => Self::Center,
            Self::Center => Self::Fill,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fill => "FILL (CROP)",
            Self::Fit => "FIT",
            Self::Stretch => "STRETCH",
            Self::Center => "CENTER",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsConfig {
    pub width: u32,
    pub height: u32,
    pub max_wallpapers: usize,
    pub min_width: u32,
    pub min_height: u32,
    pub filter_small_images: bool,
    pub deduplicate: bool,
    pub base_thumb_size: u32,
    pub base_padding: f32,
    pub border_thickness_bloom: f32,
    pub max_threads: usize,
    pub anim_speed: f32,
    pub max_cached_textures: usize,
    pub transparent: bool,
    pub bg_opacity: f32,
    pub exit_on_apply: bool,
    pub confirm_delete: bool,
    pub fit_mode: WallpaperFit,
    pub slideshow_minutes: u32,
    pub default_dir: Option<PathBuf>,
    pub favorites: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectsConfig {
    pub startup_effect: EffectType,
    pub keypress_effect: EffectType,
    pub exit_effect: EffectType,
    pub bloom: bool,
    pub particles: bool,
    pub vignette: f32,
    pub grain: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeSyncConfig {
    /// Enable automatic color palette / theme syncing on wallpaper apply
    pub enabled: bool,
    /// Backend: "auto", "builtin", "wallust", "matugen", "pywal", or "custom"
    pub backend: String,
    /// Optional custom command template when backend = "custom" (use {path} placeholder)
    pub custom_command: Option<String>,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        // Catppuccin Mocha-inspired palette
        Self {
            bg: [10, 10, 15, 255],
            idle: [30, 30, 46, 255],
            hover: [49, 50, 68, 255],
            border: [203, 166, 247, 255],
            ripple: [245, 194, 231, 255],
            overlay: [10, 10, 15, 210],
            text: [202, 212, 241, 255],
        }
    }
}

impl Default for SettingsConfig {
    fn default() -> Self {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        Self {
            width: 1280,
            height: 720,
            max_wallpapers: 10_000,
            min_width: 1280,
            min_height: 720,
            filter_small_images: true,
            deduplicate: true,
            base_thumb_size: 200,
            base_padding: 16.0,
            border_thickness_bloom: 3.0,
            max_threads: (cores / 2).clamp(1, 16),
            anim_speed: 18.0,
            max_cached_textures: 256,
            transparent: true,
            bg_opacity: 0.0,
            exit_on_apply: false,
            confirm_delete: true,
            fit_mode: WallpaperFit::Fill,
            slideshow_minutes: 0,
            default_dir: None,
            favorites: Vec::new(),
        }
    }
}

impl Default for EffectsConfig {
    fn default() -> Self {
        Self {
            startup_effect: EffectType::None,
            keypress_effect: EffectType::None,
            exit_effect: EffectType::None,
            bloom: false,
            particles: false,
            vignette: 0.0,
            grain: 0.0,
        }
    }
}

impl Default for ThemeSyncConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            backend: "auto".to_string(),
            custom_command: None,
        }
    }
}

impl Config {
    pub fn config_dir() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".config")
            .join("setwall")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }

    pub fn legacy_config_path() -> PathBuf {
        Self::config_dir().join("setwall.conf")
    }

    pub fn cache_dir() -> PathBuf {
        dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("setwall")
            .join("thumbs")
    }

    pub fn load_or_create() -> Self {
        let dir = Self::config_dir();
        let _ = fs::create_dir_all(&dir);

        let toml_path = Self::config_path();
        if toml_path.exists() {
            match fs::read_to_string(&toml_path) {
                Ok(content) => match toml::from_str::<Config>(&content) {
                    Ok(mut cfg) => {
                        cfg.clamp();
                        return cfg;
                    }
                    Err(err) => {
                        eprintln!(
                            "[WARN] Failed to parse {}: {err}. Using defaults.",
                            toml_path.display()
                        );
                    }
                },
                Err(err) => {
                    eprintln!("[WARN] Failed to read {}: {err}", toml_path.display());
                }
            }
            return Self::default();
        }

        // Graceful fallback: import legacy ~/.config/setwall/setwall.conf if present
        let mut cfg = Self::default();
        let legacy = Self::legacy_config_path();
        if legacy.exists() {
            cfg.apply_legacy_conf(&legacy);
        }

        // Auto-generate documented config.toml for fresh users
        if let Ok(serialized) = toml::to_string_pretty(&cfg) {
            let header = "# Setwall Configuration (auto-generated)\n# Edit freely — restart setwall to apply changes.\n\n";
            let _ = fs::write(&toml_path, format!("{header}{serialized}"));
        }

        cfg.clamp();
        cfg
    }

    pub fn save(&self) {
        let dir = Self::config_dir();
        let _ = fs::create_dir_all(&dir);
        let toml_path = Self::config_path();
        if let Ok(serialized) = toml::to_string_pretty(self) {
            let header = "# Setwall Configuration (auto-generated)\n# Edit freely or change settings from the Setwall menu bar.\n\n";
            let _ = fs::write(&toml_path, format!("{header}{serialized}"));
        }
    }

    pub fn apply_cli(&mut self, cli: &Cli) {
        if let Some(w) = cli.width {
            self.settings.width = w;
        }
        if let Some(h) = cli.height {
            self.settings.height = h;
        }
        if let Some(mw) = cli.min_width {
            self.settings.min_width = mw;
        }
        if let Some(mh) = cli.min_height {
            self.settings.min_height = mh;
        }
        if cli.exit_on_apply {
            self.settings.exit_on_apply = true;
        }
        if let Some(e) = cli.startup_effect {
            self.effects.startup_effect = e;
        }
        if let Some(e) = cli.keypress_effect {
            self.effects.keypress_effect = e;
        }
        if let Some(e) = cli.exit_effect {
            self.effects.exit_effect = e;
        }
        self.clamp();
    }

    pub fn resolve_wallpaper_dir(&self, cli: &Cli) -> PathBuf {
        if let Some(p) = &cli.path {
            return p.clone();
        }
        if let Some(p) = &self.settings.default_dir {
            return p.clone();
        }
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Pictures")
            .join("Wallpaper")
    }

    fn clamp(&mut self) {
        self.settings.width = self.settings.width.max(320);
        self.settings.height = self.settings.height.max(240);
        self.settings.base_thumb_size = self.settings.base_thumb_size.clamp(48, 512);
        self.settings.base_padding = self.settings.base_padding.clamp(0.0, 64.0);
        self.settings.max_wallpapers = self.settings.max_wallpapers.clamp(1, 200_000);
        self.settings.max_threads = self.settings.max_threads.clamp(1, 32);
        self.settings.anim_speed = self.settings.anim_speed.clamp(1.0, 100.0);
        self.settings.max_cached_textures = self.settings.max_cached_textures.clamp(32, 2048);
        self.settings.bg_opacity = self.settings.bg_opacity.clamp(0.0, 1.0);
    }

    fn apply_legacy_conf(&mut self, path: &Path) {
        let Ok(content) = fs::read_to_string(path) else {
            return;
        };
        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty()
                || line.starts_with('#')
                || line.starts_with(';')
                || line.starts_with('[')
            {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();
            match key {
                "width" => {
                    if let Ok(n) = val.parse() {
                        self.settings.width = n;
                    }
                }
                "height" => {
                    if let Ok(n) = val.parse() {
                        self.settings.height = n;
                    }
                }
                "max_wallpapers" => {
                    if let Ok(n) = val.parse() {
                        self.settings.max_wallpapers = n;
                    }
                }
                "min_width" => {
                    if let Ok(n) = val.parse() {
                        self.settings.min_width = n;
                    }
                }
                "min_height" => {
                    if let Ok(n) = val.parse() {
                        self.settings.min_height = n;
                    }
                }
                "base_thumb_size" => {
                    if let Ok(n) = val.parse() {
                        self.settings.base_thumb_size = n;
                    }
                }
                "base_padding" => {
                    if let Ok(n) = val.parse() {
                        self.settings.base_padding = n;
                    }
                }
                "anim_speed" => {
                    if let Ok(n) = val.parse() {
                        self.settings.anim_speed = n;
                    }
                }
                _ => {}
            }
        }
    }
}

pub fn rgba_to_linear_f32(c: [u8; 4]) -> [f32; 4] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_roundtrips_toml() {
        let cfg = Config::default();
        let s = toml::to_string_pretty(&cfg).expect("serialize");
        let parsed: Config = toml::from_str(&s).expect("deserialize");
        assert_eq!(parsed.settings.width, 1280);
        assert_eq!(parsed.settings.height, 720);
        assert!(!parsed.theme_sync.enabled);
    }
}
