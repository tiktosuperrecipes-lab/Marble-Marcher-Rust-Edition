#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

BIN="dist/marble_marcher"
[[ -x "$BIN" ]] || BIN="target/release/marble_marcher"
[[ -x "$BIN" ]] || { echo "Binário não encontrado. Rode ./build.sh primeiro."; exit 1; }

for cmd in game-performance mangohud; do
  command -v "$cmd" >/dev/null || { echo "'$cmd' não está instalado."; exit 1; }
done

exec game-performance mangohud "$BIN" "$@"
