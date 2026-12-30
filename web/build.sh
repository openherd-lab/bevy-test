#!/usr/bin/env bash
# Builds the web version into dist/. Serve that folder with any static server.
# Needs: rustup target wasm32-unknown-unknown. Fetches wasm-bindgen and
# wasm-opt into target/web-tools the first time.
set -euo pipefail
cd "$(dirname "$0")/.."

BINARYEN=version_133
BINDGEN=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/[^0-9.]/, ""); print; exit }' Cargo.lock)
tools=$PWD/target/web-tools
mkdir -p "$tools"

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) bindgen_host=x86_64-unknown-linux-musl; binaryen_host=x86_64-linux ;;
  Linux-aarch64) bindgen_host=aarch64-unknown-linux-musl; binaryen_host=aarch64-linux ;;
  Darwin-arm64) bindgen_host=aarch64-apple-darwin; binaryen_host=arm64-macos ;;
  Darwin-x86_64) bindgen_host=x86_64-apple-darwin; binaryen_host=x86_64-macos ;;
  *) echo "No prebuilt web tools for this system" >&2; exit 1 ;;
esac

bindgen=$tools/wasm-bindgen-$BINDGEN-$bindgen_host/wasm-bindgen
if [ ! -x "$bindgen" ]; then
  curl -fsSL --retry 5 "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$BINDGEN/wasm-bindgen-$BINDGEN-$bindgen_host.tar.gz" | tar xz -C "$tools"
fi
wasm_opt=$tools/binaryen-$BINARYEN/bin/wasm-opt
if [ ! -x "$wasm_opt" ]; then
  curl -fsSL --retry 5 "https://github.com/WebAssembly/binaryen/releases/download/$BINARYEN/binaryen-$BINARYEN-$binaryen_host.tar.gz" | tar xz -C "$tools"
fi

cargo build --profile web --target wasm32-unknown-unknown
name=$(awk -F'"' '/^name = / { print $2; exit }' Cargo.toml)
rm -rf dist
mkdir dist
"$bindgen" --target web --no-typescript --out-dir dist --out-name game \
  "target/wasm32-unknown-unknown/web/$name.wasm"
# Only what Rust emits by default: --all-features also turns on what browsers don't have yet.
"$wasm_opt" -Oz --enable-bulk-memory --enable-bulk-memory-opt --enable-nontrapping-float-to-int \
  --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue \
  --enable-call-indirect-overlong -o dist/game.wasm dist/game_bg.wasm
mv dist/game.wasm dist/game_bg.wasm
cp web/index.html dist/
size=$(wc -c < dist/game_bg.wasm)
sed -i.bak "s/__WASM_BYTES__/$size/" dist/index.html && rm dist/index.html.bak
echo "dist/: $((size / 1024 / 1024)) MB of wasm, $(gzip -c dist/game_bg.wasm | wc -c | awk '{ printf "%.1f", $1 / 1048576 }') MB gzipped"
