#!/usr/bin/env bash
# ci-pr: run every Linux T1 gate locally through `just`, never stopping early.
# Prints one row per gate; exits with the worst result (ERROR 2 > FAIL 1 > PASS/WARN 0).
set -uo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"

repo="$(git rev-parse --show-toplevel)" || { echo "T1-GATE ci-pr ERROR prereq not a git repository"; exit 2; }
cd "$repo"
need_cmd ci-pr just

dirty=false
[ -n "$(git status --porcelain)" ] && dirty=true

GATES=(
  tools-check t1-scope toolchain toolchain-guard rust-fmt rust-clippy build-release rust-test
  infra-smoke init-temp-home node-wiring-local parity-layer2 contract
  node-hook-client node-package node-zero-deps node-size node-audit-suites node-test-count
  node-wiring-e2e inference-sites size-ratchet deny ci-selftest one-method-guard negative-proof
)

export T1_OUT="$repo/target/t1-out"
logdir="$T1_OUT/ci-pr"
mkdir -p "$logdir"

rows=()
worst=0

# Record one row; fold rc into worst by precedence ERROR(2) > FAIL(1) > 0.
record() {
  local gate="$1" result="$2" rc="$3" detail="$4"
  rows+=("| $gate | $result | $rc | $(gh_escape "$detail") |")
  case "$rc" in
    0) ;;
    2) worst=2 ;;
    *) [ "$worst" -eq 2 ] || worst=1 ;;
  esac
}

# Classify a finished gate from its log (marker wins; else exit code).
classify() {
  local gate="$1" rc="$2" log="$3" markers line result detail name
  if [ "$gate" = "deny" ]; then
    markers="$(grep -E '^T1-GATE deny-' "$log" || true)"
  else
    markers="$(grep -E '^T1-GATE ' "$log" | tail -n 1 || true)"
  fi
  if [ -z "$markers" ]; then
    case "$rc" in
      0) result=PASS ;;
      2) result=ERROR ;;
      *) result=FAIL ;;
    esac
    record "$gate" "$result" "$rc" "no marker; log $log"
    return
  fi
  while IFS= read -r line; do
    # shellcheck disable=SC2086
    set -- $line
    result="${3:-FAIL}"
    detail="${line#T1-GATE }"
    if [ "$gate" = "deny" ]; then name="${2:-$gate}"; else name="$gate"; fi
    record "$name" "$result" "$rc" "$detail"
  done <<< "$markers"
}

for g in "${GATES[@]}"; do
  log="$logdir/$g.log"

  if [ "$g" = "node-wiring-e2e" ] && [ -z "${E2E_CERT_DIR:-}" ]; then
    if cert_out="$(just e2e-cert "$T1_OUT/e2e-cert" 2>"$logdir/e2e-cert.log")"; then
      E2E_CERT_DIR="$(printf '%s\n' "$cert_out" | tail -n 1)"
      export E2E_CERT_DIR
    else
      record node-wiring-e2e ERROR 2 "e2e-cert failed; log $logdir/e2e-cert.log"
      continue
    fi
  fi

  if [ "$g" = "negative-proof" ]; then
    scope_rc=0
    scope_out="$(just negative-proof-scope 2>&1)" || scope_rc=$?
    printf '%s\n' "$scope_out" > "$logdir/negative-proof-scope.log"
    if [ "$scope_rc" -ne 0 ]; then
      classify negative-proof-scope "$scope_rc" "$logdir/negative-proof-scope.log"
      continue
    fi
    if printf '%s\n' "$scope_out" | grep -q 'run=false'; then
      record negative-proof PASS 0 "no-op: no in-scope paths changed"
      continue
    fi
  fi

  echo "==> just $g" >&2
  rc=0
  just "$g" > "$log" 2>&1 || rc=$?
  if [ "$g" = "build-release" ] && [ "$rc" -eq 0 ]; then
    export UNIMATRIX_BINARY="$repo/target/release/unimatrix"
  fi
  case "$rc" in 0|1|2) ;; *) rc=1 ;; esac
  classify "$g" "$rc" "$log"
done

# The Linux T1 jobs of the architecture this machine does not have.
other_arch() {
  case "$(uname -m 2>/dev/null)" in
    x86_64) echo "every linux-arm64 job" ;;
    aarch64 | arm64) echo "every linux-x64 job" ;;
    *) echo "every linux-x64 and linux-arm64 job (unknown local architecture)" ;;
  esac
}

echo
echo "| gate | result | exit | detail |"
echo "|------|--------|------|--------|"
printf '%s\n' "${rows[@]}"
echo
if [ "$dirty" = true ]; then
  echo "DIRTY TREE: binary-verify ran with dirty=true"
fi
echo "t1-scope is information only: ci-pr runs every gate regardless"
echo "rustc pin: ${RUSTUP_TOOLCHAIN:-unset}; local node: $(node --version 2>/dev/null || echo missing)"
echo "NOT RUN LOCALLY (cite from T1 run via just t1-evidence):"
echo "  - node-hook-client Windows cells"
echo "  - node-wiring-e2e Windows cells"
echo "  - $(other_arch)"
echo "  - Node versions other than local $(node --version 2>/dev/null || echo node)"
echo "  - latency (report-only)"
echo "  - t1-verdict (needs-equality runs only in T1)"
echo "macOS cells are not part of T1: see just t1-macos-status"
exit "$worst"
