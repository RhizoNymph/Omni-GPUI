#!/usr/bin/env bash
# Local tests never open a native window. --hosts also drives isolated GUI tests.
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in
  ""|--hosts) ;;
  *) echo "Usage: scripts/check.sh [--hosts]" >&2; exit 2 ;;
esac
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-targets
scripts/prove.sh
for app in studio inbox gridshift parcel letterpress relay pulse; do cargo xtask plan --app "$app" >/dev/null; done
if [[ ${1:-} == --hosts ]]; then
  for app in studio inbox; do
    ABI=arm64-v8a cargo xtask dist --app "$app" --targets all
    ABI=x86_64 cargo xtask dist --app "$app" --targets android
    OMNI_TEST_APP=$app python3 tests/desktop.py
    OMNI_TEST_APP=$app python3 tests/android.py
  done
  node tests/web.cjs
fi
