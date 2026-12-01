#!/usr/bin/env bash
# build-release: the single T1 release build (ADR-005 #5986). Produces
# target/release/unimatrix plus target/release/build-info.json, the identity
# record every binary consumer checks via binary-verify.
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 2
# shellcheck source=scripts/ci/gate-lib.sh
source scripts/ci/gate-lib.sh

need_cmd build-release cargo
need_cmd build-release git
need_cmd build-release node
[ -e /usr/local/lib/libonnxruntime.so ] \
  || gate_error build-release prereq "ORT missing: run just ort-install"

# Same link flags as release.yml; $ORIGIN is literal (rpath beside the binary).
export ORT_LIB_LOCATION=/usr/local/lib ORT_PREFER_DYNAMIC_LINK=1
# shellcheck disable=SC2016
export RUSTFLAGS='-C link-arg=-Wl,-rpath,$ORIGIN'

start=$(date +%s)
cargo build --release --locked || gate_fail build-release cargo "cargo build --release failed"
bin=target/release/unimatrix
[ -x "$bin" ] || gate_error build-release output "no $bin after build"

sha=$(git rev-parse HEAD) || gate_error build-release git "git rev-parse HEAD failed"
if [ -n "$(git status --porcelain)" ]; then dirty=true; else dirty=false; fi
version=$(workspace_version)
[ -n "$version" ] || gate_error build-release version "workspace version not found in Cargo.toml"
built_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)

SHA="$sha" DIRTY="$dirty" VERSION="$version" BUILT_AT="$built_at" node -e '
const e = process.env;
const info = {
  sha: e.SHA, dirty: e.DIRTY === "true", version: e.VERSION,
  toolchain: e.RUSTUP_TOOLCHAIN || "", profile: "release",
  rustflags: e.RUSTFLAGS, built_at: e.BUILT_AT,
};
require("fs").writeFileSync("target/release/build-info.json", JSON.stringify(info, null, 2) + "\n");
' || gate_error build-release build-info "failed to write build-info.json"

gate_pass build-release "sha=$sha version=$version dirty=$dirty wall_s=$(( $(date +%s) - start ))"
