use clap::{Parser, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EffectType {
    None,
    Glitch,
    Blur,
    Pixelate,
    Reveal,
    Shake,
    Collapse,
}

#[derive(Debug, Parser)]
#[command(
    name = "setwall",
    version,
    about = "A fast, GPU-accelerated animated wallpaper picker for macOS and Linux"
)]
pub struct Cli {
    /// Directory containing wallpapers (defaults to ~/Pictures/Wallpaper)
    pub path: Option<PathBuf>,

    /// Print only the filename to stdout instead of the full path
    #[arg(long)]
    pub filename: bool,

    /// Print selected path only without applying the wallpaper
    #[arg(long)]
    pub print_only: bool,

    /// Exit immediately after applying a wallpaper
    #[arg(long)]
    pub exit_on_apply: bool,

    /// Pick and apply a random wallpaper headlessly without opening a window
    #[arg(long)]
    pub random: bool,

    /// Enable/disable background slideshow interval in minutes (0 = disable)
    #[arg(long)]
    pub slideshow: Option<u32>,

    /// Initial window width in pixels
    #[arg(long)]
    pub width: Option<u32>,

    /// Initial window height in pixels
    #[arg(long)]
    pub height: Option<u32>,

    /// Minimum image width to include
    #[arg(long = "min-width", alias = "min_width")]
    pub min_width: Option<u32>,

    /// Minimum image height to include
    #[arg(long = "min-height", alias = "min_height")]
    pub min_height: Option<u32>,

    /// Override startup shader effect
    #[arg(long)]
    pub startup_effect: Option<EffectType>,

    /// Override keypress shader effect
    #[arg(long)]
    pub keypress_effect: Option<EffectType>,

    /// Override exit shader effect
    #[arg(long)]
    pub exit_effect: Option<EffectType>,
}
