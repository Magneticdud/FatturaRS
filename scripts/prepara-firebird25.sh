#!/bin/sh
# Prepara Firebird 2.5 (motore embedded) per importare un archivio Easyfatt (.eft) su Linux.
# Scarica il pacchetto ufficiale Firebird 2.5.9 Classic, ne estrae la cartella e aggiunge
# i collegamenti a ncurses 6 (Firebird 2.5 cerca libncurses.so.5, che le distribuzioni
# recenti non hanno più). Non installa niente nel sistema e non richiede root.
#
# Uso:  scripts/prepara-firebird25.sh [cartella]     (predefinita: ~/.cache/fattura-rs/firebird25)
# Poi:  fattura-desktop --importa-easyfatt archivio.eft nuovo.sqlite --firebird <cartella>
set -eu

DEST="${1:-${XDG_CACHE_HOME:-$HOME/.cache}/fattura-rs/firebird25}"
URL="https://github.com/FirebirdSQL/firebird/releases/download/R2_5_9/FirebirdCS-2.5.9.27139-0.amd64.tar.gz"
SHA256="59b1f64db56f50c94ee47babd1bf551cacebd0bdf7f668d6250d18a621390b4e"

if [ -f "$DEST/lib/libfbembed.so.2.5" ] && [ -d "$DEST/compat" ]; then
    echo "Firebird 2.5 è già pronto in: $DEST"
    exit 0
fi

# Lo spostamento finale deve avvenire sullo stesso filesystem della destinazione.
PADRE="$(dirname -- "$DEST")"
mkdir -p -- "$PADRE"
TMP="$(mktemp -d -- "$PADRE/.firebird25.XXXXXXXX")"
trap 'find "$TMP" -type d ! -perm -u=w -exec chmod u+w {} +; rm -rf "$TMP"' EXIT

echo "Scarico Firebird 2.5.9..."
curl -fL --progress-bar -o "$TMP/fb.tgz" "$URL"
echo "$SHA256  $TMP/fb.tgz" | sha256sum -c --quiet - || {
    echo "Il file scaricato non corrisponde all'impronta attesa: interrotto." >&2
    exit 1
}
tar xzf "$TMP/fb.tgz" -C "$TMP"
mkdir -p "$TMP/root"
tar xzf "$TMP"/FirebirdCS-*/buildroot.tar.gz -C "$TMP/root"
FIREBIRD="$TMP/root/opt/firebird"

# collegamenti per le librerie che Firebird 2.5 cerca con il vecchio nome
mkdir -p "$FIREBIRD/compat"
for lib in ncurses tinfo; do
    nuova="$(ldconfig -p 2>/dev/null | awk -v n="lib$lib.so.6" '$1 == n { print $NF; exit }')"
    if [ -n "$nuova" ]; then
        ln -sf "$nuova" "$FIREBIRD/compat/lib$lib.so.5"
    fi
done

# Mantieni recuperabile un'installazione interrotta finché il nuovo pacchetto è pronto.
if [ -e "$DEST" ] || [ -L "$DEST" ]; then
    mv -T -- "$DEST" "$TMP/precedente"
fi
mv -T -- "$FIREBIRD" "$DEST"

echo "Firebird 2.5 pronto in: $DEST"
echo "Importazione:  fattura-desktop --importa-easyfatt archivio.eft nuovo.sqlite --firebird \"$DEST\""
