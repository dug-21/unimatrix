#!/usr/bin/env bash
# release-gate-credentials-logic-test.sh — logic test for credential gate 1's checks of the
# container log (#1211). It sources the SHIPPED docker-http-posture-smoke.sh, whose
# sourced-guard stops before the Docker preflight, and drives the real credential_gates with
# docker/vol/observe_status overridden IN THIS HARNESS (#5258). No Docker, node or network.
#
# Two properties make the leak cases fail on the pre-#1211 code; keep both (#6446):
#   - the child runs under `set -euo pipefail`, like the real smoke;
#   - bulk output FOLLOWS the planted token, and the refusal line comes last.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SMOKE="${SCRIPT_DIR}/docker-http-posture-smoke.sh"
GATE1_PASS="PASS credential gate 1"
ALL_PASS="PASS credential gate 3"
# Planted, fake tokens.
HOST_TOKEN="$(printf 'a1%.0s' {1..32})"
SCOPED_TOKEN="$(printf 'b2%.0s' {1..32})"

PASS=0
FAIL=0
pass() { PASS=$((PASS+1)); printf '  ok   %s\n' "$1"; }
oops() { FAIL=$((FAIL+1)); printf '  FAIL %s\n       %s\n' "$1" "$2"; }

# Child body: source the shipped smoke, override the external commands, run the gates.
# STUB_LOG is an ordered list of: host | scoped | bulk | refusal.
# shellcheck disable=SC2016  # expanded by the child
CHILD='
set -euo pipefail
source "$SMOKE"
emit_log() {
  local item i
  for item in $STUB_LOG; do
    case "$item" in
      host)    printf "DEBUG token=%s\n" "$HOST_TOKEN" ;;
      scoped)  printf "DEBUG token=%s\n" "$SCOPED_TOKEN" ;;
      refusal) printf "WARN host token refused for project \x27test-slug\x27\n" ;;
      bulk)    for ((i = 0; i < 5000; i++)); do
                 printf "INFO request %d served with an ordinary log line of output\n" "$i"
               done ;;
    esac
  done
}
docker() {
  case "$*" in
    logs*)                emit_log; return "$STUB_LOGS_RC" ;;
    *rotate-host-token*)  : > "$TMP/rotated" ;;
    *client-bundle*)      printf "root-token" ;;
  esac
}
bundle_field() { cat; }
vol() {
  case "$1" in
    cat)       printf "%s\n" "$HOST_TOKEN" ;;
    sha256sum) if [ -e "$TMP/rotated" ]; then echo new; else echo old; fi ;;
    stat)      echo 65532:600 ;;
  esac
}
observe_status() { if [ "$2" = "$HOST_TOKEN" ]; then printf 401; else printf 204; fi; }
if [ "$STUB_LEAK_GREP_RC" != 0 ]; then
  # Only the leak check passes patterns with -e.
  grep() {
    local a
    for a in "$@"; do [ "$a" != "-e" ] || return "$STUB_LEAK_GREP_RC"; done
    command grep "$@"
  }
fi
credential_gates test-slug /data/hash "$SCOPED_ARG"
'

# run_case <name> <green|red> <expected text> <log order> [VAR=value ...]
run_case() {
  local name="$1" want="$2" text="$3" order="$4"; shift 4
  local base out rc shown
  base="$(mktemp -d)"
  # Own TMP and SANDBOX: the smoke's exit trap deletes both, and an unset SANDBOX turns a
  # pass into rc 1 (#5616).
  mkdir "$base/tmp" "$base/sandbox"
  out="$(
    env SMOKE="$SMOKE" TMP="$base/tmp" SANDBOX="$base/sandbox" KEEP=0 COMPOSE_UP=0 \
      HOST_TOKEN="$HOST_TOKEN" SCOPED_TOKEN="$SCOPED_TOKEN" SCOPED_ARG="$SCOPED_TOKEN" \
      STUB_LOG="$order" STUB_LOGS_RC=0 STUB_LEAK_GREP_RC=0 "$@" \
      bash -c "$CHILD" 2>&1
  )"
  rc=$?
  rm -rf "$base"
  shown="${out//$HOST_TOKEN/<host token>}"
  shown="${shown//$SCOPED_TOKEN/<scoped token>}"

  # In every case: a token in the smoke output would reach the CI job log.
  if [ "$shown" != "$out" ]; then
    oops "$name" "a planted token was printed; out: $shown"; return
  fi
  if [[ "$out" != *"$text"* ]]; then
    oops "$name" "expected '$text' (rc=$rc); out: $shown"; return
  fi
  if [ "$want" = green ]; then
    if [ "$rc" -ne 0 ] || [[ "$out" != *"$ALL_PASS"* ]]; then
      oops "$name" "expected rc=0 and '$ALL_PASS', got rc=$rc; out: $shown"; return
    fi
  elif [ "$rc" -ne 1 ] || [[ "$out" == *"$GATE1_PASS"* ]]; then
    oops "$name" "expected rc=1 without '$GATE1_PASS', got rc=$rc; out: $shown"; return
  fi
  pass "$name"
}

echo "== credential gate 1: container log checks =="

LEAK="a token appears in the container log"
run_case test_scoped_token_leak_then_bulk_red  red   "$LEAK" "scoped bulk refusal"
run_case test_host_token_leak_then_bulk_red    red   "$LEAK" "host bulk refusal"
run_case test_no_leak_bulk_green               green "$GATE1_PASS" "bulk refusal"
run_case test_refusal_line_then_bulk_green     green "$GATE1_PASS" "refusal bulk"
run_case test_docker_logs_fails_red            red   "docker logs failed" "bulk refusal" STUB_LOGS_RC=1
run_case test_refusal_line_absent_red          red   "refused host token was not logged" "bulk"
run_case test_empty_scoped_token_red           red   "empty scoped token" "bulk refusal" SCOPED_ARG=
run_case test_leak_grep_error_red              red   "token-leak grep failed (rc=2)" "bulk refusal" STUB_LEAK_GREP_RC=2

echo
echo "release-gate-credentials-logic-test: ${PASS} passed, ${FAIL} failed"
[ "$FAIL" -eq 0 ]
