#!/usr/bin/env bash
# ort-install: wrap the release-shared .github/scripts/install-ort-linux.sh (unmodified).
set -euo pipefail
# shellcheck source=scripts/ci/gate-lib.sh
source "$(dirname "${BASH_SOURCE[0]}")/gate-lib.sh"

ORT_SO=/usr/local/lib/libonnxruntime.so
repo="$(git rev-parse --show-toplevel)"

if [ -e "$ORT_SO" ] && [ -z "${CI:-}" ]; then
  gate_pass ort-install "ORT present at $ORT_SO"
fi
need_cmd ort-install sudo
need_cmd ort-install python3
bash "$repo/.github/scripts/install-ort-linux.sh" || gate_error ort-install install "install-ort-linux.sh failed"
[ -e "$ORT_SO" ] || gate_error ort-install post-check "missing $ORT_SO after install"
gate_pass ort-install "installed $ORT_SO"
