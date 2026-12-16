use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

#[derive(Debug, Clone)]
pub struct WallpaperEntry {
    pub path: PathBuf,
    pub filename: String,
    pub filename_lower: String,
}

fn is_hidden(entry: &DirEntry) -> bool {
    entry
        .file_name()
        .to_str()
        .map(|s| s.starts_with('.'))
        .unwrap_or(false)
}

fn is_supported_image(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "heic" | "heif"
    )
}

pub fn scan_wallpapers(root: &Path, max_wallpapers: usize) -> Vec<WallpaperEntry> {
    let mut entries = Vec::new();
    if !root.exists() {
        eprintln!(
            "[WARN] Wallpaper directory does not exist: {}",
            root.display()
        );
        return entries;
    }

    let walker = WalkDir::new(root)
        .follow_links(true)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !is_hidden(e));

    for entry in walker.flatten() {
        if entries.len() >= max_wallpapers {
            break;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.into_path();
        if !is_supported_image(&path) {
            continue;
        }
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let filename_lower = filename.to_ascii_lowercase();
        entries.push(WallpaperEntry {
            path,
            filename,
            filename_lower,
        });
    }

    entries.sort_by(|a, b| a.filename_lower.cmp(&b.filename_lower));
    entries
}
