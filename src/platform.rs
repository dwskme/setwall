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

/// Applies the wallpaper synchronously (used by headless `--random` slideshow mode).
pub fn apply_wallpaper_sync(path: &std::path::Path, mode: ApplyMode) {
    #[cfg(target_os = "macos")]
    apply_macos(path, mode);

    #[cfg(target_os = "linux")]
    {
        let _ = mode;
        apply_linux(path);
    }
}

/// Applies the wallpaper asynchronously on a background thread so the UI never stalls.
pub fn apply_wallpaper_async(path: PathBuf, mode: ApplyMode) {
    std::thread::spawn(move || apply_wallpaper_sync(&path, mode));
}

/// Installs or removes a zero-RAM OS background timer (macOS LaunchAgent / Linux systemd --user)
/// that runs `setwall --random` every `minutes` minutes. `minutes == 0` disables it.
pub fn sync_slideshow_timer(minutes: u32) {
    let exe = std::env::current_exe()
        .unwrap_or_else(|_| PathBuf::from("setwall"))
        .to_string_lossy()
        .into_owned();

    #[cfg(target_os = "macos")]
    {
        let Some(home) = dirs::home_dir() else { return };
        let agents_dir = home.join("Library/LaunchAgents");
        let plist_path = agents_dir.join("com.dwskme.setwall.slideshow.plist");
        let _ = Command::new("launchctl")
            .args(["unload", "-w"])
            .arg(&plist_path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        if minutes == 0 {
            let _ = std::fs::remove_file(&plist_path);
            return;
        }

        let _ = std::fs::create_dir_all(&agents_dir);
        let secs = minutes * 60;
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.dwskme.setwall.slideshow</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
        <string>--random</string>
    </array>
    <key>StartInterval</key>
    <integer>{secs}</integer>
    <key>RunAtLoad</key>
    <false/>
</dict>
</plist>
"#
        );
        if std::fs::write(&plist_path, plist).is_ok() {
            let _ = Command::new("launchctl")
                .args(["load", "-w"])
                .arg(&plist_path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }

    #[cfg(target_os = "linux")]
    {
        let Some(cfg_dir) = dirs::config_dir() else {
            return;
        };
        let unit_dir = cfg_dir.join("systemd/user");
        let service = unit_dir.join("setwall-slideshow.service");
        let timer = unit_dir.join("setwall-slideshow.timer");

        if minutes == 0 {
            let _ = Command::new("systemctl")
                .args(["--user", "disable", "--now", "setwall-slideshow.timer"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            let _ = std::fs::remove_file(&service);
            let _ = std::fs::remove_file(&timer);
            return;
        }

        let _ = std::fs::create_dir_all(&unit_dir);
        let svc_txt = format!(
            "[Unit]\nDescription=Setwall random wallpaper\n\n[Service]\nType=oneshot\nExecStart={exe} --random\n"
        );
        let tmr_txt = format!(
            "[Unit]\nDescription=Setwall slideshow timer\n\n[Timer]\nOnBootSec=2min\nOnUnitActiveSec={minutes}min\n\n[Install]\nWantedBy=timers.target\n"
        );
        if std::fs::write(&service, svc_txt).is_ok() && std::fs::write(&timer, tmr_txt).is_ok() {
            let _ = Command::new("systemctl")
                .args(["--user", "daemon-reload"])
                .status();
            let _ = Command::new("systemctl")
                .args(["--user", "enable", "--now", "setwall-slideshow.timer"])
                .status();
        }
    }
}

#[cfg(target_os = "macos")]
fn apply_macos(path: &std::path::Path, mode: ApplyMode) {
    // Always stop any running live-wallpaper helper first
    let _ = Command::new("pkill")
        .args(["-x", "setwall-live"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if crate::scanner::is_video_file(path) {
        let sibling = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("setwall-live")));
        let bin = sibling
            .filter(|p| p.exists())
            .unwrap_or_else(|| PathBuf::from("setwall-live"));
        if Command::new(bin)
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_err()
        {
            eprintln!("[WARN] Failed to launch setwall-live helper for video wallpaper.");
        }
        return;
    }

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
    let _ = Command::new("pkill")
        .args(["-x", "mpvpaper"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if crate::scanner::is_video_file(path) {
        if cmd_exists("mpvpaper") {
            let _ = Command::new("mpvpaper")
                .args(["-o", "no-audio loop", "*"])
                .arg(path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            return;
        }
        eprintln!("[WARN] Install mpvpaper for live video wallpapers on Linux.");
        return;
    }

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
