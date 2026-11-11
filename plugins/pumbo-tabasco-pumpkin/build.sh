#!/usr/bin/env bash
# Builds PumboTabasco into dist/ at the workspace root:
#   dist/PumboTabasco-26.3.wasm -> Pumpkin 0.2.2+26.3-26.60 and 0.2.1+26.3-26.51 (Minecraft 26.3)
# Pumpkin 0.2.2 and 0.2.1 have the same plugin API and load the same file.
set -euo pipefail
cd "$(dirname "$0")/../.."
TARGET=wasm32-wasip2
PKG=pumbo-tabasco-pumpkin
OUT=target/$TARGET/release/pumbo_tabasco_pumpkin.wasm
API=0.2.1+26.3-26.51
mkdir -p dist

cargo build -p "$PKG" --release --target "$TARGET" --locked

# The file names the API it was built against in its panic locations; a file
# with another API would not load on these Pumpkin releases.
if ! grep -qaF "pumpkin-plugin-api-$API/" "$OUT"; then
  echo "$OUT is not built against pumpkin-plugin-api $API" >&2
  exit 1
fi
cp "$OUT" dist/PumboTabasco-26.3.wasm
ls -l dist/PumboTabasco-26.3.wasm
