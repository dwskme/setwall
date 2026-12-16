---
name: repo-conventions
description: Git branching, licensing, hygiene, and documentation conventions for the setwall repository. Use before committing, branching, updating docs, or adding dependencies.
---

# Repository Conventions

## Branching & Merging
- Keep `main` clean and stable.
- Do all Rust + wgpu rewrite work on `feat/rust-wgpu-rewrite` (or focused sub-branches off it) and merge into `main` once feature-complete and verified.

## Licensing & Attribution
- Project is **MIT Licensed** (originally Copyright (c) 2025 `danihek`).
- Preserve the MIT license and attribution to `danihek` in `LICENSE` and `README.md`.

## Hygiene
- Never commit compiled binaries (`setwall`, `target/`), backup files (`*_bak.*`), or local AI chat histories (`.aider*`).
- Keep `.gitignore` updated for Rust (`target/`), macOS (`.DS_Store`), and editor/tool caches.
- Keep `README.md`, `--help` output, and the auto-generated `config.toml` template in sync whenever flags or config options change.
- Prefer small, focused modules (`src/app.rs`, `src/config.rs`, `src/cache.rs`, `src/decoder.rs`, `src/render/`, `src/platform/`, `src/theme.rs`) over a single giant file.
