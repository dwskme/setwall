# Contributing to Setwall

Contributions, bug reports, and feature ideas are welcome!

## Local Setup

```bash
git clone https://github.com/dwskme/setwall.git
cd setwall
cargo run
```

## Before Opening a Pull Request

Run these checks locally:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

- Keep changes focused and minimal.
- Use Conventional Commits (`feat:`, `fix:`, `perf:`, `docs:`, `ci:`).
- Gate OS-specific code cleanly with `#[cfg(target_os = "...")]`.
