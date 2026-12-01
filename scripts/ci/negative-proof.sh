#!/usr/bin/env bash
# negative-proof (ADR-011 #6021, D-004/D-008/D-015): prove T1 turns red for the right reason.
#   (a)  corrupted MCP tools/call responses via the harness-side shim -> infra-smoke FAIL
#   (b1) extra <hash>/remote.json (ambiguous read-back)               -> init-temp-home FAIL read-back
#   (b2) install.json deleted                                         -> init-temp-home FAIL install-layout
# Each case: positive control (must PASS, else ERROR) -> injection -> fault-specific assertion.
# Injected run exiting 0 -> FAIL (exit 1). Failed control / wrong exit / missing signal -> ERROR (2).
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 2
# shellcheck source=scripts/ci/gate-lib.sh
source scripts/ci/gate-lib.sh

G=negative-proof
need_cmd "$G" just
need_cmd "$G" node
need_cmd "$G" python3
REAL="${UNIMATRIX_BINARY:-}"
[ -n "$REAL" ] || gate_error "$G" env "UNIMATRIX_BINARY unset"
[ -x "$REAL" ] || gate_error "$G" env "UNIMATRIX_BINARY not executable"
REAL="$(cd "$(dirname "$REAL")" && pwd)/$(basename "$REAL")"
[ -f "$(dirname "$REAL")/build-info.json" ] || gate_error "$G" env "build-info.json missing beside binary"

# Work dir must sit under os.tmpdir() (init-temp-home NFR-05): never RUNNER_TEMP.
W="$(mktemp -d "${TMPDIR:-/tmp}/np.XXXXXX")" || gate_error "$G" setup "mktemp failed"
trap 'rm -rf "$W"' EXIT
t0=$(date +%s)
results=()

last_marker() { grep '^T1-GATE ' "$1" 2>/dev/null | tail -n1; }
dump() {
  [ -f "$1" ] || return 0
  echo "---- last 40 lines of $(basename "$1") ----"
  tail -n 40 "$1" | while IFS= read -r l; do gh_escape "$l"; echo; done | sed 's/^T1-GATE /  T1-GATE /'
  echo "----"
}
proof_error() { local c="$1" why="$2" log="${3:-}"; [ -n "$log" ] && dump "$log"; echo "case $c: $why"; gate_error "$G" "$c" "$(gh_escape "$why")"; }
proof_fail()  { local c="$1" why="$2" log="${3:-}"; [ -n "$log" ] && dump "$log"; echo "case $c: $why"; gate_fail  "$G" "$c" "$(gh_escape "$why")"; }

# ---------------- case (a): MCP corruption ----------------
echo "case a: control (just infra-smoke, real binary)"
T1_OUT="$W/a-ctl" just infra-smoke > "$W/a-ctl.log" 2>&1; rc=$?
{ [ "$rc" -eq 0 ] && [[ "$(last_marker "$W/a-ctl.log")" == "T1-GATE infra-smoke PASS"* ]]; } \
  || proof_error a "control did not PASS (rc=$rc)" "$W/a-ctl.log"

echo "case a: injection (shim staged as UNIMATRIX_BINARY)"
mkdir -p "$W/np-bin" || proof_error a "cannot create np-bin"
cp scripts/ci/negative-proof/mcp-corrupt-shim.py "$W/np-bin/unimatrix" && chmod 0755 "$W/np-bin/unimatrix" \
  || proof_error a "cannot stage shim"
cp "$(dirname "$REAL")/build-info.json" "$W/np-bin/" || proof_error a "cannot copy build-info.json"
: > "$W/shim.log"
UNIMATRIX_BINARY="$W/np-bin/unimatrix" NEGATIVE_PROOF_REAL_BINARY="$REAL" NEGATIVE_PROOF_SHIM_LOG="$W/shim.log" \
  T1_OUT="$W/a-inj" just infra-smoke > "$W/a-inj.log" 2>&1; rc=$?
[ "$rc" -eq 0 ] && proof_fail a "injected run PASSED: MCP corruption not detected" "$W/a-inj.log"
[ "$rc" -eq 1 ] || proof_error a "injected run exit $rc (wrong-reason red)" "$W/a-inj.log"
[[ "$(last_marker "$W/a-inj.log")" == "T1-GATE infra-smoke FAIL"* ]] \
  || proof_error a "T1-GATE infra-smoke FAIL marker missing" "$W/a-inj.log"
fe="$(R="$W/a-inj/smoke-report.json" node -e '
const s = JSON.parse(require("fs").readFileSync(process.env.R, "utf8")).summary || {};
process.stdout.write(String((s.failed || 0) + (s.error || 0)));
' 2>/dev/null)" || proof_error a "smoke-report.json unreadable" "$W/a-inj.log"
[ "${fe:-0}" -ge 1 ] || proof_error a "no failed/errored test in smoke-report.json" "$W/a-inj.log"
n="$(grep -c . "$W/shim.log" 2>/dev/null || true)"
[ "${n:-0}" -ge 1 ] || proof_error a "shim log empty: shim never corrupted a tools/call" "$W/a-inj.log"
results+=("a PASS failed+error=$fe shim_corruptions=$n")

# ---------------- case (b) shared control ----------------
echo "case b: control (init-temp-home setup + verify)"
just init-temp-home-setup "$W/b-ctl" > "$W/b-ctl-setup.log" 2>&1 \
  || proof_error b "control setup did not PASS" "$W/b-ctl-setup.log"
just init-temp-home-verify "$W/b-ctl" > "$W/b-ctl.log" 2>&1; rc=$?
{ [ "$rc" -eq 0 ] && [[ "$(last_marker "$W/b-ctl.log")" == "T1-GATE init-temp-home PASS"* ]]; } \
  || proof_error b "control did not PASS (rc=$rc)" "$W/b-ctl.log"

# ---------------- case (b1): ambiguous read-back ----------------
echo "case b1: injection (extra <hash>/remote.json)"
just init-temp-home-setup "$W/b1" > "$W/b1-setup.log" 2>&1 || proof_error b1 "setup failed" "$W/b1-setup.log"
cr="$W/b1/home/.unimatrix"
fake=""
for _ in 1 2 3; do
  fake="$(python3 -c 'import secrets; print(secrets.token_hex(8))')"
  [ -e "$cr/$fake" ] || break
done
[ -n "$fake" ] && [ ! -e "$cr/$fake" ] || proof_error b1 "cannot pick unused fake hash"
mkdir -p "$cr/$fake" && echo '{}' > "$cr/$fake/remote.json" && chmod 600 "$cr/$fake/remote.json" \
  || proof_error b1 "cannot write fake remote.json"
c="$(find "$cr" -mindepth 2 -maxdepth 2 -name remote.json -type f | grep -c . || true)"
[ "$c" -eq 2 ] || proof_error b1 "expected 2 remote.json, found $c"
just init-temp-home-verify "$W/b1" > "$W/b1.log" 2>&1; rc=$?
[ "$rc" -eq 0 ] && proof_fail b1 "ambiguous read-back not detected" "$W/b1.log"
[ "$rc" -eq 1 ] || proof_error b1 "verify exit $rc (wrong-reason red)" "$W/b1.log"
{ [[ "$(last_marker "$W/b1.log")" == "T1-GATE init-temp-home FAIL read-back"* ]] && grep -q ambiguous "$W/b1.log"; } \
  || proof_error b1 "wrong reason (expected FAIL read-back ... ambiguous)" "$W/b1.log"
results+=("b1 PASS remote.json=2 FAIL read-back ambiguous")

# ---------------- case (b2): missing install.json ----------------
echo "case b2: injection (install.json deleted)"
just init-temp-home-setup "$W/b2" > "$W/b2-setup.log" 2>&1 || proof_error b2 "setup failed" "$W/b2-setup.log"
inst="$W/b2/home/.unimatrix/install.json"
[ -f "$inst" ] || proof_error b2 "install.json absent before injection (setup drift)"
rm -f "$inst"
[ ! -e "$inst" ] || proof_error b2 "install.json still present after delete"
just init-temp-home-verify "$W/b2" > "$W/b2.log" 2>&1; rc=$?
[ "$rc" -eq 0 ] && proof_fail b2 "missing install.json not detected" "$W/b2.log"
[ "$rc" -eq 1 ] || proof_error b2 "verify exit $rc (wrong-reason red)" "$W/b2.log"
[[ "$(last_marker "$W/b2.log")" == "T1-GATE init-temp-home FAIL install-layout"* ]] \
  || proof_error b2 "wrong reason (expected FAIL install-layout)" "$W/b2.log"
results+=("b2 PASS install.json absent FAIL install-layout")

wall=$(( $(date +%s) - t0 ))
echo "negative-proof results:"
for r in "${results[@]}"; do echo "  $r"; done
echo "wall_s=$wall"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  { echo "### negative-proof"; for r in "${results[@]}"; do echo "- $r"; done; echo "- wall_s=$wall"; } >> "$GITHUB_STEP_SUMMARY"
fi
gate_pass "$G" "a b1 b2 detected (wall_s=$wall)"
