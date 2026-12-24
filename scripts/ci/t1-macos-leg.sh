#!/usr/bin/env bash
# t1-macos-leg <node> (nan-031 ADR-001 #6094): the macOS suites for one Node version, in order,
# continuing after a failure. Stops itself after 270 s, inside the 5 min step limit. Each suite's
# outcome (success | failure | not-run) is written as soon as it is known; a killed leg leaves the
# rest empty. Exit 1 if a suite failed, 2 on a wrong Node version or a suite that could not run.
# macOS system bash is 3.2.
set -uo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"

G=t1-macos-leg
LIMIT_S=270
want="${1:-}"
case "$want" in ''|*[!0-9]*) gate_error "$G" args "usage: t1-macos-leg.sh <node major version>" ;; esac
need_cmd "$G" node
need_cmd "$G" just
found="$(node --version)" || gate_error "$G" node "node --version failed"
major="${found#v}"
major="${major%%.*}"
[ "$major" = "$want" ] || gate_error "$G" node "wanted $want found $found"

suites="node-hook-client node-package"
case "$want" in 20|24) suites="$suites node-wiring-e2e" ;; esac

end=$(($(date +%s) + LIMIT_S))
export T1_DEADLINE_EPOCH_MS="${end}000"

# out <suite> <value>
out() {
  echo "$1=$2"
  [ -z "${GITHUB_OUTPUT:-}" ] || echo "$1=$2" >> "$GITHUB_OUTPUT" || gate_error "$G" output "cannot write GITHUB_OUTPUT"
}

failed=""
notrun=""
for suite in $suites; do
  if [ "$(date +%s)" -ge "$end" ]; then
    out "$suite" not-run
    notrun="$notrun $suite"
    continue
  fi
  if [ "$suite" = node-wiring-e2e ] && [ -z "${E2E_CERT_DIR:-}" ]; then
    # A setup fault is not a test failure.
    if cert="$(just e2e-cert "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/e2e-cert")"; then
      E2E_CERT_DIR="$(printf '%s\n' "$cert" | tail -n 1)"
      export E2E_CERT_DIR
    else
      out "$suite" not-run
      notrun="$notrun $suite"
      continue
    fi
  fi
  if just "$suite"; then
    out "$suite" success
  else
    out "$suite" failure
    failed="$failed $suite"
  fi
done

[ -z "$failed" ] || gate_fail "$G" suites "node=$want failed:$failed${notrun:+ not-run:$notrun}"
[ -z "$notrun" ] || gate_error "$G" not-run "node=$want$notrun"
gate_pass "$G" "node=$want"
