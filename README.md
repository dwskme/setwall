<p align="center">
  <h1>Setwall</h1>
  <p>A fast, borderless wallpaper picker for <strong>macOS</strong> and <strong>Linux</strong>.</p>
</p>

<p align="center">
  <a href="https://github.com/dwskme/setwall/releases"><img src="https://img.shields.io/github/v/release/dwskme/setwall?color=cba6f7" alt="Release"></a>
  <a href="https://github.com/dwskme/setwall/actions/workflows/ci.yml"><img src="https://github.com/dwskme/setwall/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-89b4fa" alt="MIT License"></a>
</p>

<p align="center">
  <img src="https://github.com/user-attachments/assets/29eb2060-3b3b-4bd1-b871-034a5493cec5" alt="Preview of Setwall" width="540">
</p>

---

## What It Does

- **Borderless & Effortless**: Wallpapers float cleanly over your desktop. Drag the top edge to move, hover the top edge for the auto-hide menu, or drag & drop images and folders right onto the window.
- **4 Animated Layouts**: Switch smoothly between **Grid**, **Horizontal River**, **Vertical River**, and **Wave** (`1`–`4`) with trackpad or Vim (`h`/`j`/`k`/`l`) controls.
- **Smart Library Cleanup**: Automatically hides duplicates and tiny icons, lets you star favorites (`F`), shuffle (`S`), move unwanted files safely to Trash (`d`), or clean duplicate files from Settings (`,`).
- **Fit Modes, Slideshows & Live Wallpapers**: Choose Fill/Fit/Stretch/Center, enable background slideshows, or play looping `.mp4`/`.webm`/`.mov` live wallpapers.
- **Optional Theme Sync**: Automatically updates your terminal/system colors with `hellwal`, `wallust`, `matugen`, `pywal`, or built-in palette extraction.

---

## Install

### Download (Recommended)

Grab the latest release from **[GitHub Releases](https://github.com/dwskme/setwall/releases)**:
- **macOS**: Unzip and drag `Setwall.app` into `/Applications`, then open from Spotlight or Launchpad.
- **Linux**: Copy `setwall` to `~/.local/bin/` and `setwall.desktop` to `~/.local/share/applications/`.

### Build from Source

```bash
git clone https://github.com/dwskme/setwall.git
cd setwall
cargo build --release

# macOS: build & install Setwall.app to /Applications
./packaging/macos/bundle.sh target/release/setwall /Applications
```

> **Optional extras**: Everything works out of the box with zero extra installs. For live video wallpapers, install `ffmpeg` (for video thumbnails) and `mpvpaper` (Linux only).

---

## Quick Shortcuts

| Key / Gesture | Action |
| --- | --- |
| `h` `j` `k` `l` / Arrows | Navigate & scroll |
| `1` `2` `3` `4` | Switch layout |
| `/` | Search by name |
| `Enter` / Click | Apply wallpaper |
| `Shift` / Right Click | Full-screen preview |
| `S` / `F` / `Shift+F` | Random / Favorite / Favorites only |
| `d` | Move wallpaper to Trash |
| `A` / `O` / `R` | Add images / Choose folder / Rescan |
| `,` / `?` | Settings / Help |
| `q` / `Esc` | Close or quit |

Settings are saved automatically to `~/.config/setwall/config.toml`.

---

## License

MIT License — inspired by [danihek/hellpaper](https://github.com/danihek/hellpaper). See [LICENSE](LICENSE).
