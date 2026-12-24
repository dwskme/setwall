<p align="center">
  <h1>Setwall</h1>
  <p>A fast, borderless wallpaper picker for <strong>macOS</strong>, <strong>Linux</strong>, and <strong>Windows</strong>.</p>
</p>

<p align="center">
  <a href="https://github.com/dwskme/setwall/releases"><img src="https://img.shields.io/github/v/release/dwskme/setwall?color=cba6f7" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-89b4fa" alt="MIT License"></a>
</p>

<p align="center">
  <img src="https://github.com/user-attachments/assets/29eb2060-3b3b-4bd1-b871-034a5493cec5" alt="Preview of Setwall" width="520">
</p>

- Borderless floating picker with 4 animated layouts, Vim controls, and drag & drop.
- Supports static images, looping live video wallpapers, fit modes, and background slideshows.
- Auto-hides duplicates and small icons, with one-key favorites and safe Trash delete.
- Optional async theme sync (`hellwal`, `wallust`, `matugen`, `pywal`, or built-in).

## Install

- **Download**: Grab the latest build from [GitHub Releases](https://github.com/dwskme/setwall/releases) — drag `Setwall.app` to `/Applications` (macOS), run `setwall.exe` (Windows), or copy `setwall` to `~/.local/bin/` (Linux).
- **Homebrew**:
  ```bash
  brew tap dwskme/tap
  brew install setwall
  ```
- **From Source**:
  ```bash
  cargo build --release
  ./packaging/macos/bundle.sh target/release/setwall /Applications # macOS
  ```

### Optional Dependencies
None required for images, slideshows, or macOS live wallpapers.
- Video thumbnails: `ffmpeg` (`brew install ffmpeg` / `apt install ffmpeg`)
- Linux live wallpapers: `mpvpaper`
- *Unsigned binary note*: On Windows click **More info → Run anyway**; on macOS run `xattr -cr /Applications/Setwall.app` if Gatekeeper prompts.

## Shortcuts

| Key | Action |
| --- | --- |
| `h` `j` `k` `l` / Arrows | Navigate & scroll |
| `1` `2` `3` `4` | Layouts (Grid / H-River / V-River / Wave) |
| `/` | Search |
| `Enter` / Click | Apply wallpaper |
| `Shift` / Right Click | Preview |
| `S` / `F` / `d` | Random / Favorite / Trash |
| `,` / `?` | Settings / Help |
| `q` / `Esc` | Quit |

Config: `~/.config/setwall/config.toml` · License: [MIT](LICENSE) (inspired by [hellpaper](https://github.com/danihek/hellpaper))
