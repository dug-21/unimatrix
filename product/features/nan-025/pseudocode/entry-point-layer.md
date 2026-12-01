# C1 — Entry-point layer (`justfile`) — ADR-001 #5982

## Purpose
The only CI method. Every gate/support recipe is a one-line call into `scripts/ci/*` or an `npm`/`node` command. Same recipes run locally, in T1 and at Gate 3b/3c.

## Files
- `justfile` (repo root, ~220 lines)
- `scripts/ci/ci-pr.sh` (~130), `scripts/ci/tools-check.js` (~70), `scripts/ci/ci-env.sh` (~25), `scripts/ci/e2e-cert.sh` (~25)

## justfile (concrete body)

```just
# CI runs only through `just`. Logic lives in scripts/ci/; recipes stay one line.
set shell := ["bash", "-euo", "pipefail", "-c"]
set windows-shell := ["pwsh.exe", "-NoLogo", "-NoProfile", "-Command"]
set positional-arguments := false

rust_pin          := "1.89.0"
just_version      := "1.59.0"
nextest_version   := "0.9.152"
deny_version      := "0.21.0"
size_ratchet_mode := "warn"
deny_advisories_mode := "warn"
deny_bans_mode       := "warn"
deny_licenses_mode   := "warn"
INFRA_SMOKE_MARK  := env_var_or_default("INFRA_SMOKE_MARK", "smoke")
model_cache_default := env_var_or_default("XDG_CACHE_HOME", home_directory() / ".cache") / "unimatrix" / "models"

export RUSTUP_TOOLCHAIN      := rust_pin
export CARGO_TERM_COLOR      := "always"
export UNIMATRIX_MODEL_CACHE := env_var_or_default("UNIMATRIX_MODEL_CACHE", model_cache_default)
export INFRA_SMOKE_MARK
export T1_OUT := env_var_or_default("T1_OUT", justfile_directory() / "target" / "t1-out")

default:
    @just --list

# ---- support ----
[linux]
ci-pr:
    bash scripts/ci/ci-pr.sh
[linux]
ci-env:
    bash scripts/ci/ci-env.sh
tools:
    cargo install --locked just@{{just_version}} cargo-nextest@{{nextest_version}} cargo-deny@{{deny_version}}
tools-check:
    node scripts/ci/tools-check.js {{just_version}} {{nextest_version}} {{deny_version}}
[linux]
toolchain:
    rustup toolchain install {{rust_pin}} --profile minimal --component rustfmt,clippy --no-self-update
[linux]
ort-install:
    bash scripts/ci/ort-install.sh
[linux]
py-deps:
    python3 -m pip install --disable-pip-version-check -r scripts/ci/requirements-infra.txt
[linux]
model-ensure:
    bash scripts/ci/model-ensure.sh
e2e-cert dir:
    bash scripts/ci/e2e-cert.sh "{{dir}}"
[linux]
t1-evidence:
    node scripts/ci/t1-evidence.js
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
    node --test scripts/ci/test/
[linux]
one-method-guard:
    node scripts/ci/one-method-guard.js
[linux]
t1-verdict:
    node scripts/ci/t1-verdict.js
```

Notes for implementer:
- `&&` in `node-package` works in pwsh 7 and bash; node-package never runs on Windows anyway.
- Verify each npm script's cwd behaviour under `--prefix`: the existing scripts use paths relative to `packages/unimatrix` (`node test/run-hook-client.js`); `npm --prefix X run` runs the script with cwd = X. Same for `check-*.js` invoked by absolute-ish path from repo root: confirm each resolves files via `__dirname`, else invoke as `node test/check-x.js` with `cd`-free form `npm --prefix packages/unimatrix exec -- node test/check-x.js`. Pick whichever preserves today's cwd; record choice in agent report.
- `ci-selftest`: `node --test scripts/ci/test/` (directory form) runs `*.test.js` on Node 20; if the runner's Node treats a directory argument differently, use explicit glob expanded by bash: `node --test scripts/ci/test/*.test.js`.
- `ort-install` wraps `.github/scripts/install-ort-linux.sh` (unmodified): `scripts/ci/ort-install.sh` = if `/usr/local/lib/libonnxruntime.so` exists and `CI` unset → echo "ORT present" exit 0; else `need_cmd sudo|python3`; `bash .github/scripts/install-ort-linux.sh`; post-check the .so exists else exit 2. (One more small script; covered by Open Question 1.)
- `gate-run.sh <gate> <cmd...>` (C11 owns): runs cmd, maps exit 0→PASS, else FAIL, unless cmd missing → ERROR; prints marker. Used for commands that emit no marker.

## scripts/ci/tools-check.js
```
args: justV, nextestV, denyV
full = env T1_NEXTEST_DENY == "true" || env CI unset   # local: always full; CI: full only where t1-provision installed nextest/deny
fn ver(cmd, args, re): spawnSync; if error/ENOENT -> null; match re on stdout -> version string
checks = [["just", ["--version"], /just (\S+)/, justV]]
if full: checks += [["cargo", ["nextest","--version"], /cargo-nextest (\S+)/, nextestV],
                                   ["cargo", ["deny","--version"], /cargo-deny (\S+)/, denyV]]
for each: v = ver(); print "<tool> installed=<v|missing> pinned=<p>"; if v != p -> bad.push
print "RUSTUP_TOOLCHAIN=" + env, "UNIMATRIX_MODEL_CACHE=" + env
if bad: print "T1-GATE tools-check ERROR version-drift <list>"; exit 2
print "T1-GATE tools-check PASS"; exit 0
```
CI jobs without `nextest-deny: 'true'` check `just` only.

## scripts/ci/ci-env.sh
```
source gate-lib.sh
[ -n "$GITHUB_ENV" ] || gate_error ci-env prereq "GITHUB_ENV unset (CI-only recipe)"
mkdir -p "$UNIMATRIX_MODEL_CACHE"
echo "RUSTUP_TOOLCHAIN=$RUSTUP_TOOLCHAIN"           >> "$GITHUB_ENV"
echo "UNIMATRIX_MODEL_CACHE=$UNIMATRIX_MODEL_CACHE" >> "$GITHUB_ENV"
echo "CARGO_INCREMENTAL=0"                          >> "$GITHUB_ENV"
gate_pass ci-env "RUSTUP_TOOLCHAIN=$RUSTUP_TOOLCHAIN"
```

## scripts/ci/e2e-cert.sh <dir>
Ports today's inline step verbatim:
```
mkdir -p "$1"; cd "$1"
MSYS_NO_PATHCONV=1 openssl req -x509 -newkey rsa:2048 -nodes -keyout key.pem -out cert.pem -days 2 \
  -subj "/CN=localhost" -addext "subjectAltName=DNS:localhost,IP:127.0.0.1"   (failure -> exit 2)
d="$(pwd -W 2>/dev/null || pwd)"
if GITHUB_ENV set: echo "E2E_CERT_DIR=$d" >> "$GITHUB_ENV"
echo "$d"     # last line = dir (consumed by ci-pr.sh)
```
On Windows `just e2e-cert` runs under pwsh, which invokes Git-for-Windows `bash` (present on windows-latest; same bash today's `shell: bash` step uses).

## scripts/ci/ci-pr.sh (aggregate; Linux)
```
source gate-lib.sh
repo = git rev-parse --show-toplevel; cd repo
dirty = (git status --porcelain non-empty)
GATES = [tools-check, toolchain, toolchain-guard, rust-fmt, rust-clippy, build-release, rust-test,
         infra-smoke, init-temp-home, node-wiring-local, parity-layer2, contract,
         node-hook-client, node-package, node-zero-deps, node-size, node-audit-suites, node-test-count,
         node-wiring-e2e, inference-sites, size-ratchet, deny, ci-selftest, one-method-guard, negative-proof]
  (node-audit in ARCH order expands to its four recipes; one-method-guard rides with ci-selftest)
export T1_OUT=$repo/target/t1-out; mkdir -p
rows = []; worst = 0
for g in GATES:
  if g == node-wiring-e2e and E2E_CERT_DIR unset:
      E2E_CERT_DIR = last line of `just e2e-cert $T1_OUT/e2e-cert`; export
  if g == negative-proof:
      scope_out = `just negative-proof-scope` ; if contains "run=false": record PASS no-op; continue
  log = $T1_OUT/ci-pr/<g>.log
  just <g> > log 2>&1 ; rc
  if g == build-release and rc == 0: export UNIMATRIX_BINARY=$repo/target/release/unimatrix
  marker = last line of log matching ^T1-GATE  (for deny: all three deny-* markers -> 3 rows)
  if none: result = rc==0 ? PASS : rc==2 ? ERROR : FAIL
  else result = marker field 3
  rows += (g, result, rc, detail); worst = max-by-precedence(worst, rc)   # ERROR(2) > FAIL(1) > 0
print table "| gate | result | exit | detail |" ; if dirty: print "DIRTY TREE: binary-verify ran with dirty=true"
print "NOT RUN LOCALLY (cite from T1 run via just t1-evidence):"
      macOS/Windows node-hook-client cells, node-package macOS cells, node-wiring-e2e macOS/Windows,
      Node versions other than local `node --version`, latency (report-only)
exit worst (any non-0/1/2 rc normalised to 1)
```
UNIMATRIX_BINARY is never set by ci-pr when build-release fails → consumers exit 2 via binary-verify (ERROR, not skip).

## Error handling
- Recipe on wrong OS (`[linux]`): just errors "recipe not available" → non-zero; intended.
- `tools-check` drift → exit 2.

## Key test scenarios
- With local default 1.97.1, `just rust-fmt` logs `rustc 1.89.0` (RUSTUP_TOOLCHAIN export).
- `ci-pr` with forced rust-fmt failure continues and runs later gates; exit 1; an injected exit-2 gate makes overall exit 2 (ERROR precedence).
- `UNIMATRIX_BINARY` unset + stale `target/release` → consumer recipes exit 2.
- `tools-check` with wrong nextest version → exit 2 naming tool.
