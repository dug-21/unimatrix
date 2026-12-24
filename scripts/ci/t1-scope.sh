#!/usr/bin/env bash
# t1-scope (nan-031 ADR-002 #6101): is the change set code (every gate runs) or non-code (none does)?
# Any doubt is code=true with exit 0. Exit 2 only if the outputs cannot be written.
# Env: T1_EVENT, T1_REF, T1_BEFORE (workflow env), GITHUB_OUTPUT (optional). No event: branch rules.
# Nothing can set the base or force non-code. Operates on the git repo containing the current directory.
set -uo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"
# shellcheck source=scripts/ci/change-base.sh
source "$(dirname "${BASH_SOURCE[0]}")/change-base.sh"

G=t1-scope
MAX_PATHS=50
paths=""
trap '[ -z "$paths" ] || rm -f "$paths"' EXIT

# emit <code> <base> <reason>: reason is fixed text and never contains a file name.
emit() {
  local out n=0 f
  out="$(printf 'code=%s\nbase=%s\nreason=%s' "$1" "$2" "$3")"
  printf '%s\n' "$out"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then
    printf '%s\n' "$out" >> "$GITHUB_OUTPUT" || gate_error "$G" output "cannot write GITHUB_OUTPUT"
  fi
  if [ -n "$paths" ]; then
    while IFS= read -r -d '' f; do
      n=$((n + 1))
      [ "$n" -gt "$MAX_PATHS" ] || echo "  path: $(esc_path "$f")"
    done < "$paths"
    [ "$n" -le "$MAX_PATHS" ] || echo "  ... and $((n - MAX_PATHS)) more"
  fi
  gate_pass "$G" "code=$1 base=$2 reason=$3"
}

top="$(git rev-parse --show-toplevel 2>/dev/null)" || emit true none "not a git work tree"
cd "$top" || emit true none "not a git work tree"
if [ -z "${T1_EVENT:-}" ] && [ -n "$(git status --porcelain 2>/dev/null)" ]; then
  echo "note: uncommitted changes are not classified"
fi

change_base "${T1_EVENT:-}" "${T1_REF:-}" "${T1_BEFORE:-}"
[ "$CB_KIND" = base ] || emit true none "$CB_REASON"
echo "base from: $CB_REASON"

paths="$(mktemp)" || { paths=""; emit true "$CB_BASE" "mktemp failed"; }
classify_range "$CB_BASE" HEAD scripts/ci/noncode-paths.txt "$paths"
[ "$CL_KIND" = non-code ] && emit false "$CB_BASE" "$CL_REASON"
emit true "$CB_BASE" "$CL_REASON"
