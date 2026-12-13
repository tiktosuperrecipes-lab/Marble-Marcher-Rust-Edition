#!/usr/bin/env bash
set -euo pipefail

OUT="dist"
mkdir -p "$OUT/assets"

# Por padrão gera um binário portátil. Use NATIVE=1 ./build.sh para otimizar só para esta CPU.
LINUX_RUSTFLAGS=""
if [[ "${NATIVE:-0}" == "1" ]]; then
  LINUX_RUSTFLAGS="-C target-cpu=native"
fi

echo ">>> [1/2] Compilando para Linux (Vulkan)${LINUX_RUSTFLAGS:+ [CPU nativa]}..."
RUSTFLAGS="$LINUX_RUSTFLAGS" cargo build --release

echo ">>> [2/2] Compilando para Windows (.exe)..."
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
  cargo build --release --target x86_64-pc-windows-gnu

cp -f target/release/marble_marcher "$OUT/"
cp -f target/x86_64-pc-windows-gnu/release/marble_marcher.exe "$OUT/"
cp -rfL assets/* "$OUT/assets/"

echo ""
echo "Pronto! Os dois executáveis estão juntos em: $OUT/"
ls -lh "$OUT/marble_marcher" "$OUT/marble_marcher.exe"
