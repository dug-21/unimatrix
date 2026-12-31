#!/usr/bin/env bash
# rust-test: workspace unit tests under nextest (profile ci) minus the validated
# quarantine, then doctests (ADR-007 #6023, D-032). Quarantine schema: top
# comment of scripts/ci/quarantine.js.
# Exit 0 PASS, 1 FAIL (test/build failures), 2 ERROR (config, prereq, timeout,
# nextest infrastructure).
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 2
# shellcheck source=scripts/ci/gate-lib.sh
source scripts/ci/gate-lib.sh

G=rust-test
CFG=scripts/ci/nextest.toml
Q="${QUARANTINE_FILE:-scripts/ci/quarantine.json}"
TMO="${CARGO_TEST_TIMEOUT_SECS:-1200}"
TARGET="${CARGO_TARGET_DIR:-target}"
OUT="${T1_OUT:-$PWD/target/t1-out}/rust-test"

need_cmd "$G" cargo
need_cmd "$G" node
need_cmd "$G" timeout
need_cmd "$G" setsid
# The snapshot tests trace system calls, one of them as root. They fail, never skip (vnc-051).
need_cmd "$G" strace
[ "$(id -u)" -eq 0 ] || sudo -n true >/dev/null 2>&1 ||
  gate_error "$G" prereq "passwordless sudo missing (AC-49)"
cargo nextest --version >/dev/null 2>&1 || gate_error "$G" prereq "cargo-nextest missing"

# Match the clippy/build env so the build cache is shared.
export ORT_LIB_LOCATION="${ORT_LIB_LOCATION:-/usr/local/lib}"
export ORT_PREFER_DYNAMIC_LINK=1
[ -e "$ORT_LIB_LOCATION/libonnxruntime.so" ] ||
  gate_error "$G" prereq "ORT missing: $(gh_escape "$ORT_LIB_LOCATION")/libonnxruntime.so"

mkdir -p "$OUT" || gate_error "$G" prereq "cannot create $(gh_escape "$OUT")"

# classify_rc <rc>: mirrors classifyNextestExit in quarantine.js.
classify_rc() {
  case "$1" in
    0) echo ok ;;
    100 | 101) echo FAIL ;;
    *) echo ERROR ;;
  esac
}

NX=(--workspace --profile ci --config-file "$CFG")

# 1. List (builds test binaries). A compile error is a finding.
if ! cargo nextest list "${NX[@]}" --message-format json >"$OUT/list.json" 2>"$OUT/list.err"; then
  tail -50 "$OUT/list.err"
  gate_fail "$G" build "test build failed"
fi

# 2. Quarantine validation: before any test runs.
if ! node scripts/ci/quarantine.js validate "$Q" "$OUT/list.json" >"$OUT/q.txt"; then
  cat "$OUT/q.txt"
  gate_error "$G" quarantine "invalid quarantine.json"
fi
FILTER="$(sed -n 's/^FILTERSET //p' "$OUT/q.txt")"
QCOUNT="$(sed -n 's/^quarantined=//p' "$OUT/q.txt")"
[ -n "$FILTER" ] || gate_error "$G" quarantine "no filterset produced"

# 3. Serial override validation (D-032): every filter matches >= 1 test.
node scripts/ci/quarantine.js overrides "$CFG" >"$OUT/ov.json" ||
  { cat "$OUT/ov.json"; gate_error "$G" overrides "nextest.toml unparsable"; }
mapfile -t OVS < <(node -e '
  for (const o of require(process.argv[1])) console.log(Buffer.from(o.filter).toString("base64"));
' "$OUT/ov.json") || gate_error "$G" overrides "cannot read override list"
for enc in "${OVS[@]}"; do
  filt="$(base64 -d <<<"$enc")"
  cargo nextest list "${NX[@]}" -E "$filt" --message-format json >"$OUT/ov-list.json" 2>>"$OUT/list.err" ||
    gate_error "$G" overrides "nextest list failed for $(gh_escape "$filt")"
  n="$(node scripts/ci/quarantine.js count <"$OUT/ov-list.json")" ||
    gate_error "$G" overrides "cannot count tests for $(gh_escape "$filt")"
  [ "${n:-0}" -ge 1 ] || gate_error "$G" overrides "serial filter matches 0 tests: $(gh_escape "$filt")"
done

# 4. Run. rc must be cargo's own, never a pipeline's.
start=$(date +%s)
log="$OUT/nextest.log"
rm -f "$TARGET/nextest/ci/junit.xml"
setsid -w timeout "$TMO" cargo nextest run "${NX[@]}" --no-fail-fast -E "$FILTER" >"$log" 2>&1
rc=$?
tail -60 "$log"
if [ "$rc" -eq 124 ]; then
  gate_error "$G" timeout "whole-run timeout ${TMO}s"
fi
fail_tests=0
case "$(classify_rc "$rc")" in
  ok) ;;
  FAIL) fail_tests=1 ;;
  *) gate_error "$G" nextest "nextest infrastructure exit $rc" ;;
esac

# 5. Doctests (not quarantinable).
dlog="$OUT/doc.log"
setsid -w timeout "$TMO" cargo test --workspace --doc >"$dlog" 2>&1
drc=$?
tail -30 "$dlog"
[ "$drc" -ne 124 ] || gate_error "$G" timeout "doctest timeout ${TMO}s"
fail_doc=0
[ "$drc" -eq 0 ] || fail_doc=1

[ -f "$TARGET/nextest/ci/junit.xml" ] || gate_error "$G" junit "junit.xml missing"

if [ "$fail_tests" -ne 0 ] || [ "$fail_doc" -ne 0 ]; then
  gate_fail "$G" tests "nextest rc=$rc doc rc=$drc (see $(gh_escape "$log"))"
fi
gate_pass "$G" "quarantined=${QCOUNT:-0} wall_s=$(($(date +%s) - start))"
