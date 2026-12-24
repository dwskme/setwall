# Setwall

A fast, borderless, GPU-accelerated wallpaper picker for **macOS** (Metal) and **Linux** (Vulkan), written in Rust + `wgpu`.

Inspired by [danihek/hellpaper](https://github.com/danihek/hellpaper) and the `r/unixporn` ecosystem.

---

## Features

- **Borderless & Transparent**: Floating wallpaper cards directly over your desktop (no OS titlebar chrome; press `B` to toggle a subtle dark tint).
- **Zero-CLI Workflow**: Auto-hide glassmorphic top dock (hover the top edge or press `Tab`/`M`) with native OS pickers for **+ Add Pictures**, **Choose Folder**, **Rescan**, **Layout**, and **Theme Sync** — plus **Drag & Drop** for images and folders.
- **4 Animated Layouts**: Switch smoothly between **Grid** (`1`), **H-River** (`2`), **V-River** (`3`), and **Wave** (`4`) with damped spring transitions and full horizontal + vertical trackpad gesture support.
- **Vim-First Controls**: `h`/`j`/`k`/`l` navigation, `/` live filename search, `q` to quit, `?` floating help overlay, `Shift`/RMB full-screen preview.
- **Blazing Fast & Idle-Aware**:
  - Raw-RGBA `blake3`-keyed disk thumbnail cache (`<0.1ms` warm load).
  - Viewport-prioritized lazy SIMD decoding (`fast_image_resize`).
  - Bounded GPU LRU texture cache and event-driven redraws (0% GPU burn when idle).
- **Opt-In Theme & Palette Sync**: Automatically runs `hellwal`, `wallust`, `matugen`, `pywal`, a custom command, or a fast built-in Rust palette extractor asynchronously on apply.

---

## Installation

### macOS App Bundle (Spotlight / Launchpad)

```bash
cargo build --release
./packaging/macos/bundle.sh target/release/setwall /Applications
```

Then launch **Setwall** directly from **Spotlight**, **Raycast**, or **Applications** (no terminal window required).

### Linux Desktop Entry

```bash
install -Dm644 packaging/linux/setwall.desktop ~/.local/share/applications/setwall.desktop
```

### Homebrew (macOS & Linux)

```bash
brew tap dwskme/tap
brew install setwall
```

### Cargo (from source)

```bash
cargo install --git https://github.com/dwskme/setwall --branch main
```

### Build Locally

```bash
git clone https://github.com/dwskme/setwall.git
cd setwall
cargo build --release
./target/release/setwall
```

---

## Usage

Launch with no arguments — Setwall opens your configured wallpaper folder (defaults to `~/Pictures/Wallpaper`) and auto-generates `~/.config/setwall/config.toml` on first run:

```bash
setwall
```

### Keybindings

| Key / Gesture | Action |
| --- | --- |
| `h` `j` `k` `l` / **Arrows** | Navigate & scroll |
| **Trackpad / Wheel** | Vertical & horizontal smooth scrolling |
| `Ctrl` / `Cmd` + **Scroll** | Zoom thumbnail scale |
| `1` `2` `3` `4` | Switch layout (Grid / H-River / V-River / Wave) |
| `/` | Live search by filename |
| `Enter` / **Left Click** | Apply wallpaper (and print path to `stdout`) |
| `Shift` / **Right Click** | Full-screen preview |
| `S` | Apply a random wallpaper from current list |
| `F` / `Shift+F` | Star/unstar favorite / filter favorites only |
| **Drag Top Edge** | Move the borderless window anywhere on screen |
| `A` / `O` / `R` | Add images / Choose folder / Rescan folder |
| **Drag & Drop** | Drop images to import or drop a folder to switch |
| `B` | Toggle transparent (`CLEAR`) vs subtle dark tint (`TINT`) |
| `T` | Toggle opt-in theme/palette sync |
| `P` | Toggle All Desktops vs Current Space (macOS) |
| `Tab` / `M` | Pin or hide the top menu dock |
| `?` | Toggle floating help overlay |
| `q` / `Esc` | Close overlay or quit |

### Optional CLI Flags

```text
setwall [OPTIONS] [PATH]

  --filename             Print only the filename to stdout
  --print-only           Print selected path without applying wallpaper
  --exit-on-apply        Exit immediately after applying a wallpaper
  --width <PX>           Initial window width
  --height <PX>          Initial window height
  --min-width <PX>       Minimum image width to include (default: 1024)
  --min-height <PX>      Minimum image height to include (default: 768)
  --startup-effect <E>   Optional shader: none, glitch, blur, pixelate, reveal, shake, collapse
  --keypress-effect <E>  Optional shader on apply
  --exit-effect <E>      Optional shader on exit
```

---

## Configuration

Auto-generated at `~/.config/setwall/config.toml` (with automatic import if legacy `setwall.conf` exists):

```toml
[settings]
width = 1280
height = 720
base_thumb_size = 200
base_padding = 16.0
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

## Releasing (Maintainers)

1. Tag a release:
   ```bash
   git tag v0.2.0
   git push origin v0.2.0
   ```
2. GitHub Actions (`.github/workflows/release.yml`) builds macOS (Apple Silicon + Intel) and Linux tarballs and publishes the GitHub Release with SHA256 checksums.
3. Copy `packaging/homebrew/setwall.rb` into your `dwskme/homebrew-tap` repo under `Formula/setwall.rb` and paste the release SHA256 hashes.

---

## License

MIT License — originally inspired by [danihek/hellpaper](https://github.com/danihek/hellpaper) (Copyright (c) 2025 danihek). See [LICENSE](LICENSE).
