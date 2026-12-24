use crate::cache::DiskCache;
use crossbeam_channel::{Receiver, Sender, unbounded};
use fast_image_resize::images::Image as FirImage;
use fast_image_resize::{PixelType, ResizeAlg, ResizeOptions, Resizer};
use image::{DynamicImage, GenericImageView};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct ThumbRequest {
    pub index: usize,
    pub path: PathBuf,
}

pub enum DecodeResult {
    ThumbReady {
        index: usize,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    ThumbInvalid {
        index: usize,
    },
    FullReady {
        request_id: u64,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

pub struct ImageDecoderPool {
    thumb_tx: Sender<ThumbRequest>,
    full_tx: Sender<(u64, PathBuf)>,
    pub rx: Receiver<DecodeResult>,
}

impl ImageDecoderPool {
    pub fn new(
        num_threads: usize,
        cache_dir: PathBuf,
        thumb_size: u32,
        min_width: u32,
        min_height: u32,
    ) -> Self {
        let (thumb_tx, thumb_rx) = unbounded::<ThumbRequest>();
        let (full_tx, full_rx) = unbounded::<(u64, PathBuf)>();
        let (res_tx, res_rx) = unbounded::<DecodeResult>();

        let cache = Arc::new(DiskCache::new(cache_dir));
        // Background cache hygiene on startup (500 MB cap)
        let prune_cache = Arc::clone(&cache);
        std::thread::spawn(move || prune_cache.prune_if_over(500 * 1024 * 1024));

        // Thumbnail worker threads
        for _ in 0..num_threads.max(1) {
            let rx = thumb_rx.clone();
            let tx = res_tx.clone();
            let cache = Arc::clone(&cache);
            std::thread::spawn(move || {
                let mut resizer = Resizer::new();
                while let Ok(req) = rx.recv() {
                    if let Some((w, h, rgba)) = cache.get(&req.path, thumb_size) {
                        let _ = tx.send(DecodeResult::ThumbReady {
                            index: req.index,
                            width: w,
                            height: h,
                            rgba,
                        });
                        continue;
                    }

                    match decode_and_resize_thumb(
                        &req.path,
                        thumb_size,
                        min_width,
                        min_height,
                        &mut resizer,
                    ) {
                        Some((w, h, rgba)) => {
                            cache.put(&req.path, thumb_size, w, h, &rgba);
                            let _ = tx.send(DecodeResult::ThumbReady {
                                index: req.index,
                                width: w,
                                height: h,
                                rgba,
                            });
                        }
                        None => {
                            let _ = tx.send(DecodeResult::ThumbInvalid { index: req.index });
                        }
                    }
                }
            });
        }

        // Dedicated full-preview worker thread (avoids blocking thumbnails)
        let full_res_tx = res_tx;
        std::thread::spawn(move || {
            while let Ok((request_id, path)) = full_rx.recv() {
                if let Some(img) = load_image_any(&path) {
                    let rgba = img.to_rgba8();
                    let (w, h) = rgba.dimensions();
                    let _ = full_res_tx.send(DecodeResult::FullReady {
                        request_id,
                        width: w,
                        height: h,
                        rgba: rgba.into_raw(),
                    });
                }
            }
        });

        Self {
            thumb_tx,
            full_tx,
            rx: res_rx,
        }
    }

    pub fn request_thumb(&self, index: usize, path: PathBuf) {
        let _ = self.thumb_tx.send(ThumbRequest { index, path });
    }

    pub fn request_full(&self, request_id: u64, path: PathBuf) {
        let _ = self.full_tx.send((request_id, path));
    }
}

fn load_image_any(path: &Path) -> Option<DynamicImage> {
    if crate::scanner::is_video_file(path) {
        let tmp = std::env::temp_dir().join(format!(
            "setwall_vid_{}_{}.png",
            std::process::id(),
            blake3::hash(path.to_string_lossy().as_bytes()).to_hex()
        ));
        let status = std::process::Command::new("ffmpeg")
            .args(["-y", "-ss", "00:00:01", "-i"])
            .arg(path)
            .args(["-vframes", "1", "-f", "image2"])
            .arg(&tmp)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .ok()?;
        if status.success() {
            let img = image::open(&tmp).ok();
            let _ = std::fs::remove_file(&tmp);
            return img;
        }
        return None;
    }

    if let Ok(img) = image::open(path) {
        return Some(img);
    }

    // macOS fallback for HEIC/HEIF using safe Command::arg (no shell interpolation)
    #[cfg(target_os = "macos")]
    {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        if ext == "heic" || ext == "heif" {
            let tmp = std::env::temp_dir().join(format!(
                "setwall_conv_{}_{}.png",
                std::process::id(),
                blake3::hash(path.to_string_lossy().as_bytes()).to_hex()
            ));
            let status = std::process::Command::new("sips")
                .args(["-s", "format", "png"])
                .arg(path)
                .arg("--out")
                .arg(&tmp)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .ok()?;
            if status.success() {
                let img = image::open(&tmp).ok();
                let _ = std::fs::remove_file(&tmp);
                return img;
            }
        }
    }

    None
}

fn decode_and_resize_thumb(
    path: &Path,
    thumb_size: u32,
    min_width: u32,
    min_height: u32,
    resizer: &mut Resizer,
) -> Option<(u32, u32, Vec<u8>)> {
    // Fast header-only dimension check before decoding full pixels (skips icons/small images 100x faster)
    if (min_width > 0 || min_height > 0)
        && let Ok((hw, hh)) = image::image_dimensions(path)
        && (hw < min_width || hh < min_height)
    {
        return None;
    }

    let img = load_image_any(path)?;
    let (w, h) = img.dimensions();
    if w < min_width || h < min_height {
        return None;
    }

    // Center-crop to square
    let side = w.min(h);
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    let cropped = img.crop_imm(x, y, side, side).to_rgba8();

    let src = FirImage::from_vec_u8(side, side, cropped.into_raw(), PixelType::U8x4).ok()?;
    let mut dst = FirImage::new(thumb_size, thumb_size, PixelType::U8x4);
    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(
        fast_image_resize::FilterType::Bilinear,
    ));
    resizer.resize(&src, &mut dst, &options).ok()?;

    Some((thumb_size, thumb_size, dst.into_vec()))
}
