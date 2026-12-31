#!/usr/bin/env bash
# Publish a clean, already-pushed main commit. Keep generated files out of main.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $(git branch --show-current) != main || -n $(git status --porcelain) ]]; then
  echo "Run from a clean main branch." >&2
  exit 1
fi
git fetch --no-tags origin main
if [[ $(git rev-parse FETCH_HEAD) != $(git rev-parse HEAD) ]]; then
  echo "Push or synchronize main before publishing." >&2
  exit 1
fi
scripts/pages.sh
site="$PWD/target/pages/Omni-GPUI"
# Use a separate index so publication cannot stage files in the source checkout.
scratch=$(mktemp -d)
trap 'rm -f "$scratch/index" "$scratch/index.lock"; rmdir "$scratch"' EXIT
tree=$(
  export GIT_INDEX_FILE="$scratch/index"
  export GIT_DIR="$(git rev-parse --absolute-git-dir)"
  export GIT_WORK_TREE="$site"
  cd "$site"
  git read-tree --empty
  git add --force --all -- .
  git write-tree
)
parent=()
if [[ -n $(git ls-remote --heads origin refs/heads/gh-pages) ]]; then
  git fetch --no-tags origin gh-pages
  parent=(-p "$(git rev-parse FETCH_HEAD)")
  if [[ $(git rev-parse 'FETCH_HEAD^{tree}') == "$tree" ]]; then
    echo "Published site is already current."
    exit 0
  fi
fi
commit=$(git commit-tree "$tree" "${parent[@]}" -m "Publish documentation and gallery from $(git rev-parse --short HEAD)")
git push origin "$commit:refs/heads/gh-pages"
