use crate::config::ThemeSyncConfig;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Runs opt-in theme/palette generation asynchronously after wallpaper selection.
pub fn sync_theme_async(path: PathBuf, cfg: ThemeSyncConfig) {
    if !cfg.enabled {
        return;
    }

    std::thread::spawn(move || {
        match cfg.backend.to_ascii_lowercase().as_str() {
            "hellwal" => {
                let _ = run_tool("hellwal", &["-i"], &path);
            }
            "wallust" => {
                let _ = run_tool("wallust", &["run"], &path);
            }
            "matugen" => {
                let _ = run_tool("matugen", &["image"], &path);
            }
            "pywal" | "wal" => {
                let _ = run_tool("wal", &["-i"], &path);
            }
            "builtin" => {
                generate_builtin_palette(&path);
            }
            "custom" => {
                if let Some(cmd) = cfg.custom_command {
                    run_custom_template(&cmd, &path);
                }
            }
            // "auto" or anything else: prefer fast external tools if installed, else built-in
            _ => {
                if run_tool("hellwal", &["-i"], &path)
                    || run_tool("wallust", &["run"], &path)
                    || run_tool("matugen", &["image"], &path)
                    || run_tool("wal", &["-i"], &path)
                {
                    return;
                }
                generate_builtin_palette(&path);
            }
        }
    });
}

fn run_tool(bin: &str, prefix_args: &[&str], path: &Path) -> bool {
    Command::new(bin)
        .args(prefix_args)
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn run_custom_template(template: &str, path: &Path) {
    let parts: Vec<String> = template
        .split_whitespace()
        .map(|tok| {
            if tok == "{path}" {
                path.to_string_lossy().into_owned()
            } else {
                tok.to_string()
            }
        })
        .collect();
    if let Some((bin, args)) = parts.split_first() {
        let _ = Command::new(bin)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Fast built-in palette extractor: downsamples to 64x64, extracts dominant dark/accent/light colors,
/// and writes ~/.cache/setwall/palette.json + ~/.cache/setwall/colors.sh (pywal-style variables).
fn generate_builtin_palette(path: &Path) {
    let Ok(img) = image::open(path) else {
        return;
    };
    let small = img.thumbnail(64, 64).to_rgb8();

    let mut buckets: [([u64; 3], u64); 8] = [([0, 0, 0], 0); 8];
    for px in small.pixels() {
        let r = px[0] as u64;
        let g = px[1] as u64;
        let b = px[2] as u64;
        let idx = (((r > 127) as usize) << 2) | (((g > 127) as usize) << 1) | ((b > 127) as usize);
        buckets[idx].0[0] += r;
        buckets[idx].0[1] += g;
        buckets[idx].0[2] += b;
        buckets[idx].1 += 1;
    }

    let mut colors: Vec<String> = buckets
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(sum, count)| {
            format!(
                "#{:02x}{:02x}{:02x}",
                sum[0] / count,
                sum[1] / count,
                sum[2] / count
            )
        })
        .collect();

    while colors.len() < 8 {
        colors.push("#cba6f7".to_string());
    }

    let out_dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("setwall");
    let _ = fs::create_dir_all(&out_dir);

    let json = format!(
        "{{\n  \"wallpaper\": {:?},\n  \"colors\": {:?}\n}}\n",
        path.to_string_lossy(),
        colors
    );
    let _ = fs::write(out_dir.join("palette.json"), json);

    let mut sh = format!("wallpaper='{}'\n", path.display());
    for (i, hex) in colors.iter().enumerate() {
        sh.push_str(&format!("color{i}='{hex}'\n"));
    }
    let _ = fs::write(out_dir.join("colors.sh"), sh);
}
