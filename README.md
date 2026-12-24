<p align="center">
  <h1>Setwall</h1>
  <p><strong>A fast, borderless, GPU-accelerated wallpaper picker app for macOS (Metal) and Linux (Vulkan).</strong></p>
</p>

<p align="center">
  <a href="https://github.com/dwskme/setwall/actions/workflows/ci.yml"><img src="https://github.com/dwskme/setwall/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/dwskme/setwall/releases"><img src="https://img.shields.io/github/v/release/dwskme/setwall?color=cba6f7" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-89b4fa" alt="MIT License"></a>
</p>

<p align="center">
  <img src="https://github.com/user-attachments/assets/29eb2060-3b3b-4bd1-b871-034a5493cec5" alt="Preview of Setwall" width="560">
</p>

> Built in **Rust + `wgpu`** — inspired by [danihek/hellpaper](https://github.com/danihek/hellpaper) and the `r/unixporn` ecosystem.

---

## Why Setwall?

- **Native Desktop App**: Launches directly from **Spotlight / Raycast / Applications** (`Setwall.app` on macOS) or your Linux app launcher (`setwall.desktop`) with zero terminal window — and still works as a scriptable CLI.
- **Borderless & Floating**: No titlebar or window chrome. Wallpapers float directly over your desktop (drag the top edge to move; press `B` for a subtle tint).
- **Zero-CLI Management**: Auto-hide top glass dock (hover top edge or press `Tab`/`M`) with native OS pickers for **+ Add Pictures**, **Choose Folder**, **Rescan**, **Layouts**, and a dedicated **Settings Menu (`,`)** — plus **Drag & Drop** for images or folders.
- **Fast & Smart Indexing**:
  - Persistent raw-RGBA `blake3` disk thumbnail cache (`<0.1ms` warm load).
  - Viewport-prioritized SIMD decoding (`fast_image_resize`) with bounded GPU LRU cache and idle-aware redraws (0% GPU when still).
  - Automatic **duplicate exclusion** and header-only **small/icon filtering** (`<1280×720` skipped before decoding).
- **4 Animated Layouts & Vim Controls**: Smooth spring transitions across **Grid** (`1`), **H-River** (`2`), **V-River** (`3`), and **Wave** (`4`), full horizontal + vertical trackpad scrolling, `hjkl` navigation, `/` live search, `F` favorites, `S` random shuffle, and `?` help overlay.
- **Live Wallpapers**: Drop `.mp4`, `.webm`, or `.mov` videos right into your wallpaper folder — thumbnails are auto-extracted via `ffmpeg` and played smoothly via a native desktop-level `AVPlayer` helper on macOS (`setwall-live`) or `mpvpaper` on Linux.
- **Zero-RAM Slideshow**: Toggle `SLIDESHOW: OFF / 15M / 30M / 60M` in the Settings menu (`,`) or run `setwall --slideshow 30` — installs a native macOS `launchd` / Linux `systemd --user` timer (`0 MB` RAM between switches).
- **Opt-In Theme Sync**: Async integration with `hellwal`, `wallust`, `matugen`, `pywal`, custom commands, or a fast built-in palette extractor.

---

## Install

### Download Release (macOS & Linux)

Grab the latest tarball from **[GitHub Releases](https://github.com/dwskme/setwall/releases)**:
- **macOS (Apple Silicon / Intel)**: Extract and drag `Setwall.app` into `/Applications`.
- **Linux (`x86_64`)**: Copy `setwall` to `~/.local/bin/` and `setwall.desktop` to `~/.local/share/applications/`.

### Homebrew (macOS & Linux)

```bash
brew tap dwskme/tap
brew install setwall
```

### Build from Source

```bash
git clone https://github.com/dwskme/setwall.git
cd setwall
cargo build --release

# macOS: build & install Setwall.app to /Applications
./packaging/macos/bundle.sh target/release/setwall /Applications

# Linux: install desktop entry
install -Dm644 packaging/linux/setwall.desktop ~/.local/share/applications/setwall.desktop
```

---

## Controls & Shortcuts

| Key / Gesture | Action |
| --- | --- |
| `h` `j` `k` `l` / **Arrows** | Navigate & scroll |
| **Trackpad / Wheel** | Smooth vertical & horizontal scrolling |
| `Ctrl` / `Cmd` + **Scroll** | Zoom thumbnail scale |
| `1` `2` `3` `4` | Switch layout (Grid / H-River / V-River / Wave) |
| `/` | Live search by filename |
| `Enter` / **Left Click** | Apply wallpaper (also prints path to `stdout`) |
| `Shift` / **Right Click** | Full-screen preview |
| `S` | Apply a random wallpaper |
| `F` / `Shift+F` | Star/unstar favorite / filter favorites only |
| **Drag Top Edge** | Move the borderless window |
| `A` / `O` / `R` | Add images / Choose folder / Rescan |
| **Drag & Drop** | Drop images to import or drop a folder to switch |
| `,` | Open floating **Settings** menu (Slideshow, Deduplicate, Small Filter, Theme Sync, Effects) |
| `?` | Open floating **Help** overlay |
| `Tab` / `M` | Pin or hide top dock |
| `q` / `Esc` | Close overlay or quit |

---

## Configuration

Auto-generated at `~/.config/setwall/config.toml` (and editable directly from the in-app **Settings** menu via `,`):

```toml
[settings]
width = 1280
height = 720
min_width = 1280
min_height = 720
filter_small_images = true
deduplicate = true
transparent = true
bg_opacity = 0.0
exit_on_apply = false

[effects]
startup_effect = "none"
keypress_effect = "none"
exit_effect = "none"
bloom = false
particles = false
vignette = 0.0
grain = 0.0

[theme_sync]
enabled = false
backend = "auto" # auto | hellwal | wallust | matugen | pywal | builtin | custom
```

---

## License

MIT License — inspired by [danihek/hellpaper](https://github.com/danihek/hellpaper) (Copyright (c) 2025 danihek). See [LICENSE](LICENSE).
