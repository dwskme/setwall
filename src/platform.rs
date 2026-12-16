use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyMode {
    AllDesktops,
    CurrentSpace,
}

impl ApplyMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::AllDesktops => Self::CurrentSpace,
            Self::CurrentSpace => Self::AllDesktops,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AllDesktops => "All Desktops",
            Self::CurrentSpace => "Current Space",
        }
    }
}

/// Applies the wallpaper asynchronously on a background thread so the UI never stalls.
pub fn apply_wallpaper_async(path: PathBuf, mode: ApplyMode) {
    std::thread::spawn(move || {
        #[cfg(target_os = "macos")]
        apply_macos(&path, mode);

        #[cfg(target_os = "linux")]
        {
            let _ = mode;
            apply_linux(&path);
        }
    });
}

#[cfg(target_os = "macos")]
fn apply_macos(path: &std::path::Path, mode: ApplyMode) {
    // Pass path via argv (`on run argv`) so arbitrary filenames/quotes can never inject code.
    let script = match mode {
        ApplyMode::AllDesktops => {
            "on run argv\n\
             tell application \"System Events\" to set picture of every desktop to POSIX file (item 1 of argv)\n\
             end run"
        }
        ApplyMode::CurrentSpace => {
            "on run argv\n\
             tell application \"System Events\" to set picture of current desktop to POSIX file (item 1 of argv)\n\
             end run"
        }
    };

    let res = Command::new("osascript")
        .arg("-e")
        .arg(script)
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if !matches!(res, Ok(s) if s.success()) {
        eprintln!("[WARN] Failed to apply wallpaper on macOS via osascript.");
    }
}

#[cfg(target_os = "linux")]
fn cmd_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn apply_linux(path: &std::path::Path) {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let desktop_lower = desktop.to_ascii_lowercase();

    if cmd_exists("swww") {
        let _ = Command::new("swww")
            .arg("img")
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        return;
    }

    if desktop_lower.contains("gnome") && cmd_exists("gsettings") {
        let uri = format!("file://{}", path.display());
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.background", "picture-uri", &uri])
            .status();
        let _ = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.background",
                "picture-uri-dark",
                &uri,
            ])
            .status();
        return;
    }

    if desktop_lower.contains("kde") && cmd_exists("plasma-apply-wallpaperimage") {
        let _ = Command::new("plasma-apply-wallpaperimage")
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        return;
    }

    if std::env::var_os("WAYLAND_DISPLAY").is_some() && cmd_exists("swaybg") {
        let _ = Command::new("pkill").args(["-x", "swaybg"]).status();
        let _ = Command::new("swaybg")
            .arg("-i")
            .arg(path)
            .args(["-m", "fill"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return;
    }

    if cmd_exists("feh") {
        let _ = Command::new("feh").arg("--bg-fill").arg(path).status();
        return;
    }

    if cmd_exists("nitrogen") {
        let _ = Command::new("nitrogen")
            .arg("--set-zoom-fill")
            .arg(path)
            .arg("--save")
            .status();
        return;
    }

    eprintln!("[INFO] No Linux wallpaper setter found; printed path to stdout.");
}
