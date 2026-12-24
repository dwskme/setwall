# Changelog

## v0.6.0
- Added native Windows support: DirectX 12 (`wgpu`), Win32 wallpaper & fit modes, Recycle Bin trash, Task Scheduler slideshow, and `windows-latest` release zip.

## v0.5.0
- Added safe OS Trash delete (`d` with optional "Don't ask again" confirmation).
- Added Quick & Advanced Settings tabs (`,`), Smart Duplicate Cleaner, and Wallpaper Fit Modes (`Fill`/`Fit`/`Stretch`/`Center`).
- Fixed UI label alpha-compositing over panel backgrounds for crisp Help/Settings readability.

## v0.4.0
- Added live video wallpaper support (`.mp4`/`.webm`/`.mov`) via native macOS `setwall-live` (`AVPlayer`) and Linux `mpvpaper`.
- Added zero-RAM background slideshow mode (`launchd` / `systemd --user`) and 500 MB LRU disk cache cap.

## v0.3.0
- Packaged as native macOS `Setwall.app` (with custom `.icns` icon) and Linux `.desktop` entry.
- Added Favorites (`F`/`Shift+F`), Random (`S`), drag-to-move borderless window, duplicate hiding, and header-only `<720p` icon filtering.

## v0.2.0
- Rewrote Setwall in Rust + `wgpu` (Metal/Vulkan) with persistent `blake3` disk thumbnail cache, 4 animated layouts, Vim controls, and opt-in theme sync.
