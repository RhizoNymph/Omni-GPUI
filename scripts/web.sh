#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
profile=${PROFILE:-dev}
dir=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/${profile/dev/debug}
cargo build --locked --lib --target wasm32-unknown-unknown --profile "$profile" "$@"
out="${OMNI_DIST:-dist}/web"
mkdir -p "$out"
flags=()
if [[ -n ${OMNI_GALLERY:-} ]]; then flags+=(--remove-name-section); fi
wasm-bindgen "${flags[@]}" --target web --out-dir "$out" --out-name omni "$dir/omni_gpui.wasm"
cp web/index.html assets/licenses/plex.txt "$out/"
