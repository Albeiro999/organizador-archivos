#!/usr/bin/env bash
# Arma la página en una carpeta nueva: compila el programa para el navegador y lo pone al lado
# de lo demás.
#
#   rustup target add wasm32-wasip1
#   web/construir.sh _site
#   python3 -m http.server -d _site 8000
#
# La página dice qué versión se baja y cuánto pesa. Con PUBLICADA (2.0.0) e INSTALADOR (sus bytes)
# son los de la última que salió; si no, la de Cargo.toml y el peso escrito en index.html.
set -euo pipefail

salida=$(realpath -m "${1:?Falta decir en qué carpeta armarla}")
if [ -e "$salida" ]; then
  echo "$salida ya existe: elegí otra o borrala." >&2
  exit 1
fi
cd "$(dirname "$0")"

cargo build --locked --release --target wasm32-wasip1 -p organizador-web
compilados=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')

mkdir -p "$salida/programa"
cp -r index.html estilo.css js fuentes imagenes "$salida/"
cp -r programa/js "$salida/programa/"
# GitHub Pages no comprime los .wasm: se comprime acá y lo descomprime el navegador.
gzip -9 -c -n "$compilados/wasm32-wasip1/release/organizador_web.wasm" > "$salida/programa.wasm.gz"

megas() { LC_ALL=C awk -v b="$1" 'BEGIN { printf "%.1f MB", b / 1048576 }' | tr . ,; }
version=${PUBLICADA:-$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json, sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "organizador-gui"))')}
poner() {
  grep -q "<span $1>" "$salida/index.html"
  sed -i -E "s|(<span $1>)[^<]*|\1$2|g" "$salida/index.html"
}
poner data-version "$version"
poner data-peso-programa "$(megas "$(stat -c %s "$salida/programa.wasm.gz")")"
if [ -n "${INSTALADOR:-}" ]; then poner data-peso "$(megas "$INSTALADOR")"; fi

echo "La página está en $salida"
