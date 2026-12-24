#!/usr/bin/env bash
# ci-machinery (nan-031 D-033, nan-025 ADR-014 #6103): did this branch change the CI machinery?
# Prints NUL-separated state (changed | unchanged | unknown), base, reason, then the changed files,
# raw. Always exits 0. Read by t1-evidence.js only; no recipe. The path list is ALWAYS_CODE.
set -uo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"
# shellcheck source=scripts/ci/change-base.sh
source "$(dirname "${BASH_SOURCE[0]}")/change-base.sh"

files=""
trap '[ -z "$files" ] || rm -f "$files"' EXIT

emit() {
  printf '%s\0' "$1" "$2" "$3"
  [ "$1" != changed ] || cat "$files"
  exit 0
}

top="$(git rev-parse --show-toplevel 2>/dev/null)" || emit unknown "" "not a git work tree"
cd "$top" || emit unknown "" "not a git work tree"
main_ref="refs/remotes/origin/$T1_MAIN"
git rev-parse --verify -q "$main_ref^{commit}" >/dev/null 2>&1 || emit unknown "" "origin/$T1_MAIN unavailable"
base="$(git merge-base "$main_ref" HEAD 2>/dev/null)" || emit unknown "" "no merge-base"
[ "$base" != "$(git rev-parse HEAD 2>/dev/null)" ] || emit unknown "$base" "HEAD is already on $T1_MAIN"

files="$(mktemp)" || { files=""; emit unknown "$base" "mktemp failed"; }
specs=()
for p in "${ALWAYS_CODE[@]}"; do specs+=(":(glob)$p"); done
change_names "$base" HEAD -- "${specs[@]}" > "$files" 2>/dev/null || emit unknown "$base" "git diff failed"
[ -s "$files" ] || emit unchanged "$base" ""
emit changed "$base" ""
