#!/usr/bin/env bash
# Builds TabascoUI into dist/ at the workspace root:
#   dist/TabascoUI-26.4.wasm -> Pumpkin 0.3.0+26.4-26.70 (Minecraft 26.4, plugin API 0.2)
# Pumpkin links plugins against WASI 0.3, so the target is wasm32-wasip3.
set -euo pipefail
cd "$(dirname "$0")/../.."
TARGET=wasm32-wasip3
PKG=tabasco-pumpkin
OUT=target/$TARGET/release/tabasco_pumpkin.wasm
API=0.3.0+26.4-26.70
mkdir -p dist

cargo build -p "$PKG" --release --target "$TARGET" --locked

# The file names the API it was built against in its panic locations; a file
# with another API would not load on this Pumpkin.
if ! grep -qaF "pumpkin-plugin-api-$API/" "$OUT"; then
  echo "$OUT is not built against pumpkin-plugin-api $API" >&2
  exit 1
fi
# Pumpkin links WASI 0.3 only: a file that imports a WASI 0.2 interface (a
# dependency built for WASI preview 1 or 2) does not load.
if grep -qaE 'wasi:[a-z-]+/[a-z-]+@0\.2\.' "$OUT"; then
  echo "$OUT imports WASI 0.2, which Pumpkin 0.3.0 does not provide" >&2
  exit 1
fi
cp "$OUT" dist/TabascoUI-26.4.wasm
ls -l dist/TabascoUI-26.4.wasm
