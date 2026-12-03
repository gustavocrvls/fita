#!/usr/bin/env bash
# Regenerates the app icons from assets/icon/fita.svg.
# Needs rsvg-convert (brew install librsvg) and iconutil (macOS).
set -euo pipefail
dir="$(cd "$(dirname "$0")/.." && pwd)/assets/icon"
svg="$dir/fita.svg"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir "$work/fita.iconset"
for s in 16 32 128 256 512; do
  rsvg-convert -w "$s" -h "$s" "$svg" -o "$work/fita.iconset/icon_${s}x${s}.png"
  rsvg-convert -w $((s * 2)) -h $((s * 2)) "$svg" -o "$work/fita.iconset/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$work/fita.iconset" -o "$dir/fita.icns"

sizes=(16 24 32 48 64 128 256)
for s in "${sizes[@]}"; do
  rsvg-convert -w "$s" -h "$s" "$svg" -o "$work/ico-$s.png"
done
# .ico with PNG-compressed entries (Windows Vista and later).
python3 -I - "$work" "$dir/fita.ico" "${sizes[@]}" <<'PY'
import os, struct, sys
work, out, sizes = sys.argv[1], sys.argv[2], [int(s) for s in sys.argv[3:]]
data = [open(os.path.join(work, f"ico-{s}.png"), "rb").read() for s in sizes]
offset = 6 + 16 * len(sizes)
entries = b""
for s, d in zip(sizes, data):
    entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(d), offset)
    offset += len(d)
open(out, "wb").write(struct.pack("<HHH", 0, 1, len(sizes)) + entries + b"".join(data))
PY

rsvg-convert -w 256 -h 256 "$svg" -o "$dir/fita-256.png"
echo "icons written to $dir"
