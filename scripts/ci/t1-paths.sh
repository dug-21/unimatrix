#!/usr/bin/env bash
# t1-paths <list-name> <base> <head> (nan-033 ADR-004 #6278, ADR-005 #6309): did a path of this list
# change between two commits? Prints NUL-separated hit=true|false, then the matching paths, raw.
# Exit 0, or 2 on error. Internal to t1-source-io.js: no recipe or workflow may call it.
# Uses the list of <head>. A missing list is an error: a failure must never read as "not touched".
set -uo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"
# shellcheck source=scripts/ci/change-base.sh
source "$(dirname "${BASH_SOURCE[0]}")/change-base.sh"

G=t1-paths
tmp=""
trap '[ -z "$tmp" ] || rm -rf "$tmp"' EXIT

[ "$#" -eq 3 ] || gate_error "$G" args "usage: t1-paths.sh <list-name> <base> <head>"
case "$1" in
  negative-proof-paths.txt|rust-cache-paths.txt) ;;
  *) gate_error "$G" args "unknown list" ;;
esac
top="$(git rev-parse --show-toplevel 2>/dev/null)" || gate_error "$G" git "not a git work tree"
cd "$top" || gate_error "$G" git "not a git work tree"
for sha in "$2" "$3"; do
  [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || gate_error "$G" args "expected 40 lower-case hex digits"
  git cat-file -e "$sha^{commit}" 2>/dev/null || gate_error "$G" git "unknown commit $sha"
done

tmp="$(mktemp -d)" || { tmp=""; gate_error "$G" mktemp "mktemp failed"; }
# Not `git show`: for a directory of that name it prints a listing, which would read as patterns.
git cat-file blob "$3:scripts/ci/$1" > "$tmp/list" 2>/dev/null || gate_error "$G" list "cannot read the list"
match_paths "$tmp/list" "$2" "$3" "$tmp/paths"
case "$MP_KIND" in
  none) printf 'hit=false\0' || gate_error "$G" output "write failed" ;;
  hit) { printf 'hit=true\0' && cat "$tmp/paths"; } || gate_error "$G" output "write failed" ;;
  *) gate_error "$G" list "$MP_REASON" ;;
esac
exit 0
