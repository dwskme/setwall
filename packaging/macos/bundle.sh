#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
BIN_PATH="${1:-$ROOT_DIR/target/release/setwall}"
OUT_DIR="${2:-$ROOT_DIR/dist}"
APP_DIR="$OUT_DIR/Setwall.app"

if [[ ! -f "$BIN_PATH" ]]; then
  echo "Binary not found at $BIN_PATH. Run 'cargo build --release' first." >&2
  exit 1
fi

rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

cp "$BIN_PATH" "$APP_DIR/Contents/MacOS/setwall"
chmod 755 "$APP_DIR/Contents/MacOS/setwall"
if command -v swiftc >/dev/null 2>&1 && [[ -f "$ROOT_DIR/packaging/macos/setwall_live.swift" ]]; then
  swiftc -O "$ROOT_DIR/packaging/macos/setwall_live.swift" -o "$APP_DIR/Contents/MacOS/setwall-live"
  chmod 755 "$APP_DIR/Contents/MacOS/setwall-live"
fi
cp "$ROOT_DIR/packaging/macos/Info.plist" "$APP_DIR/Contents/Info.plist"

# Generate a minimalist squircle app icon (.icns) using Python + macOS iconutil
ICONSET="$(mktemp -d)/AppIcon.iconset"
mkdir -p "$ICONSET"

python3 - "$ICONSET" <<'PY'
import math, struct, sys, zlib
from pathlib import Path

iconset = Path(sys.argv[1])

def make_png(size: int) -> bytes:
    w = h = size
    rows = bytearray()
    cx = cy = (size - 1) * 0.5
    r = size * 0.44
    for y in range(h):
        rows.append(0)
        for x in range(w):
            dx = (x - cx) / r
            dy = (y - cy) / r
            # Superellipse squircle mask
            d = (abs(dx) ** 4.2 + abs(dy) ** 4.2) ** (1.0 / 4.2)
            if d > 1.0:
                rows.extend((0, 0, 0, 0))
                continue
            aa = min(1.0, (1.0 - d) * size * 0.08)
            # Deep Catppuccin Mocha gradient with soft lavender-pink mountain horizon
            t = y / h
            br = int(18 + 26 * t)
            bg = int(18 + 22 * t)
            bb = int(32 + 44 * t)
            # Stylized twin peaks
            nx = x / w
            ny = y / h
            peak1 = 0.68 - 0.24 * max(0.0, 1.0 - abs(nx - 0.36) * 3.4)
            peak2 = 0.72 - 0.30 * max(0.0, 1.0 - abs(nx - 0.64) * 3.1)
            if ny > peak2:
                br, bg, bb = 203, 166, 247  # lavender
            elif ny > peak1:
                br, bg, bb = 137, 180, 250  # sapphire
            elif math.hypot(nx - 0.32, ny - 0.32) < 0.075:
                br, bg, bb = 245, 194, 231  # soft pink moon
            rows.extend((br, bg, bb, int(255 * aa)))

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b"")

for s in (16, 32, 128, 256, 512):
    png = make_png(s)
    (iconset / f"icon_{s}x{s}.png").write_bytes(png)
    if s <= 256:
        png2 = make_png(s * 2)
        (iconset / f"icon_{s}x{s}@2x.png").write_bytes(png2)
PY

if command -v iconutil >/dev/null 2>&1; then
  iconutil -c icns "$ICONSET" -o "$APP_DIR/Contents/Resources/AppIcon.icns"
fi

echo "Built $APP_DIR"
