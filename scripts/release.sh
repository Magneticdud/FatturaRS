#!/usr/bin/env bash
# Prepara i file di una release in dist/<versione>/:
#   - Linux x86_64 (glibc 2.35) con cargo-zigbuild: tar.gz, deb, rpm, pkg.tar.zst (pacman)
#   - Windows x64 con la toolchain mingw (x86_64-pc-windows-gnu): zip
#   - SHA256SUMS.txt
# Servono nel PATH: cargo-zigbuild, zig, nfpm, x86_64-w64-mingw32-gcc, zip.
# Gli strumenti scaricati a mano possono stare in ~/.cache/fattura-rs/strumenti.
set -euo pipefail

cd "$(dirname "$0")/.."
STRUMENTI="${XDG_CACHE_HOME:-$HOME/.cache}/fattura-rs/strumenti"
for d in "$STRUMENTI"/zig-* "$STRUMENTI/nfpm"; do
    [ -d "$d" ] && PATH="$d:$PATH"
done
export PATH

VERSIONE=$(cargo metadata --no-deps --format-version 1 |
    sed -n 's/.*"name":"fattura-desktop","version":"\([^"]*\)".*/\1/p')
[ -n "$VERSIONE" ] || { echo "versione non trovata" >&2; exit 1; }
DIST="dist/$VERSIONE"
rm -rf "$DIST"
mkdir -p "$DIST"

cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.35
cargo build --release --target x86_64-pc-windows-gnu

LINUX=target/x86_64-unknown-linux-gnu/release/fattura-desktop
WINDOWS=target/x86_64-pc-windows-gnu/release/fattura-desktop.exe

# Linux: archivio portabile
L="fattura-rs-$VERSIONE-linux-x86_64"
mkdir -p "$DIST/$L"
cp "$LINUX" "$DIST/$L/"
cp assets/fattura-rs.desktop assets/icona.svg assets/icona.png LICENSE assets/fonts/Cantarell-OFL.txt "$DIST/$L/"
tar -C "$DIST" -czf "$DIST/$L.tar.gz" "$L"
rm -rf "${DIST:?}/$L"

# Linux: pacchetti
for formato in deb rpm archlinux; do
    VERSIONE="$VERSIONE" \
        nfpm package --config packaging/nfpm.yaml --packager "$formato" --target "$DIST/"
done

# Windows: zip
W="fattura-rs-$VERSIONE-windows-x86_64"
mkdir -p "$DIST/$W"
cp "$WINDOWS" LICENSE assets/fonts/Cantarell-OFL.txt "$DIST/$W/"
(cd "$DIST" && zip -qr "$W.zip" "$W")
rm -rf "${DIST:?}/$W"

(cd "$DIST" && sha256sum -- *.tar.gz *.zip *.deb *.rpm *.pkg.tar.zst > SHA256SUMS.txt)
ls -l "$DIST"
