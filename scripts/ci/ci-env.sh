#!/usr/bin/env bash
# ci-env: export the pinned toolchain and model cache path to later CI steps.
set -euo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"

[ -n "${GITHUB_ENV:-}" ] || gate_error ci-env prereq "GITHUB_ENV unset (CI-only recipe)"
[ -n "${RUSTUP_TOOLCHAIN:-}" ] || gate_error ci-env prereq "RUSTUP_TOOLCHAIN unset (run via just)"
[ -n "${UNIMATRIX_MODEL_CACHE:-}" ] || gate_error ci-env prereq "UNIMATRIX_MODEL_CACHE unset (run via just)"

mkdir -p "$UNIMATRIX_MODEL_CACHE"
{
  echo "RUSTUP_TOOLCHAIN=$RUSTUP_TOOLCHAIN"
  echo "UNIMATRIX_MODEL_CACHE=$UNIMATRIX_MODEL_CACHE"
  echo "CARGO_INCREMENTAL=0"
} >> "$GITHUB_ENV"
gate_pass ci-env "RUSTUP_TOOLCHAIN=$RUSTUP_TOOLCHAIN"
