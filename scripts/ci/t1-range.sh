#!/usr/bin/env bash
# t1-range <from> <to> (nan-031 ADR-006 #6088): did code change between two commits?
# Prints NUL-separated code=true|false, then the deciding paths, raw. Exit 0, or 2 on error.
# Internal to t1-main-status.js and t1-source-io.js (nan-033 ADR-002 #6308): no recipe or workflow may
# call it, so it is no base override for the scope gate. Its SHAs come only from GitHub's run list and
# the commit under test. Uses the allowlist of <to>.
set -uo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"
# shellcheck source=scripts/ci/change-base.sh
source "$(dirname "${BASH_SOURCE[0]}")/change-base.sh"

G=t1-range
tmp=""
trap '[ -z "$tmp" ] || rm -rf "$tmp"' EXIT

[ "$#" -eq 2 ] || gate_error "$G" args "usage: t1-range.sh <from> <to>"
top="$(git rev-parse --show-toplevel 2>/dev/null)" || gate_error "$G" git "not a git work tree"
cd "$top" || gate_error "$G" git "not a git work tree"
for sha in "$1" "$2"; do
  [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || gate_error "$G" args "expected 40 lower-case hex digits"
  git cat-file -e "$sha^{commit}" 2>/dev/null || gate_error "$G" git "unknown commit $sha"
done

tmp="$(mktemp -d)" || { tmp=""; gate_error "$G" mktemp "mktemp failed"; }
# No allowlist at the tip leaves an empty file, which means code.
git show "$2:scripts/ci/noncode-paths.txt" > "$tmp/allow" 2>/dev/null || : > "$tmp/allow"
classify_range "$1" "$2" "$tmp/allow" "$tmp/paths"
case "$CL_KIND" in
  error) gate_error "$G" git "$CL_REASON" ;;
  # Empty is code=false here, unlike in t1-scope: the tip then has exactly the tested content.
  empty|non-code) printf 'code=false\0' ;;
  *) printf 'code=true\0'; cat "$tmp/paths" ;;
esac
exit 0
