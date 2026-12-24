#!/usr/bin/env bash
# t1-prune-noncode (nan-031 ADR-003 #6099): delete allowlisted non-code files before a gate runs, so
# a gate that needs one by name fails in its own PR. Checks the whole list first: if the allowlist is
# invalid or matches a file under CODE_ROOTS, nothing is deleted (exit 2). Files are marked
# skip-worktree, so `git status` stays clean. Runs on Linux, Windows and macOS: bash 3.2.
set -uo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"
# shellcheck source=scripts/ci/change-base.sh
source "$(dirname "${BASH_SOURCE[0]}")/change-base.sh"

G=t1-prune-noncode
MAX_PATHS=20

# Both are needed: dev shells and tools often export CI=true, only a GitHub runner sets the other.
if [ "${CI:-}" != true ] || [ "${GITHUB_ACTIONS:-}" != true ]; then
  gate_error "$G" guard "refusing: deletes work-tree files, needs CI=true and GITHUB_ACTIONS=true"
fi
top="$(git rev-parse --show-toplevel 2>/dev/null)" || gate_error "$G" git "not a git work tree"
cd "$top" || gate_error "$G" git "cannot cd to repo root"
read_noncode_patterns scripts/ci/noncode-paths.txt || gate_error "$G" allowlist "allowlist $NC_ERROR; nothing deleted"

list="$(mktemp)" || gate_error "$G" tmp "mktemp failed"
trap 'rm -f "$list"' EXIT
specs=()
for p in "${NC_PATTERNS[@]}"; do specs+=(":(glob)$p"); done
git ls-files -z -- "${specs[@]}" > "$list" || gate_error "$G" git "git ls-files failed"

total=0
bad=0
while IFS= read -r -d '' f; do
  total=$((total + 1))
  for root in "${CODE_ROOTS[@]}"; do
    case "$f" in
      "$root"*)
        bad=$((bad + 1))
        [ "$bad" -gt "$MAX_PATHS" ] || echo "  code file matched: $(esc_path "$f")"
        break ;;
    esac
  done
done < "$list"
[ "$bad" -eq 0 ] || gate_error "$G" code-root "allowlist matches $bad file(s) under a code root; nothing deleted"
[ "$total" -gt 0 ] || gate_warn "$G" empty "pruned=0"

git update-index -z --skip-worktree --stdin < "$list" || gate_error "$G" index "git update-index failed"
xargs -0 rm -f -- < "$list" || gate_error "$G" delete "rm failed"
gate_pass "$G" "pruned=$total"
