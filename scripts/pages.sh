#!/usr/bin/env bash
# Build the optimized browser host once for all gallery routes.
set -euo pipefail
cd "$(dirname "$0")/.."
export OMNI_GALLERY=1 PROFILE=release OMNI_DIST=target/pages-runtime
export CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_STRIP=debuginfo
export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/omni"
bash scripts/web.sh
python3 scripts/pages.py
