#!/usr/bin/env bash
# release-gate-snapshot-slug-logic-test.sh (vnc-051, D-086): negative control for the snapshot
# gate. It sources the SHIPPED docker-http-posture-smoke.sh, whose sourced-guard stops before
# the Docker preflight, replaces docker() and the parent's vol() by stubs, and drives the real
# checks of snapshot-slug-lib.sh. Each red case breaks one expectation and must exit 1 with the
# text of that check. Run by hand; it needs no Docker, node or network. Prints every exit code.
#
# The child runs under `set -euo pipefail`, like the real smoke (#6452).

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SMOKE="${SCRIPT_DIR}/docker-http-posture-smoke.sh"

PASS=0
FAIL=0
pass() { PASS=$((PASS+1)); printf '  ok   (rc=%s, expected %s) %s\n' "$2" "$3" "$1"; }
oops() { FAIL=$((FAIL+1)); printf '  FAIL %s\n       %s\n' "$1" "$2"; }

GOOD_PATH=/data/archive/acme/20260101T000000.000Z
GOOD_ERR="Error: stub refusal text
  to repair it, run
    on this host:       sudo chown -h 65532:65532 '/data/x'
    for a container:    docker run --rm -v <mount>:/data busybox chown -h 65532:65532 '/data/x'
  <mount> is the volume name or host path behind /data, see docs/client-setup.md
  nothing was written"
GOOD_PLAN="Dry run: nothing was written.
  source store:  /data/.unimatrix/acme
  archive:       /data/archive
  snapshot:      $GOOD_PATH  (a real run uses its own timestamp)
Actions:
  copy the database to unimatrix.db (0600)
  rename a to b
Checks:
  ok       slug and store
  ok       caller is the server's user
  ok       vector directory
  ok       index files are regular files
  ok       store protection
  ok       archive permissions
  ok       free space"
REFUSED_PLAN="  refused  store protection: stub refusal text"
CALLER_PLAN="  refused  caller is the server's user: stub refusal text
  not determined  archive permissions"

# Child body. The stubs read what to answer from STUB_*. $CALLS records removals and repairs.
# shellcheck disable=SC2016  # expanded by the child
CHILD='
set -euo pipefail
source "$SMOKE"
IMAGE=stub-image
SNAP_ACTIVE=0
docker() {
  case "$*" in
    *"snapshot --slug"*--dry-run*)
      [ -z "$STUB_DRY_OUT" ] || printf "%s\n" "$STUB_DRY_OUT"
      [ -z "$STUB_DRY_ERR" ] || printf "%s\n" "$STUB_DRY_ERR" >&2
      [ "$STUB_DRY_CHANGES" = 0 ] || : >"$TMP/changed"
      return "$STUB_DRY_RC" ;;
    *"snapshot --slug"*)
      [ -z "$STUB_OUT" ] || printf "%s\n" "$STUB_OUT"
      [ -z "$STUB_ERR" ] || printf "%s\n" "$STUB_ERR" >&2
      [ "$STUB_CHANGES" = 0 ] || : >"$TMP/changed"
      return "$STUB_RC" ;;
    rm*|"volume rm"*|*chown*) printf "%s\n" "$*" >>"$CALLS"; return "$STUB_REPAIR_RC" ;;
  esac
}
export -f docker
vol() {
  case "$1" in
    sh)   if [ "${4:-}" = snapshot ]; then printf "%s" "$STUB_WRONG_COPY"; return; fi
          echo "listing of $VOL"; [ ! -e "$TMP/changed" ] || echo "new entry" ;;
    find) case "$*" in *-perm*) printf "%s" "$STUB_WRONG_MODE" ;; *) printf "%s" "$STUB_WRONG_OWNER" ;; esac ;;
    false) return 1 ;;
  esac
}
export CALLS STUB_REPAIR_RC
eval "$CASE"
echo CASE-DONE
'

# run_case <name> <green|red> <expected text, may be empty> <case body> [VAR=value ...]
run_case() {
  local name="$1" want="$2" text="$3" body="$4"; shift 4
  local base out rc
  base="$(mktemp -d)"
  # The smoke trap deletes both, and an unset SANDBOX turns a pass into rc 1 (#5616).
  mkdir "$base/tmp" "$base/sandbox"
  : >"$base/calls"
  out="$(
    env SMOKE="$SMOKE" TMP="$base/tmp" SANDBOX="$base/sandbox" KEEP=0 COMPOSE_UP=0 SNAP_UP=0 \
      CALLS="$base/calls" CASE="$body" STUB_OUT= STUB_ERR= STUB_RC=0 STUB_CHANGES=0 \
      STUB_DRY_OUT= STUB_DRY_ERR= STUB_DRY_RC=0 STUB_DRY_CHANGES=0 STUB_WRONG_COPY= \
      STUB_WRONG_MODE= STUB_WRONG_OWNER= STUB_REPAIR_RC=0 "$@" \
      bash -c "$CHILD" 2>&1
  )"
  rc=$?
  CASE_CALLS="$(cat "$base/calls")"
  rm -rf "$base"
  if [[ "$out" != *"$text"* ]]; then
    oops "$name" "expected '$text' (rc=$rc); out: $out"; return
  fi
  if [ "$want" = green ]; then
    if [ "$rc" -ne 0 ] || [[ "$out" != *CASE-DONE* ]]; then
      oops "$name" "expected rc=0, got rc=$rc; out: $out"; return
    fi
    pass "$name" "$rc" 0
  elif [ "$rc" -eq 0 ] || [[ "$out" == *CASE-DONE* ]]; then
    oops "$name" "expected a failure, got rc=$rc; out: $out"
  else
    pass "$name" "$rc" "not 0"
  fi
}

echo "== accepted snapshot =="
OK='expect_ok check'
run_case ok_green              green "" "$OK" STUB_OUT="$GOOD_PATH"
run_case ok_exit_1             red "check: exit 1, expected 0" "$OK" STUB_OUT="$GOOD_PATH" STUB_RC=1
run_case ok_shows_child_output red "words of the child" "$OK" STUB_RC=1 STUB_ERR="words of the child"
run_case ok_empty_stdout       red "check: stdout is not exactly one line" "$OK"
run_case ok_two_lines          red "check: stdout is not exactly one line" "$OK" STUB_OUT="$GOOD_PATH"$'\n'more
run_case ok_partial_path       red "check: stdout is not a snapshot path" "$OK" STUB_OUT="$GOOD_PATH.partial"
run_case ok_incomplete_copy    red "check: the copy does not hold the session" "$OK" STUB_OUT="$GOOD_PATH" STUB_WRONG_COPY="the copy does not hold the session"

echo "== modes and owners =="
run_case private_green green "" 'snap_private check'
run_case private_mode  red "check: not a 0600 file or 0700 directory: /data/archive/f" 'snap_private check' STUB_WRONG_MODE=/data/archive/f
run_case private_owner red "check: not owned by 65532:65532: /data/archive/f" 'snap_private check' STUB_WRONG_OWNER=/data/archive/f

echo "== refusal =="
NO='expect_refused check "-u 0" "stub refusal text"'
BAD=(STUB_ERR="$GOOD_ERR" STUB_RC=1 STUB_DRY_ERR="$GOOD_ERR" STUB_DRY_RC=1 STUB_DRY_OUT="$REFUSED_PLAN")
run_case refused_green            green "" "$NO" "${BAD[@]}"
run_case refused_exit_0           red "check: exit 0, expected the refusal (1)" "$NO" "${BAD[@]}" STUB_RC=0
run_case refused_docker_error     red "check: exit 125, expected the refusal (1)" "$NO" "${BAD[@]}" STUB_RC=125
run_case refused_stdout           red "check: a refused run wrote to stdout" "$NO" "${BAD[@]}" STUB_OUT="$GOOD_PATH"
run_case refused_other_text       red "stderr does not contain: stub refusal text" "$NO" "${BAD[@]}" STUB_ERR="Error: other"$'\n'"  nothing was written"
run_case refused_no_last_line     red "check: the last line is not 'nothing was written'" "$NO" "${BAD[@]}" STUB_ERR="Error: stub refusal text"
run_case refused_changed_listing  red "check: the command changed the volume" "$NO" "${BAD[@]}" STUB_CHANGES=1
run_case refused_dry_exit_0       red "check (dry run): exit 0, expected the refusal (1)" "$NO" "${BAD[@]}" STUB_DRY_RC=0
run_case refused_dry_other_reason red "check (dry run): stderr does not contain: Error: stub refusal text" "$NO" "${BAD[@]}" STUB_DRY_ERR="Error: other"
run_case refused_dry_changes      red "check (dry run): the command changed the volume" "$NO" "${BAD[@]}" STUB_DRY_CHANGES=1
run_case refused_caller_green     green "" "$NO" "${BAD[@]}" STUB_DRY_OUT="$CALLER_PLAN"
run_case refused_caller_judged    red "does not contain:   not determined  archive permissions" "$NO" "${BAD[@]}" STUB_DRY_OUT="${CALLER_PLAN/not determined/refused}"

echo "== repair =="
FIX="$NO; printed_repair check 'chown -h 65532:65532'"
run_case repair_green       green "" "$FIX" "${BAD[@]}"
[[ "$CASE_CALLS" == *"-v uni-snap-data-"*":/data busybox chown -h 65532:65532 /data/x"* ]] \
  || oops repair_runs_on_the_volume "calls: $CASE_CALLS"
run_case repair_missing     red "check: 0 printed repair commands, expected 1" "$FIX" "${BAD[@]}" STUB_DRY_ERR="Error: stub refusal text"
run_case repair_other       red "check: the printed repair is not: " "$FIX" "${BAD[@]}" STUB_DRY_ERR="${GOOD_ERR//chown -h /chown -hR }"
run_case repair_fails       red "check: the printed repair failed" "$FIX" "${BAD[@]}" STUB_REPAIR_RC=1
run_case no_repair_printed  red "check: stderr must not contain: chown" "$NO; no_repair check" "${BAD[@]}"

echo "== dry run =="
DRY='expect_dry_ok check'
run_case dry_green       green "" "$DRY" STUB_DRY_OUT="$GOOD_PLAN"
run_case dry_exit_1      red "check: exit 1, expected 0" "$DRY" STUB_DRY_OUT="$GOOD_PLAN" STUB_DRY_RC=1
run_case dry_check_lost  red "does not contain:   ok       free space" "$DRY" STUB_DRY_OUT="${GOOD_PLAN/ok       free space/}"
run_case dry_no_path     red "does not contain: snapshot: " "$DRY" STUB_DRY_OUT="${GOOD_PLAN/snapshot: /x}"
run_case dry_changes     red "check: the command changed the volume" "$DRY" STUB_DRY_OUT="$GOOD_PLAN" STUB_DRY_CHANGES=1

echo "== documented commands =="
DOC="$(mktemp)"
# shellcheck disable=SC2016  # literal Markdown
printf '%s\n' '<!-- smoke:good -->' '```bash' 'echo <slug> <volume>' '```' 'text' \
  '<!-- smoke:odd -->' '```bash' 'echo <something>' '```' >"$DOC"
run_case doc_green       green "acme uni-snap-data-" 'doc_repair good; cat "$TMP/snap.out"' SNAP_DOC="$DOC"
run_case doc_missing     red "AC-23: docs/client-setup.md has no block smoke:gone" 'doc_command gone' SNAP_DOC="$DOC"
run_case doc_placeholder red "AC-23: unknown placeholder in smoke:odd: <something>" 'doc_command odd' SNAP_DOC="$DOC"
rm -f "$DOC"

echo "== teardown after a failure inside the gate =="
# The removals must name the container and volume of the gate AND of the parent.
expect_removed() {
  local thing
  for thing in "rm -f -v uni-snap-" "volume rm uni-snap-data-" "rm -f -v uni-783-smoke-" "volume rm uni-783-data-"; do
    [[ "$CASE_CALLS" == *"$thing"* ]] || oops "$1: removes" "no '$thing' in: $CASE_CALLS"
  done
}
run_case teardown_fail red "FAIL: forced" 'snap_boot() { fail forced; }; snapshot_slug_gate'
expect_removed teardown_fail
# errexit inside a helper that uses the gate's volume as $VOL, or its container as $CNAME
run_case teardown_look red "" 'snap_boot() { snap_look false; }; snapshot_slug_gate'
expect_removed teardown_look
run_case teardown_client red "" 'snap_boot() { snap_client false; }; snapshot_slug_gate'
expect_removed teardown_client

echo
echo "release-gate-snapshot-slug-logic-test: ${PASS} passed, ${FAIL} failed"
[ "$FAIL" -eq 0 ]
