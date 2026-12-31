# CI runs only through `just`. Logic lives in scripts/ci/; recipes stay one line.
set shell := ["bash", "-euo", "pipefail", "-c"]
set windows-shell := ["pwsh.exe", "-NoLogo", "-NoProfile", "-Command"]
set positional-arguments := false

rust_pin          := "1.101.0"
just_version      := "1.59.0"
nextest_version   := "0.9.152"
deny_version      := "0.21.0"
size_ratchet_mode := "warn"
deny_advisories_mode := "warn"
deny_bans_mode       := "warn"
deny_licenses_mode   := "warn"
model_cache_default := env_var_or_default("XDG_CACHE_HOME", home_directory() / ".cache") / "unimatrix" / "models"

export RUSTUP_TOOLCHAIN      := rust_pin
export CARGO_TERM_COLOR      := "always"
export UNIMATRIX_MODEL_CACHE := env_var_or_default("UNIMATRIX_MODEL_CACHE", model_cache_default)
export INFRA_SMOKE_MARK := env_var_or_default("INFRA_SMOKE_MARK", "smoke")
export T1_OUT := env_var_or_default("T1_OUT", justfile_directory() / "target" / "t1-out")

default:
    @just --list

# ---- support ----

# Run every Linux gate locally and print one result row per gate
[linux]
ci-pr:
    bash scripts/ci/ci-pr.sh

# Export pinned toolchain and model cache path to $GITHUB_ENV (CI only)
[linux]
ci-env:
    bash scripts/ci/ci-env.sh

# Install the pinned CI tools
tools:
    cargo install --locked just@{{just_version}} cargo-nextest@{{nextest_version}} cargo-deny@{{deny_version}}

# Verify installed CI tool versions equal the pins (exit 2 on drift)
tools-check:
    node scripts/ci/tools-check.js {{just_version}} {{nextest_version}} {{deny_version}}

# Install the pinned Rust toolchain
[linux]
toolchain:
    rustup toolchain install {{rust_pin}} --profile minimal --component rustfmt,clippy --no-self-update

# Install ONNX Runtime via the release-shared installer
[linux]
ort-install:
    bash scripts/ci/ort-install.sh

[linux]
py-deps:
    python3 -m pip install --disable-pip-version-check -r scripts/ci/requirements-infra.txt

[linux]
model-ensure:
    bash scripts/ci/model-ensure.sh

# Generate the self-signed e2e TLS cert into dir (prints dir last)
e2e-cert dir:
    bash scripts/ci/e2e-cert.sh "{{dir}}"

# Classify the change set: code runs every gate, non-code runs none
[linux]
t1-scope:
    bash scripts/ci/t1-scope.sh

# Look for an earlier full run that already proves this code (T1 scope job only)
[linux]
t1-carry:
    bash scripts/ci/t1-carry.sh

# Delete allowlisted non-code files from the work tree (CI only; runs on every OS)
t1-prune-noncode:
    bash scripts/ci/noncode-prune.sh

# Run the macOS suites for one Node version, bounded to 270 s
[unix]
t1-macos-leg node:
    bash scripts/ci/t1-macos-leg.sh "{{node}}"

# Write the macOS run summary and record (t1-macos.yml only)
[linux]
t1-macos-report:
    node scripts/ci/t1-macos.js report

# State of the macOS run on a commit, default HEAD (not part of T1)
[linux]
t1-macos-status sha="":
    node scripts/ci/t1-macos.js status "{{sha}}"

[linux]
t1-evidence:
    node scripts/ci/t1-evidence.js

# Is the main branch green? Reads its newest full T1 run
[linux]
t1-main-status:
    node scripts/ci/t1-main-status.js

# Actions cache entries and bytes per ref (read only)
[linux]
ci-cache-usage:
    node scripts/ci/ci-cache.js usage

# List caches to keep and delete; delete them with `apply` (never run by CI)
[linux]
ci-cache-purge mode="":
    node scripts/ci/ci-cache.js purge "{{mode}}"

# Delete the caches of a closed PR (pr-cache-clean.yml only)
[linux]
ci-cache-pr-close:
    node scripts/ci/ci-cache.js pr-close

[linux]
parity-drift:
    bash scripts/check-parity-drift.sh

[linux]
size-ratchet-gate:
    node scripts/ci/check-rust-file-size.js --feature-gate auto --mode enforce

# ---- Rust gates (Linux) ----

[linux]
rust-fmt:
    bash scripts/ci/gate-run.sh rust-fmt cargo fmt --all --check

[linux]
rust-clippy:
    bash scripts/ci/gate-run.sh rust-clippy cargo clippy --workspace --all-targets --all-features -- -D warnings

[linux]
rust-test:
    bash scripts/ci/rust-test.sh

[linux]
rust-test-build:
    bash scripts/ci/gate-run.sh rust-test-build cargo nextest list --workspace --profile ci --config-file scripts/ci/nextest.toml --list-type binaries-only

[linux]
build-release:
    bash scripts/ci/build-release.sh

[linux]
binary-verify:
    bash scripts/ci/binary-verify.sh

[linux]
toolchain-guard:
    bash scripts/ci/toolchain-guard.sh {{rust_pin}}

[linux]
deny:
    bash scripts/ci/deny.sh {{deny_advisories_mode}} {{deny_bans_mode}} {{deny_licenses_mode}}

[linux]
size-ratchet:
    node scripts/ci/check-rust-file-size.js --mode {{size_ratchet_mode}}

[linux]
inference-sites:
    bash scripts/ci/gate-run.sh inference-sites bash scripts/check-inference-sites.sh

# ---- shipped image (Linux, needs Docker; not part of ci-pr) ----

# Build the image from the working tree and run the container smoke
[linux]
docker-smoke:
    bash scripts/ci/gate-run.sh docker-smoke env -u IMAGE -u MANIFEST_PATH bash product/test/infra-001/scripts/docker-http-posture-smoke.sh

# ---- binary consumers (Linux, ubuntu-22.04) ----

[linux]
infra-smoke: binary-verify
    bash scripts/ci/infra-smoke.sh

[linux]
infra-suite SUITES: binary-verify
    bash scripts/ci/infra-smoke.sh --suites "{{SUITES}}"

[linux]
init-temp-home: binary-verify
    bash scripts/ci/init-temp-home-verify.sh --full

[linux]
init-temp-home-setup dir: binary-verify
    node scripts/ci/init-temp-home.js "{{dir}}"

[linux]
init-temp-home-verify dir:
    bash scripts/ci/init-temp-home-verify.sh "{{dir}}"

[linux]
node-wiring-local: binary-verify
    E2E_SERVER_BINARY="$UNIMATRIX_BINARY" E2E_REQUIRE_LOCAL=1 bash scripts/ci/gate-run.sh node-wiring-local npm --prefix packages/unimatrix run test:wiring-e2e

[linux]
parity-layer2: binary-verify
    bash scripts/ci/gate-run.sh parity-layer2 npm --prefix packages/unimatrix run test:hook-client:layer2

# Contract-test slot: real no-op until contract checks are registered
[linux]
contract: binary-verify
    @echo "T1-GATE contract PASS 0 contract checks registered"

[linux]
negative-proof-scope:
    bash scripts/ci/negative-proof-scope.sh

[linux]
negative-proof: binary-verify
    bash scripts/ci/negative-proof.sh

# ---- Node grid (all OSes: single shell-neutral commands) ----

node-hook-client:
    npm --prefix packages/unimatrix run test:hook-client

node-package:
    npm --prefix packages/unimatrix run test:package && npm --prefix packages/unimatrix run test:opencode-plugin

node-wiring-e2e:
    npm --prefix packages/unimatrix run test:wiring-e2e

latency-report out:
    node packages/unimatrix/test/hook-client/benchmark-wiring.js --report-only --out "{{out}}"

node-zero-deps:
    node packages/unimatrix/test/check-zero-deps.js

node-size:
    node packages/unimatrix/test/check-hook-client-size.js

node-audit-suites:
    npm --prefix packages/unimatrix run test:audit-suites

node-test-count:
    node packages/unimatrix/test/check-test-count.js

# ---- meta ----

[linux]
ci-selftest:
    shopt -s failglob; node --test scripts/ci/test/*.test.js

[linux]
one-method-guard:
    node scripts/ci/one-method-guard.js

[linux]
t1-verdict:
    node scripts/ci/t1-verdict.js
