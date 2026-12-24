---
name: rust-wgpu-perf
description: Performance, architecture, and rendering guidelines for the setwall Rust + wgpu wallpaper picker on macOS (Metal) and Linux (Vulkan). Use whenever writing rendering, image decoding, caching, or animation code in this repository.
---

# Rust + wgpu Performance & Architecture Guidelines

## Core Performance Principles
1. **Disk Thumbnail Cache First**: Never re-decode full-resolution wallpapers on startup. Cache square/aspect-preserving thumbnails in `$XDG_CACHE_HOME/setwall/thumbs/` (or `~/Library/Caches/setwall/thumbs/` on macOS) keyed by `(canonical_path, mtime, file_size, thumb_size)`.
2. **Viewport-Prioritized Loading**: Prioritize decoding and GPU upload for thumbnails currently visible in the viewport + a small prefetch margin. Never blindly load 5,000+ textures at startup.
3. **Bounded GPU Memory (VRAM)**: Cap resident thumbnail textures with an LRU cache or texture atlas so memory stays predictable even with 10,000+ wallpapers.
4. **Idle-Aware Rendering**: Only redraw when input occurs, animations are active, or textures finish uploading. Do NOT spin at 200 FPS when idle.
5. **Fast Image Decoding**:
   - Use fast SIMD decoders (`zune-jpeg`, `image`, `fast_image_resize`) on a bounded worker pool (`rayon` / `crossbeam`).
   - On macOS, support HEIC/HEIF natively via `ImageIO` (or `CGImageSource`) without spawning `sips` subprocesses.
6. **Zero-Allocation Frame Loop**: Avoid per-frame heap allocations (`Vec::new`, `String::from`) inside the render loop; reuse scratch buffers.

## wgpu & WGSL Conventions
- Target **Metal** on macOS, **Vulkan** on Linux, and **DX12** on Windows (`wgpu::Backends::METAL | wgpu::Backends::VULKAN | wgpu::Backends::DX12`).
- Batch thumbnail quads using instanced rendering (single draw call for all visible cards) rather than one draw call per thumbnail.
- Keep post-processing shaders (bloom, glitch, blur, pixelate, vignette, grain) optional and zero-cost when disabled.
- Handle window resize cleanly by recreating the surface configuration and offscreen render targets only when dimensions actually change.

## Verification Checklist
Before finishing any code change:
- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- `cargo build --release`
