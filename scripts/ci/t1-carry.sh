#!/usr/bin/env bash
# t1-carry (nan-033 ADR-001 #6303): may an earlier full T1 run stand in for this push? Two endings, both
# exit 0: `carry=<json>` in GITHUB_OUTPUT names one proven run, or nothing is written and T1 runs in full.
# Every doubt, error or time-out is the second. The only writer of that output.
# Env: T1_EVENT, T1_REF, T1_BASE, GH_TOKEN (step env); GITHUB_SHA, GITHUB_RUN_ID, GITHUB_RUN_ATTEMPT,
# GITHUB_OUTPUT, GITHUB_STEP_SUMMARY (runner); T1_CARRY_LIMIT_S can only lower the time limit (tests).
# No -e: every failure needs its own reason.
set -uo pipefail
dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/ci/gate-lib.sh
source "$dir/gate-lib.sh"
# shellcheck source=scripts/ci/change-base.sh
source "$dir/change-base.sh"

G=t1-carry
tmp=""
trap '[ -z "$tmp" ] || rm -rf "$tmp"' EXIT

# full_run <reason>: the reason may hold untrusted text.
full_run() {
  local r
  r="$(esc_path "${1:0:300}")"
  echo "$G: full run: $r"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    { printf 'No earlier run stands in for this one: `%s`\n' "${r//[\`|]/?}" >> "$GITHUB_STEP_SUMMARY"; } 2>/dev/null \
      || echo "warning: run summary not written"
  fi
  gate_pass "$G" "carried=false reason=$r"
}

[ "${T1_EVENT:-}" = push ] || full_run "event is not push"
[[ "${T1_BASE:-}" =~ ^[0-9a-f]{40}$ ]] || full_run "no base sha"
top="$(git rev-parse --show-toplevel 2>/dev/null)" || full_run "not a git work tree"
cd "$top" || full_run "not a git work tree"
head="$(git rev-parse HEAD 2>/dev/null)" || full_run "git rev-parse failed"
[ "${GITHUB_SHA:-}" = "$head" ] || full_run "GITHUB_SHA is not HEAD"
[ -n "${GITHUB_OUTPUT:-}" ] || full_run "GITHUB_OUTPUT unset"
for cmd in node timeout; do
  command -v "$cmd" >/dev/null 2>&1 || full_run "missing $cmd"
done

limit=120
if [[ "${T1_CARRY_LIMIT_S:-}" =~ ^([1-9]|[1-9][0-9]|1[01][0-9]|120)$ ]]; then limit="$T1_CARRY_LIMIT_S"; fi
# Nothing in the environment may change the rules or the repository that is asked.
unset T1_REGISTRY GH_REPO GH_HOST
tmp="$(mktemp -d)" || { tmp=""; full_run "mktemp failed"; }

# To a file, never $( ): a surviving child would keep the pipe open and the limit would not hold.
timeout --kill-after=5 "$limit" node "$dir/t1-carry.js" > "$tmp/result" &
pid=$!
wait "$pid"
rc=$?
# timeout leads its own process group. Once node has died on TERM, timeout returns without sending KILL,
# and a grandchild that ignores TERM would live on.
kill -KILL -- "-$pid" 2>/dev/null || :

case "$rc" in
  0) ;;
  124|137) full_run "lookup reached its time limit of $limit s" ;;
  *)
    line=""
    IFS= read -r line < "$tmp/result" || :
    full_run "${line:-lookup failed (exit $rc)}"
    ;;
esac

[ "$(($(wc -l < "$tmp/result")))" -eq 1 ] || full_run "lookup gave no single-line result"
# parseCarry is the only definition of the shape.
json="$(node -e '
  const c = require(process.argv[1]).parseCarry(require("fs").readFileSync(process.argv[2], "utf8"));
  if (!c) process.exit(1);
  console.log(JSON.stringify(c));' "$dir/t1-runs.js" "$tmp/result" 2>/dev/null)" || full_run "lookup result has a wrong shape"
{ printf 'carry=%s\n' "$json" >> "$GITHUB_OUTPUT"; } 2>/dev/null || full_run "cannot write GITHUB_OUTPUT"
echo "carry=$json"
gate_pass "$G" "carried=true $json"
