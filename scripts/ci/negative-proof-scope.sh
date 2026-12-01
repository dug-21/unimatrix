#!/usr/bin/env bash
# negative-proof-scope (ADR-011 #6021): decide whether the negative proof must run.
# base = merge-base origin/main HEAD (or event.before on a main push); diff --no-renames
# over the :(glob) pathspecs in negative-proof-paths.txt. Any evaluation error -> run=true
# (fail-safe). Never exits non-zero for evaluation errors.
# Env: NP_EVENT, NP_REF, NP_BEFORE (workflow env), GITHUB_OUTPUT (optional).
# Operates on the git repo containing the current directory.
set -uo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"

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
[ -r "$P" ] || fail_safe "path file unreadable"

specs=()
while IFS= read -r line || [ -n "$line" ]; do
  line="$(sed 's/^[[:space:]]*//; s/[[:space:]]*$//' <<<"$line")"
  case "$line" in ''|'#'*) continue ;; esac
  specs+=(":(glob)$line")
done < "$P"
[ "${#specs[@]}" -gt 0 ] || fail_safe "empty path file"

ZERO=0000000000000000000000000000000000000000
if [ "${NP_REF:-}" = refs/heads/main ] && [ "${NP_EVENT:-}" = push ]; then
  base="${NP_BEFORE:-}"
  { [ -n "$base" ] && [ "$base" != "$ZERO" ]; } || fail_safe "no before sha on main push"
  git cat-file -e "$base^{commit}" 2>/dev/null || fail_safe "before sha not present"
else
  git rev-parse --verify -q origin/main >/dev/null || fail_safe "origin/main unavailable (shallow clone?)"
  base="$(git merge-base origin/main HEAD 2>/dev/null)" || fail_safe "no merge-base"
  [ -n "$base" ] || fail_safe "empty merge-base"
fi

changed="$(git diff --name-only --no-renames "$base" HEAD -- "${specs[@]}")" || fail_safe "git diff failed"

echo "base: $base"
echo "patterns:"
for s in "${specs[@]}"; do echo "  pattern: $(gh_escape "$s")"; done

if [ -z "$changed" ]; then
  emit false "0 machinery paths"
  echo "T1-GATE negative-proof PASS no-op (base=$base, 0 machinery paths)"
  exit 0
fi

echo "changed machinery paths:"
n=0
while IFS= read -r l; do
  echo "  path: $(gh_escape "$l")"
  n=$((n + 1))
done <<<"$changed"
emit true "$n machinery paths"
echo "T1-GATE negative-proof-scope PASS run=true"
exit 0
