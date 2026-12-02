#!/usr/bin/env bash
# infra-smoke: native infra-001 pytest against the build-once binary (D-009, ADR-008).
#   infra-smoke.sh                  -> gate infra-smoke, `-m $INFRA_SMOKE_MARK` (+ deselect file)
#   infra-smoke.sh --suites "a b"   -> gate infra-suite, the named suites in full
# binary-verify runs as the recipe dependency; this script never builds and never uses docker.
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 2
ROOT=$(pwd)
# shellcheck source=scripts/ci/gate-lib.sh
source scripts/ci/gate-lib.sh

GATE=infra-smoke
SUITES=""
if [ "${1:-}" = --suites ]; then
  GATE=infra-suite
  SUITES="${2:-}"
  [ -n "$SUITES" ] || gate_error "$GATE" usage "--suites requires a value"
fi

need_cmd "$GATE" python3
need_cmd "$GATE" node
[ -n "${UNIMATRIX_BINARY:-}" ] || gate_error "$GATE" env "UNIMATRIX_BINARY unset"
[ -x "$UNIMATRIX_BINARY" ] || gate_error "$GATE" env "UNIMATRIX_BINARY not executable"
[ -n "${UNIMATRIX_MODEL_CACHE:-}" ] || gate_error "$GATE" env "UNIMATRIX_MODEL_CACHE unset"
# Missing model is a missing prerequisite (FR-29/30): read-only verify, never download.
mv_out=$(bash scripts/ci/model-ensure.sh --verify-only 2>&1) \
  || gate_error "$GATE" model "$(gh_escape "$(tail -n1 <<<"$mv_out" | sed 's/^T1-GATE model-ensure ERROR //')")"

python3 -c 'import sys; sys.exit(sys.version_info < (3, 11))' \
  || gate_error "$GATE" prereq "python>=3.11 required (tomllib)"
python3 -c 'import pytest, pytest_timeout, pytest_jsonreport' 2>/dev/null \
  || gate_error "$GATE" prereq "pytest deps missing; run just py-deps"

OUT="${T1_OUT:-$ROOT/target/t1-out}"
mkdir -p "$OUT" || gate_error "$GATE" out "cannot create T1_OUT"
R="$OUT/smoke-report.json"
TIMING="$OUT/smoke-timing.json"
[ "$GATE" = infra-suite ] && TIMING="$OUT/suite-timing.json"
rm -f "$R"

if [ "$GATE" = infra-smoke ]; then
  MARK="${INFRA_SMOKE_MARK:-smoke}"
  sel=(suites/ -m "$MARK")
  DESEL=scripts/ci/infra-smoke-deselect.txt
  if [ -f "$DESEL" ]; then
    while IFS= read -r line || [ -n "$line" ]; do
      line="${line%%#*}"
      line="$(sed 's/[[:space:]]*$//; s/^[[:space:]]*//' <<<"$line")"
      [ -n "$line" ] && sel+=(--deselect "$line")
    done < "$DESEL"
  fi
else
  sel=()
  for s in $SUITES; do
    case "$s" in
      suites/*|*.py) sel+=("$s") ;;
      *) sel+=("suites/test_$s.py") ;;
    esac
  done
  for s in "${sel[@]}"; do
    [ -e "product/test/infra-001/${s%%::*}" ] || gate_error "$GATE" suite "no such suite: $(gh_escape "$s")"
  done
fi

t0=$(date +%s)
(
  cd product/test/infra-001 \
    && python3 -m pytest "${sel[@]}" --timeout=60 -p no:cacheprovider \
         --json-report --json-report-file="$R"
)
rc=$?
wall=$(( $(date +%s) - t0 ))

node scripts/ci/smoke-classify.js "$R" "$rc" "$GATE" "$wall" "$TIMING"
