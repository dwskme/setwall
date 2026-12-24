use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Fast disk thumbnail cache storing raw RGBA8 pixels with an 8-byte (width, height) header.
/// A 200x200 thumbnail is ~160 KB and loads in <0.1ms with zero decompression overhead.
pub struct DiskCache {
    dir: PathBuf,
}

impl DiskCache {
    pub fn new(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        Self { dir }
    }

    fn key_path(&self, source: &Path, thumb_size: u32) -> Option<PathBuf> {
        let meta = fs::metadata(source).ok()?;
        let len = meta.len();
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let mut hasher = blake3::Hasher::new();
        hasher.update(source.to_string_lossy().as_bytes());
        hasher.update(&len.to_le_bytes());
        hasher.update(&mtime.to_le_bytes());
        hasher.update(&thumb_size.to_le_bytes());
        let hash = hasher.finalize().to_hex();
        Some(self.dir.join(format!("{hash}.rgba")))
    }

    pub fn get(&self, source: &Path, thumb_size: u32) -> Option<(u32, u32, Vec<u8>)> {
        let path = self.key_path(source, thumb_size)?;
        let bytes = fs::read(path).ok()?;
        if bytes.len() < 8 {
            return None;
        }
        let w = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
        let h = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
        let expected = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        if bytes.len() != 8 + expected {
            return None;
        }
        Some((w, h, bytes[8..].to_vec()))
    }

    pub fn put(&self, source: &Path, thumb_size: u32, width: u32, height: u32, rgba: &[u8]) {
        let Some(path) = self.key_path(source, thumb_size) else {
            return;
        };
        let mut buf = Vec::with_capacity(8 + rgba.len());
        buf.extend_from_slice(&width.to_le_bytes());
        buf.extend_from_slice(&height.to_le_bytes());
        buf.extend_from_slice(rgba);
        let _ = fs::write(path, buf);
    }

    /// Prunes oldest cached thumbnails if total cache size exceeds `max_bytes` (default 500 MB).
    pub fn prune_if_over(&self, max_bytes: u64) {
        let Ok(read_dir) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut entries: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
        let mut total = 0u64;
        for entry in read_dir.flatten() {
            if let Ok(meta) = entry.metadata()
                && meta.is_file()
            {
                let len = meta.len();
                let mtime = meta.modified().unwrap_or(UNIX_EPOCH);
                total += len;
                entries.push((entry.path(), len, mtime));
            }
        }
        if total <= max_bytes {
            return;
        }
        entries.sort_by_key(|(_, _, mtime)| *mtime);
        for (path, len, _) in entries {
            if total <= max_bytes {
                break;
            }
            if fs::remove_file(path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn cache_roundtrip() {
        let tmp = env::temp_dir().join("setwall_test_cache");
        let _ = fs::remove_dir_all(&tmp);
        let cache = DiskCache::new(tmp.clone());

        let dummy_src = tmp.join("sample.png");
        fs::write(&dummy_src, b"dummy").unwrap();

        let pixels = vec![42u8; 4 * 4 * 4];
        cache.put(&dummy_src, 4, 4, 4, &pixels);
        let got = cache.get(&dummy_src, 4).expect("cache hit");
        assert_eq!(got.0, 4);
        assert_eq!(got.1, 4);
        assert_eq!(got.2, pixels);

        let _ = fs::remove_dir_all(&tmp);
    }
}
