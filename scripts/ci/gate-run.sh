#!/usr/bin/env bash
# gate-run.sh <gate> <cmd...>: run one command as a T1 gate under the ADR-010 contract.
# Missing command -> ERROR (2); command exit 0 -> PASS; any other exit -> FAIL (1).
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"
[ $# -ge 2 ] || gate_error "${1:-gate-run}" args "usage: gate-run.sh <gate> <cmd...>"
need_cmd "$1" "$2"
"${@:2}"
rc=$?
[ "$rc" -eq 0 ] && gate_pass "$1"
gate_fail "$1" exit "rc=$rc"
