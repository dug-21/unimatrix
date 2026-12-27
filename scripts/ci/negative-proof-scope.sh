#!/usr/bin/env bash
# negative-proof-scope (ADR-011 #6021): decide whether the negative proof must run.
# base = change_base (merge-base with origin/main, or event.before on a main push); diff --no-renames
# over the :(glob) pathspecs in negative-proof-paths.txt. Any evaluation error -> run=true
# (fail-safe). Never exits non-zero for evaluation errors.
# Env: NP_EVENT, NP_REF, NP_BEFORE (workflow env), GITHUB_OUTPUT (optional).
# Operates on the git repo containing the current directory.
set -uo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"
# shellcheck source=scripts/ci/change-base.sh
source "$(dirname "${BASH_SOURCE[0]}")/change-base.sh"

emit() {
  echo "run=$1"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then echo "run=$1" >> "$GITHUB_OUTPUT"; fi
  echo "reason: $(gh_escape "$2")"
}
fail_safe() {
  emit true "$1"
  echo "T1-GATE negative-proof-scope PASS run=true (fail-safe: $(gh_escape "$1"))"
  exit 0
}

top="$(git rev-parse --show-toplevel 2>/dev/null)" || fail_safe "not a git work tree"
cd "$top" || fail_safe "cannot cd to repo root"
P=scripts/ci/negative-proof-paths.txt
read_path_specs "$P" || fail_safe "$MP_REASON"

# Own policy, on purpose not the same as t1-scope.sh: a dispatch diffs against the merge-base
# (a no-op on main) and an empty diff is run=false. t1-scope.sh treats both as code.
ev="${NP_EVENT:-}"
[ "$ev" = workflow_dispatch ] && ev=""
change_base "$ev" "${NP_REF:-}" "${NP_BEFORE:-}"
[ "$CB_KIND" = base ] || fail_safe "$CB_REASON"
base="$CB_BASE"

tmp=""
trap '[ -z "$tmp" ] || rm -f "$tmp"' EXIT
tmp="$(mktemp)" || { tmp=""; fail_safe "mktemp failed"; }
match_paths "$P" "$base" HEAD "$tmp"
case "$MP_KIND" in
  hit|none) ;;
  error) fail_safe "$MP_REASON" ;;
  *) fail_safe "unexpected match result" ;;
esac

echo "base: $base"
echo "patterns:"
for s in "${MP_SPECS[@]}"; do echo "  pattern: $(gh_escape "$s")"; done

if [ "$MP_KIND" = none ]; then
  emit false "0 machinery paths"
  echo "T1-GATE negative-proof PASS no-op (base=$base, 0 machinery paths)"
  exit 0
fi

echo "changed machinery paths:"
while IFS= read -r -d '' l; do
  echo "  path: $(esc_path "$l")"
done < "$tmp"
emit true "$(count_names "$tmp") machinery paths"
echo "T1-GATE negative-proof-scope PASS run=true"
exit 0
