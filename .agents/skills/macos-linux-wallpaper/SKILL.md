---
name: macos-linux-wallpaper
description: Platform-specific wallpaper setting, XDG/macOS paths, and async theme/palette integration (pywal, wallust, matugen, built-in palette) for setwall. Use when implementing OS integration, CLI flags, config loading, or theme hooks.
---

# macOS & Linux Wallpaper & Theme Integration

## Platform Scope
- **Supported**: macOS (Apple Silicon & Intel), Linux (Wayland & X11), and Windows (DX12, Win32 `SystemParametersInfoW`, Recycle Bin, Task Scheduler).
- **Safe Deletes**: Always move deleted wallpapers to the OS Trash (`trash_file`: macOS Finder Trash, Linux `gio trash`, Windows Recycle Bin).
- **Fit Modes**: Support `Fill`, `Fit`, `Stretch`, and `Center` across all platforms.

## Wallpaper Application (Always Async — Never Block the UI Thread)
Always dispatch wallpaper-setting and theme hooks on a background thread/task so the UI stays 100% responsive.

### macOS
- Prefer native **AppKit / `NSWorkspace`** (`setDesktopImageURL:forScreen:options:error:`) for instant, flicker-free wallpaper changes without spawning `osascript`.
- Support toggling **All Desktops** vs **Current Space** (`P` key).
- Fallback to `osascript` only if native API fails.

### Linux
Auto-detect the active environment in priority order (unless overridden in `config.toml`):
1. `swww` (`swww img <path>`) — Wayland animated transitions
2. `hyprpaper` (`hyprctl hyprpaper ...`) — Hyprland
3. `swaybg` — wlroots compositors
4. GNOME (`gsettings set org.gnome.desktop.background picture-uri` & `picture-uri-dark`)
5. KDE Plasma (`qdbus` / `plasma-apply-wallpaperimage`)
6. `feh` / `nitrogen` — X11 fallbacks
- Always print the selected path (or `--filename`) to `stdout` and flush, so external scripts/wrappers can also consume it.

## Theme & Color Palette Integration
- Keep theme generation **opt-in / toggleable** in `~/.config/setwall/config.toml` (`[theme_sync] enabled = false` by default, easy one-line toggle).
- Support:
  - `backend = "auto" | "builtin" | "wallust" | "matugen" | "pywal" | "custom"`
  - Run asynchronously after wallpaper selection; log clear status/errors without crashing if an external tool is missing.
  - Never shell-interpolate raw file paths — pass arguments via `std::process::Command::arg(...)` to prevent command injection.

## Config & Cache Paths
- Config: `~/.config/setwall/config.toml` (auto-create with documented defaults on first run; if legacy `~/.config/setwall/setwall.conf` exists and `config.toml` does not, migrate/fallback gracefully).
- Cache: `dirs::cache_dir()/setwall/` (`~/Library/Caches/setwall` on macOS, `~/.cache/setwall` on Linux).
