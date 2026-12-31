#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
check() {
  local answer
  answer=$(z3 -T:15 "proofs/$1.smt2")
  printf '%s\n%s\n' "$1" "$answer"
  [[ "$answer" == "$2" ]]
}
check delivery $'unsat\nunsat'
check scale unsat
