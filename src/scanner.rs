use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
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

pub fn is_video_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp4" | "webm" | "mov" | "mkv"
    )
}

fn is_supported_image(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "heic" | "heif" | "mp4" | "webm" | "mov" | "mkv"
    )
}

fn quick_content_hash(path: &Path) -> Option<[u8; 32]> {
    let mut file = File::open(path).ok()?;
    let mut buf = [0u8; 16 * 1024];
    let n = file.read(&mut buf).ok()?;
    Some(*blake3::hash(&buf[..n]).as_bytes())
}

pub fn scan_wallpapers(
    root: &Path,
    max_wallpapers: usize,
    deduplicate: bool,
) -> Vec<WallpaperEntry> {
    let mut raw_paths: Vec<(usize, PathBuf)> = Vec::new();
    if !root.exists() {
        eprintln!(
            "[WARN] Wallpaper directory does not exist: {}",
            root.display()
        );
        return Vec::new();
    }

    let walker = WalkDir::new(root)
        .follow_links(true)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !is_hidden(e));

    for entry in walker.flatten() {
        if !entry.file_type().is_file() {
            continue;
        }
        let depth = entry.depth();
        let path = entry.into_path();
        if !is_supported_image(&path) {
            continue;
        }
        raw_paths.push((depth, path));
    }

    // Sort by (depth, lowercase filename) so shallower/cleaner copies win during deduplication
    raw_paths.sort_by(|a, b| {
        let an =
            a.1.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
        let bn =
            b.1.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
        a.0.cmp(&b.0).then_with(|| an.cmp(&bn))
    });

    // Two-stage fast deduplication: group by byte size first, only hash first 16KB on size collision
    let mut size_first_path: HashMap<u64, PathBuf> = HashMap::new();
    let mut seen_hashes: HashSet<(u64, [u8; 32])> = HashSet::new();
    let mut entries = Vec::new();

    for (_, path) in raw_paths {
        if entries.len() >= max_wallpapers {
            break;
        }

        if deduplicate && let Ok(meta) = fs::metadata(&path) {
            let size = meta.len();
            if size < 4 * 1024 {
                // Skip tiny <4KB icon/placeholder files immediately
                continue;
            }
            if let Some(first) = size_first_path.get(&size) {
                if let Some(h0) = quick_content_hash(first) {
                    seen_hashes.insert((size, h0));
                }
                if let Some(h) = quick_content_hash(&path)
                    && !seen_hashes.insert((size, h))
                {
                    continue;
                }
            } else {
                size_first_path.insert(size, path.clone());
            }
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

/// Scans `root` and returns all redundant duplicate file paths (keeping the shallowest/cleanest copy).
pub fn find_duplicate_files(root: &Path) -> Vec<PathBuf> {
    let mut raw_paths: Vec<(usize, PathBuf)> = Vec::new();
    if !root.exists() {
        return Vec::new();
    }
    let walker = WalkDir::new(root)
        .follow_links(true)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !is_hidden(e));

    for entry in walker.flatten() {
        if entry.file_type().is_file() {
            let p = entry.into_path();
            if is_supported_image(&p) {
                raw_paths.push((entry_depth(&p, root), p));
            }
        }
    }
    raw_paths.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let mut size_first_path: HashMap<u64, PathBuf> = HashMap::new();
    let mut seen_hashes: HashSet<(u64, [u8; 32])> = HashSet::new();
    let mut duplicates = Vec::new();

    for (_, path) in raw_paths {
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        let size = meta.len();
        if let Some(first) = size_first_path.get(&size) {
            if let Some(h0) = quick_content_hash(first) {
                seen_hashes.insert((size, h0));
            }
            if let Some(h) = quick_content_hash(&path)
                && !seen_hashes.insert((size, h))
            {
                duplicates.push(path);
            }
        } else {
            size_first_path.insert(size, path);
        }
    }
    duplicates
}

fn entry_depth(path: &Path, root: &Path) -> usize {
    path.strip_prefix(root)
        .map(|rel| rel.components().count())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_exact_duplicates_keeping_shallowest() {
        let tmp = std::env::temp_dir().join("setwall_test_dupes");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("sub")).unwrap();
        let data = vec![7u8; 8192];
        fs::write(tmp.join("a.png"), &data).unwrap();
        fs::write(tmp.join("sub/a_copy.png"), &data).unwrap();

        let dupes = find_duplicate_files(&tmp);
        assert_eq!(dupes.len(), 1);
        assert!(dupes[0].ends_with("sub/a_copy.png"));
        let _ = fs::remove_dir_all(&tmp);
    }
}
