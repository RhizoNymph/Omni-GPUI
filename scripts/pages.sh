#!/usr/bin/env bash
# Build the optimized browser host once for all gallery routes.
set -euo pipefail
cd "$(dirname "$0")/.."
export OMNI_GALLERY=1 PROFILE=release OMNI_DIST=target/pages-runtime
export CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_STRIP=debuginfo
export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/omni"
bash scripts/web.sh
cargo build --release --locked --target wasm32-unknown-unknown -p gallery-web
wasm-bindgen --target web --remove-name-section --out-name compact --out-dir "$OMNI_DIST/web" \
    "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/gallery_web.wasm"
cp web/{light.js,light.css} "$OMNI_DIST/web/"
python3 scripts/pages.py
