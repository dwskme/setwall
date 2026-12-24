use crate::config::WallpaperFit;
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
pub fn apply_wallpaper_sync(path: &std::path::Path, mode: ApplyMode, fit: WallpaperFit) {
    #[cfg(target_os = "macos")]
    apply_macos(path, mode, fit);

    #[cfg(target_os = "linux")]
    {
        let _ = mode;
        apply_linux(path, fit);
    }

    #[cfg(target_os = "windows")]
    {
        let _ = mode;
        apply_windows(path, fit);
    }
}

/// Applies the wallpaper asynchronously on a background thread so the UI never stalls.
pub fn apply_wallpaper_async(path: PathBuf, mode: ApplyMode, fit: WallpaperFit) {
    std::thread::spawn(move || apply_wallpaper_sync(&path, mode, fit));
}

/// Moves a file to the OS Trash (macOS Finder Trash / Linux `gio trash`), falling back to remove_file.
pub fn trash_file(path: &std::path::Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        let script = "on run argv\n\
                      tell application \"Finder\" to delete POSIX file (item 1 of argv)\n\
                      end run";
        if let Ok(s) = Command::new("osascript")
            .args(["-e", script])
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            && s.success()
        {
            return true;
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(s) = Command::new("gio")
            .arg("trash")
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            && s.success()
        {
            return true;
        }
    }

    #[cfg(target_os = "windows")]
    {
        let p = path.to_string_lossy().replace('\'', "''");
        let ps = format!(
            "Add-Type -AssemblyName Microsoft.VisualBasic; \
             [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile('{p}', 'OnlyErrorDialogs', 'SendToRecycleBin')"
        );
        if let Ok(s) = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            && s.success()
        {
            return true;
        }
    }

    std::fs::remove_file(path).is_ok()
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

    #[cfg(target_os = "windows")]
    {
        if minutes == 0 {
            let _ = Command::new("schtasks")
                .args(["/Delete", "/TN", "SetwallSlideshow", "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            return;
        }
        let mins_str = minutes.to_string();
        let cmd = format!("\"{exe}\" --random");
        let _ = Command::new("schtasks")
            .args([
                "/Create",
                "/SC",
                "MINUTE",
                "/MO",
                &mins_str,
                "/TN",
                "SetwallSlideshow",
                "/TR",
                &cmd,
                "/F",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(target_os = "windows")]
fn apply_windows(path: &std::path::Path, fit: WallpaperFit) {
    let p = path.to_string_lossy().replace('\'', "''");
    let (style, tile) = match fit {
        WallpaperFit::Fill => ("10", "0"),
        WallpaperFit::Fit => ("6", "0"),
        WallpaperFit::Stretch => ("2", "0"),
        WallpaperFit::Center => ("0", "0"),
    };
    let ps = format!(
        "Set-ItemProperty -Path 'HKCU:\\Control Panel\\Desktop' -Name WallpaperStyle -Value '{style}'; \
         Set-ItemProperty -Path 'HKCU:\\Control Panel\\Desktop' -Name TileWallpaper -Value '{tile}'; \
         Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public class W {{ [DllImport(\"user32.dll\", CharSet=CharSet.Unicode)] public static extern int SystemParametersInfo(int uAction, int uParam, string lpvParam, int fuWinIni); }}'; \
         [W]::SystemParametersInfo(20, 0, '{p}', 3)"
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-Command", &ps])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(target_os = "macos")]
fn apply_macos(path: &std::path::Path, mode: ApplyMode, fit: WallpaperFit) {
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

    // Native AppKit NSWorkspace via built-in macOS JXA: supports Fill/Fit/Stretch/Center directly.
    // NSImageScaling: 3 = ProportionallyUpOrDown (Fill/Crop), 0 = ProportionallyDown (Fit),
    // 1 = AxesIndependently (Stretch), 2 = None (Center).
    let (scaling, allow_clip) = match fit {
        WallpaperFit::Fill => ("3", "true"),
        WallpaperFit::Fit => ("0", "false"),
        WallpaperFit::Stretch => ("1", "false"),
        WallpaperFit::Center => ("2", "false"),
    };
    let all_screens = if mode == ApplyMode::AllDesktops {
        "true"
    } else {
        "false"
    };
    let jxa = r#"
ObjC.import('AppKit');
function run(argv) {
  var url = $.NSURL.fileURLWithPath(argv[0]);
  var all = argv[1] === 'true';
  var scaling = parseInt(argv[2], 10);
  var clip = argv[3] === 'true';
  var ws = $.NSWorkspace.sharedWorkspace;
  var opts = $.NSMutableDictionary.dictionary;
  opts.setObjectForKey($(scaling), $.NSWorkspaceDesktopImageScalingKey);
  opts.setObjectForKey($(clip), $.NSWorkspaceDesktopImageAllowClippingKey);
  var screens = all ? $.NSScreen.screens : $.NSArray.arrayWithObject($.NSScreen.mainScreen);
  for (var i = 0; i < screens.count; i++) {
    ws.setDesktopImageURLForScreenOptionsError(url, screens.objectAtIndex(i), opts, null);
  }
}
"#;

    let res = Command::new("osascript")
        .args(["-l", "JavaScript", "-e", jxa])
        .arg(path)
        .arg(all_screens)
        .arg(scaling)
        .arg(allow_clip)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if !matches!(res, Ok(s) if s.success()) {
        eprintln!("[WARN] Failed to apply wallpaper on macOS via NSWorkspace.");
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
fn apply_linux(path: &std::path::Path, fit: WallpaperFit) {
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
        let resize = match fit {
            WallpaperFit::Fill => "crop",
            WallpaperFit::Fit => "fit",
            WallpaperFit::Stretch => "stretch",
            WallpaperFit::Center => "no",
        };
        let _ = Command::new("swww")
            .args(["img", "--resize", resize])
            .arg(path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        return;
    }

    if desktop_lower.contains("gnome") && cmd_exists("gsettings") {
        let uri = format!("file://{}", path.display());
        let opt = match fit {
            WallpaperFit::Fill => "zoom",
            WallpaperFit::Fit => "scaled",
            WallpaperFit::Stretch => "stretched",
            WallpaperFit::Center => "centered",
        };
        let _ = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.background",
                "picture-options",
                opt,
            ])
            .status();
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
        let mode_arg = match fit {
            WallpaperFit::Fill => "fill",
            WallpaperFit::Fit => "fit",
            WallpaperFit::Stretch => "stretch",
            WallpaperFit::Center => "center",
        };
        let _ = Command::new("pkill").args(["-x", "swaybg"]).status();
        let _ = Command::new("swaybg")
            .arg("-i")
            .arg(path)
            .args(["-m", mode_arg])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return;
    }

    if cmd_exists("feh") {
        let flag = match fit {
            WallpaperFit::Fill => "--bg-fill",
            WallpaperFit::Fit => "--bg-max",
            WallpaperFit::Stretch => "--bg-scale",
            WallpaperFit::Center => "--bg-center",
        };
        let _ = Command::new("feh").arg(flag).arg(path).status();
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
