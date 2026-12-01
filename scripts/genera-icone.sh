#!/bin/sh
# Rigenera assets/icona.png e assets/icona.ico da assets/icona.svg (serve ImageMagick).
# L'ICO contiene immagini PNG compresse (16-256 px), così pesa ~20 KB invece di ~300 KB.
set -e
cd "$(dirname "$0")/../assets"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for n in 16 24 32 48 64 256; do
    magick -background none -density 300 icona.svg -resize ${n}x${n} -strip \
        -define png:compression-level=9 PNG32:"$tmp/$n.png"
done
cp "$tmp/256.png" icona.png
python3 - "$tmp" <<'PY'
import struct, sys
d = sys.argv[1]
dimensioni = [16, 24, 32, 48, 64, 256]
dati = [open(f"{d}/{n}.png", "rb").read() for n in dimensioni]
out = struct.pack("<HHH", 0, 1, len(dimensioni))
pos = 6 + 16 * len(dimensioni)
for n, b in zip(dimensioni, dati):
    out += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(b), pos)
    pos += len(b)
open("icona.ico", "wb").write(out + b"".join(dati))
PY
