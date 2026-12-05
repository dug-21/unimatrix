# nan-025 Architecture — CI tier T1 (PR gate)

ADRs live in Unimatrix only. See `ADR-INDEX.md` in this directory. IDs: ADR-001 #5982, ADR-002 #5983, ADR-003 #6022, ADR-004 #6043, ADR-005 #5986, ADR-006 #6005, ADR-007 #6044, ADR-008 #6045, ADR-009 #6046, ADR-010 #6015, ADR-011 #6047, ADR-012 #6020, ADR-013 #5994, ADR-014 #6048 (ADR-004/007/008/009/011/014 corrected post-delivery to match what shipped).

## 1. System Overview

T1 is the PR tier of the V2 CI model (`product/v2/plans/cicd.md`). It replaces the two PR workflows (`ci.yml`, `nan-024-e2e.yml`) with one workflow family whose every step calls a `just` recipe. The same recipes run locally (`just ci-pr`) and at delivery/bugfix Gate 3c. `release.yml` is untouched and shares nothing new with T1.

```
                 push (any branch, no tags)          pull_request -> main
                 workflow_dispatch                    (fork heads only)
                        |                                    |
               .github/workflows/t1.yml          .github/workflows/t1-pr.yml
                 job `t1` (uses:)                   job `t1` (uses:, if: fork)
                        \                                  /
                         .github/workflows/t1-jobs.yml  (workflow_call; all gate jobs)
                                       |
              every step:  just <recipe>   (repo-root justfile; logic in scripts/ci/*)
                                       |
           +-------------+-------------+--------------+----------------+
           | Rust (Linux)| build-once  | Node grid    | static/meta    |
           | fmt clippy  | artifact -> | (unchanged   | inference-sites|
           | rust-test   | infra-smoke | OS x Node    | toolchain-guard|
           |             | init-temp-  | cells)       | size-ratchet   |
           |             | home, local | hook-client  | deny, selftest |
           |             | wiring,     | package      | negative-proof |
           |             | layer2,     | audit        | t1-verdict     |
           |             | contract,   | wiring-e2e   |                |
           |             | neg-proof   | latency(rpt) |                |
           +-------------+-------------+--------------+----------------+
```

Measured inputs (this design session, devcontainer, no code edited):

| Measure | 1.89.0 (candidate pin) | 1.97.1 (local stable) |
|---|---|---|
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | **4 findings in 4 files** (3 test-only: `const_is_empty` ×2, `needless_range_loop` ×1; 1 prod: `question_mark` false positive in `mcp/cap_ceiling.rs:40` whose `else` carries a `#[cfg(test)]` probe) | 0 |
| `cargo fmt --all --check` | 3 hunks in 2 files (`store/cycle_review_index.rs`, `store/graph_queries_ranked_tests.rs`) | same 3 hunks |

The #756/#688 clippy debt is already paid on `main`; remediation is 4 attribute/test-only edits plus one `cargo fmt`. No D-012 cut is forced by lint debt.

## 2. Component Breakdown

| ID | Component | Responsibility | Tier | Wave |
|---|---|---|---|---|
| C1 | Entry-point layer (`justfile`) | The only CI method. One recipe per gate; `ci-pr` aggregate; toolchain/env export; tool-version pins; binary resolution contract | hard | 1 |
| C2 | T1 workflows (`t1.yml`, `t1-pr.yml`, `t1-jobs.yml`) | Triggers, permissions, job graph, cell matrices, provisioning only | hard | 1 |
| C3 | Toolchain pin + `toolchain-guard` + lint remediation | Pin 1.89.0 via `RUSTUP_TOOLCHAIN` export; prove release toolchain unchanged; fix 4 clippy sites + fmt | hard | 1 |
| C4 | Build-once + binary identity | One release build per run; artifact = binary + `build-info.json`; consumers verify SHA; `UNIMATRIX_BINARY` contract | hard | 1 |
| C5 | Rust unit tests + quarantine | nextest run minus `scripts/ci/quarantine.json`; doctests; exact-match + issue-link validation | hard | 2 |
| C6 | infra-001 native smoke + model cache + timing | Native pytest vs build-once binary; model restored by lock-hash key; smoke timing artifact; T1/T2 split selector | hard | 2 |
| C7 | init-temp-home + projectHash read-back | Real `init` (local leg with built binary + cloud `init --bundle` leg) into a temp HOME; read-back via the release-shared function, unmodified | hard | 2 |
| C8 | Negative proof | Scope evaluation (fail-safe), MCP corrupting shim, post-init layout faults, named-gate assertions | hard | 3 |
| C9 | W0 size ratchet | Script + committed baseline; R2/R3/R5 + R1 count; warn-only mode switch | hard | 2 |
| C10 | cargo-deny | Three independent checks, per-check mode, findings vs tool-error classification | hard | 2 |
| C11 | Gate result contract + verdict + slots | Exit-code/marker contract, `t1-verdict` aggregator, `t1-gates.json` manifest, `contract` slot, `ci-selftest`, `one-method-guard` | hard | 2 |
| C12 | Gate 3c + retirement edits | Protocol/validator/agent/rule/skill/doc edits; `t1-evidence` citation | routine | 4 |
| C13 | #979 Dockerfile + USAGE-PROTOCOL | Remove builder `cargo test --lib`; rewrite gate instructions to `just` | routine | 4 |

Wave 1 must report cold and warm `build` time and a first native smoke timing before Wave 2 closes (SR-03).

## 3. Component Interactions

### 3.1 Entry-point layer (C1) — ADR-001

- Repo-root `justfile` (only new root file; mandated by SCOPE). Recipes are one-line calls into `scripts/ci/*`; multi-line logic lives in scripts with tests, not in the justfile.
- `set shell := ["bash", "-euo", "pipefail", "-c"]`; `set windows-shell := ["pwsh.exe", "-NoLogo", "-NoProfile", "-Command"]` (keeps today's Windows step shell). Recipes that run on Windows/macOS cells are shell-neutral single commands (`npm --prefix packages/unimatrix run <script>`, `node <file>`). Linux-only recipes carry `[linux]` so invoking them elsewhere fails loudly.
- Exports applied to every process `just` spawns: `RUSTUP_TOOLCHAIN := rust_pin`, `CARGO_TERM_COLOR=always`, `UNIMATRIX_MODEL_CACHE` (defaults to `${XDG_CACHE_HOME:-$HOME/.cache}/unimatrix/models`).
- Tool pins in the justfile: `just_version`, `nextest_version`, `deny_version` (exact; latest stable release at delivery start that is ≥14 days old). CI installs them with `taiki-e/install-action` (SHA-pinned); `just tools-check` fails (exit 2) if installed versions differ from the pins. Local: `just tools` installs the same versions.
- `just ci-pr` runs the Linux subset in this order: `tools-check toolchain toolchain-guard rust-fmt rust-clippy build-release rust-test infra-smoke init-temp-home node-wiring-local parity-layer2 contract node-hook-client node-package node-audit node-wiring-e2e inference-sites size-ratchet deny ci-selftest negative-proof`. It continues past failures, prints a `T1-GATE` table, exits 1 if any gate failed, 2 if any errored, and ends with a "NOT RUN LOCALLY" list (macOS/Windows cells, other Node versions, latency) that must be cited from the T1 run.

### 3.2 Workflows (C2) — ADR-003, ADR-004

- `t1.yml`: `on: push (branches: ['**'])`, `workflow_dispatch`. Branch-only filter means tag pushes never trigger T1. One job `t1: uses: ./.github/workflows/t1-jobs.yml`. Concurrency `t1-${{ github.ref }}`, cancel-in-progress except on `main`.
- `t1-pr.yml`: `on: pull_request (branches: [main])`. One job `t1` with `if: github.event.pull_request.head.repo.full_name != github.repository`, `uses: ./.github/workflows/t1-jobs.yml`. No `secrets: inherit`.
- `t1-jobs.yml`: `on: workflow_call`. All gate jobs. Check names are `t1 / <job>` on both paths.
- All three: `permissions: contents: read`. No `pull_request_target`, no `secrets.*`, no self-hosted label. Security rule per D-031 (D-020 reworded): a read-only token and no repo secrets on every T1 trigger, with push for same-repo branches and pull_request for forks. Third-party actions pinned by commit SHA; `actions/*` by major tag as today.
- Every non-provisioning step is `run: just <recipe>`. Provisioning steps allowed: checkout, setup-node, setup-python, install-action, cache restore, artifact upload/download, `just e2e-cert` (writes `E2E_CERT_DIR` to `$GITHUB_ENV`).
- **Provisioning is one local composite action, `.github/actions/t1-provision/action.yml` (R-09).** Boolean inputs: `rust`, `ort`, `python`, `model`, `node`, `binary`, plus `nextest-deny` (installs the pinned cargo-nextest and cargo-deny; used by `rust-test` and `deny`). Value inputs, never used in an `if:`, only in `with:`: `cache-class` (rust-cache `shared-key`: `t1-release` | `t1-dev` | `t1-clippy`, default `t1-dev`; ADR-006) and `node-version` (setup-node, default `20`). Composite inputs are strings, so every conditional is written `if: inputs.<flag> == 'true'`. Every composite `run:` declares `shell: bash`, which GitHub requires. Every job runs `actions/checkout` first, then provisions only through this action. Steps, in order:
  1. Install pinned `just`; when `nextest-deny` is `'true'`, also install pinned cargo-nextest + cargo-deny and append `T1_NEXTEST_DENY=true` to `$GITHUB_ENV`. Then `just tools-check` (prints the versions and the effective `RUSTUP_TOOLCHAIN` / `UNIMATRIX_MODEL_CACHE`; in CI it checks nextest/deny only when `T1_NEXTEST_DENY=true`, locally always). A job that runs `just rust-test` or `just deny` without the flag is red: the recipe exits 2 on the missing tool (R-26).
  2. Only when `rust` or `model` is `'true'` (Linux jobs only): `just ci-env` (a `[linux]` recipe) appends `RUSTUP_TOOLCHAIN=<rust_pin>` and `UNIMATRIX_MODEL_CACHE=<resolved dir>` to `$GITHUB_ENV`. This is the single source for both the cache key and the cache path (R-10, R-12).
  3. `just toolchain`, then `Swatinem/rust-cache` with `shared-key: ${{ inputs.cache-class }}`, `key: ${{ env.RUSTUP_TOOLCHAIN }}`.
  4. `just ort-install`, setup-python 3.11 + `just py-deps`, the model `actions/cache` on `${{ env.UNIMATRIX_MODEL_CACHE }}`, setup-node with `inputs.node-version`, artifact download + `UNIMATRIX_BINARY`, and last `just model-ensure` (so it can use `UNIMATRIX_BINARY` when present).
- **Recipes never skip on a missing prerequisite (R-26).** A missing tool, ORT library, model or binary is exit 2. An under-provisioned job is therefore red, never vacuously green. This replaces any static check of provisioning inputs.
- **Gate registry, `scripts/ci/t1-registry.json`** (R-04, R-05). It lists every `t1-jobs.yml` gate job: id, mode (`gating` | `warn` | `report-only`) and expected cells (os, node). Two consumers read it:
  - `t1-verdict` (needs equality, runtime, every run);
  - `t1-evidence` (cell completeness, Gate 3c).

  Drift between the registry and `t1-jobs.yml` is caught by those two runtime checks. There is no workflow parser or registry selftest (D-024).
- **Matrix job names (R-29):** `name: <id> (os=${{ matrix.os }}, node=${{ matrix.node }})`, so check names are `t1 / node-hook-client (os=windows-latest, node=18)` regardless of matrix key order. `t1-evidence` parses this fixed convention.
- **No `${{ }}` inside a `run:` body (R-24).** Event- and job-derived data reaches steps through `env:` only. This is verified by one grep in the Gate 3c security audit (AC-21), not by a selftest.

### 3.3 Job graph (t1-jobs.yml)

| Job id (check `t1 / <id>`) | Runs on | Needs | Recipe(s) | Gating | Inventory row |
|---|---|---|---|---|---|
| `build` | ubuntu-22.04 | — | `toolchain`, `ort-install`, `build-release` → upload `t1-server-linux-x64` | gating | 5 |
| `rust-fmt` | ubuntu-22.04 | — | `toolchain`, `rust-fmt` | gating | new |
| `rust-clippy` | ubuntu-22.04 | — | `toolchain`, `ort-install`, `rust-clippy` | gating | new |
| `rust-test` | ubuntu-22.04 | — | `toolchain`, `ort-install`, model cache, `rust-test` | gating | new |
| `infra-smoke` | ubuntu-22.04 | build | `ort-install`, model cache, `py-deps`, `infra-smoke` | gating | new |
| `init-temp-home` | ubuntu-22.04 / Node 20 | build | `ort-install`, `init-temp-home` | gating | new |
| `node-wiring-local` | ubuntu-22.04 / Node 20 | build | `ort-install`, `node-wiring-local` | gating | 7 |
| `parity-layer2` | ubuntu-22.04 / Node 20 | build | `ort-install`, `parity-layer2` | gating | 8 |
| `contract` | ubuntu-22.04 | build | `binary-verify`, `contract` | gating (no-op today) | slot |
| `negative-proof` | ubuntu-22.04 / Node 20 | build | `negative-proof-scope`; if run: provisioning + `negative-proof` | gating | new |
| `inference-sites` | ubuntu-latest | — | `inference-sites` | gating | 1 |
| `toolchain-guard` | ubuntu-latest | — | `toolchain-guard` | gating | new |
| `size-ratchet` | ubuntu-latest / Node 20 | — | `size-ratchet` | warn-only findings; errors red | new |
| `deny` | ubuntu-22.04 | — | `deny` | warn-only findings per check; errors red | new |
| `ci-selftest` | ubuntu-latest / Node 20 | — | `ci-selftest`, `one-method-guard` | gating | new |
| `node-hook-client` | {ubuntu,macos,windows}-latest × Node 18/20/22/24 (12) | — | `node-hook-client` | gating | 2 |
| `node-package` | {ubuntu,macos}-latest × Node 18/20/22/24 (8) | — | `node-package` | gating | 3 |
| `node-audit` | ubuntu-latest / Node 20 | — | `node-zero-deps`, `node-size`, `node-audit-suites`, `node-test-count` (4 steps) | gating | 4a–4d, 10 (once) |
| `node-wiring-e2e` | {ubuntu,macos,windows}-latest × Node 20/24 (6) | — | `e2e-cert`, `node-wiring-e2e` | gating | 6 |
| `latency` | {ubuntu,macos,windows}-latest / Node 22 (3), `continue-on-error: true` | — | `e2e-cert`, `latency-report` + artifact | report-only | 9 |
| `t1-verdict` | ubuntu-latest | all gating jobs; `if: always()` | `t1-verdict` + upload `t1-gates` | gating | P4 slot |

Cell count: 12 + 8 + 6 + 3 Node-grid cells and the five single-cell inventory jobs are identical to today (AC-02/AC-03). Every OS label of an existing cell is kept verbatim (`ubuntu-latest` stays `ubuntu-latest`; binary consumers stay `ubuntu-22.04`).

### 3.4 Build-once and binary identity (C4) — ADR-005, ADR-006

- `just build-release`: `cargo build --release --locked` with `ORT_LIB_LOCATION=/usr/local/lib ORT_PREFER_DYNAMIC_LINK=1 RUSTFLAGS="-C link-arg=-Wl,-rpath,$ORIGIN"` (same flags as `release.yml`), then writes `build-info.json` beside the binary.
- CI artifact `t1-server-linux-x64` = `unimatrix` + `build-info.json`, retention 3 days. Consumers download to `$GITHUB_WORKSPACE/target/t1-server/` and set `UNIMATRIX_BINARY` to the absolute path at job level.
- `just binary-verify` (dependency of every consumer recipe): `UNIMATRIX_BINARY` set and is a file (else exit 2); `chmod +x`; `build-info.json` exists; `sha == git rev-parse HEAD` (dirty allowed locally only, with a warning); `<bin> version` == workspace version. Local `ci-pr` sets `UNIMATRIX_BINARY=<repo>/target/release/unimatrix` after `build-release`. `binary-verify` has no bypass or env-driven exception. The negative-proof shim satisfies it by being staged as `<dir>/unimatrix` beside a copied `build-info.json` (§3.8).
- `packages/unimatrix/test/helpers/real-server.js` resolution gains `UNIMATRIX_BINARY` first (hard-fail if set and missing); existing fallbacks unchanged for ad-hoc local runs. `node-wiring-local` sets `E2E_SERVER_BINARY=$UNIMATRIX_BINARY E2E_REQUIRE_LOCAL=1`.
- Rust caches: `Swatinem/rust-cache` (SHA-pinned), `shared-key` per class (`t1-release`, `t1-dev`, `t1-clippy`), `key: ${{ env.RUSTUP_TOOLCHAIN }}`, `CARGO_INCREMENTAL=0`, saved from every ref. `RUSTUP_TOOLCHAIN` is exported to `$GITHUB_ENV` by `just ci-env`, and the pin is installed before the cache step runs. As a result, both the explicit key and rust-cache's own `rustc -vV` hash reflect 1.89.0, not the runner's default toolchain (R-10). `main` pushes run T1 and seed the caches that every new branch restores (ADR-006).

### 3.5 Unit tests and quarantine (C5) — ADR-007

- Nextest config: `scripts/ci/nextest.toml`, passed with `--config-file`, profile `ci` (R-02).
  - `fail-fast = false`, `retries = 0`.
  - `slow-timeout = { period = "60s", terminate-after = 5 }`. A test terminated for slowness is a test failure (FAIL).
  - `[test-groups] serial = { max-threads = 1 }`. Tests that Wave 1 finds sharing process-global or fixed-path state are assigned to it through `[[profile.ci.overrides]]` filters. This is semantics-preserving configuration, not quarantine.
  - Override validation (R-28, D-032): `rust-test.sh` checks `nextest.toml` before running tests, in the same pass as the quarantine check.
    - Each `[[profile.ci.overrides]]` `filter` is evaluated with `cargo nextest list --profile ci -E '<filter>' --message-format json`.
    - A filter matching 0 tests exits 2, so a renamed test cannot silently leave the `serial` group.
    - Each override is preceded by a `# shared: <path|static|port>` comment naming the shared resource. This is a convention reviewed at Gate 3b and is not machine-checked.
  - The slow-timeout is FAIL by design. A cold model load is kept off the test clock because `model-ensure` runs before `rust-test`. Wave 1's cold-cache run records any slow-timeout kills, and each kill is resolved by a model-cache fix, never by raising the timeout silently.
  - Only the whole-run `timeout` (exit 124) or a nextest infrastructure exit is ERROR (exit 2).
  - Wave 1 runs `just rust-test` three times, with a cold and a warm model cache, and compares the failing set with `cargo test --workspace`. Each delta is resolved by a `serial` override (shared state), a model-cache fix, or a triaged quarantine entry whose issue says "nextest-only" or "pre-existing flake".
  - If warm `rust-test` exceeds the 15-min budget after that triage, the escalation is to the SM with the measured figures. Reverting to `cargo test` would lose exact quarantine (ADR-007).
- `just rust-test` = `scripts/ci/rust-test.sh`: validate quarantine (exit 2 on invalid), `cargo nextest run --workspace --profile ci --config-file scripts/ci/nextest.toml --no-fail-fast -E '<generated filterset>'` under `setsid -w timeout ${CARGO_TEST_TIMEOUT_SECS:-1200}` writing to a log file (the hardened invocation from `.claude/rules/rust-workspace.md`), then `cargo test --workspace --doc`. JUnit XML to `target/nextest/ci/junit.xml`.
- `scripts/ci/quarantine.json` schema in §6. Validation: every entry has integer `issue > 0`, non-empty `reason`; each `(binary_id, test)` matches exactly one test in `cargo nextest list --message-format json`; zero or multiple matches → exit 2. The filterset is built only from validated entries: `not (binary_id(=X) & test(=Y)) & ...`.
- No `needs:` between `rust-test` and `infra-smoke` (#979).

### 3.6 infra-001 native smoke and model cache (C6) — ADR-008

- `just py-deps`: `pip install -r scripts/ci/requirements-infra.txt` (exact versions of pytest, pytest-timeout, pytest-json-report). CI uses `actions/setup-python` 3.11 (ubuntu-22.04 ships 3.10; harness needs `tomllib`).
- `just infra-smoke` = `scripts/ci/infra-smoke.sh`: `binary-verify`; `cd product/test/infra-001`; `python3 -m pytest suites/ -m "$INFRA_SMOKE_MARK" --timeout=60 --json-report --json-report-file=$OUT/smoke-report.json`; wall-clock captured; writes `$OUT/smoke-timing.json` and a step-summary table. `INFRA_SMOKE_MARK` defaults to `smoke` in the justfile; the T1/T2 split (if measured smoke > 10 min) is applied by changing that expression plus a committed `scripts/ci/infra-smoke-deselect.txt` — never by editing suites.
- Exit classification:
  - pytest 0 with `collected > 0` → PASS.
  - pytest 1 with `summary.collected > 0` and `failed + error ≥ 1` in the JSON report → FAIL (exit 1). Per-test setup or fixture errors are test outcomes; they mean the test did not pass against this binary (R-31).
  - pytest 1 with no failed or errored test (a session-level abort, e.g. the GH#685 preflight), `collected == 0`, or pytest exit 2/3/4/5 → ERROR (exit 2).
- `just infra-suite "<suites>"` runs named suites natively the same way (Stage 3c feature suites; local only).
- Model cache: `scripts/ci/model.lock` lists each model directory and file sha256. Key `t1-model-v1-${{ hashFiles('scripts/ci/model.lock') }}`, path = `UNIMATRIX_MODEL_CACHE`. After restore, `just model-ensure`: verify sha256 → hit = no network. Miss or mismatch → `unimatrix model-download` (3 attempts, 120 s each, `::warning::model cache miss`) then verify; verify failure after download → exit 2.

### 3.7 init-temp-home and projectHash read-back (C7) — ADR-009

- `just init-temp-home` = `init-temp-home-setup <tmp>` then `init-temp-home-verify <tmp>`; temp dir `mktemp -d "${TMPDIR:-/tmp}/t1-init.XXXXXX"`, removed on exit. Never `RUNNER_TEMP`: the e2e helpers' `assertTmpHome` requires HOME under `os.tmpdir()`. HOME, USERPROFILE set to `<tmp>/home`; paths are realpath'd so a symlinked TMPDIR gives matching hashes.
- Real-HOME isolation (D-045): the real `~/.unimatrix` is snapshotted before and after (presence plus the top-level entries init writes: `install.json`, `bin/`, `pkg/`), and no test project hash dir may appear there (`home-isolation`). When the real `~/.unimatrix` is absent (CI), absent-before/absent-after is the full guarantee.
- Setup (`scripts/ci/init-temp-home.js`, reusing `packages/unimatrix/test/helpers/e2e-harness.js` and `wire-fixture.js` `stagedCli()`):
  - Leg L (local, built binary): stage `UNIMATRIX_BINARY` as the platform package, run real `bin/unimatrix.js init --project-dir <projL>` into the temp HOME. Produces the nan-024 install layout (`bin/`, `pkg/`, `install.json`).
  - Leg C (cloud): start the e2e HTTPS stub, run real `init --bundle <bundle> --project-dir <projC>` into the same HOME. Produces `<projectHash>/remote.json` beside the leg-L siblings (the #1060 condition).
  - Writes `<tmp>/expect.json` {projC, computed hash from `lib/hook-client/config.js`, workspace version}.
- Verify (`scripts/ci/init-temp-home-verify.sh`): sources `product/test/infra-001/scripts/cloud-cycle-lib.sh` **unmodified** and calls `read_back_project_hash "$HOME/.unimatrix"`; asserts `PROJECT_HASH == expect.hash`, `remote.json` mode 0600, `install.json` valid with existing `packageRoot`, installed binary `version` == workspace version. Each assertion has a named check id (`read-back`, `install-layout`, `cred-mode`, `installed-version`) in the FAIL marker.

### 3.8 Negative proof (C8) — ADR-011

- `just negative-proof-scope`: `scripts/ci/negative-proof-scope.sh` → `run=true|false` (to `$GITHUB_OUTPUT` when set) plus logged base, changed paths, matched patterns.
  - Base: `git merge-base origin/main HEAD` (job checks out with `fetch-depth: 0`); on `main` pushes: `github.event.before`. Diff: `git diff --name-only --no-renames <base> HEAD -- <pathspecs from scripts/ci/negative-proof-paths.txt>` with `:(glob)` magic.
  - Any error (no base, zero SHA, git failure, unreadable path file) → `run=true` with reason. Empty match → `run=false`.
  - Because the base is `origin/main`, a branch cut from an unmerged branch that touches machinery also sees that branch's changes and runs the proof (canary 16). This is fail-safe by design; live no-op evidence is post-merge only (UO-07).
  - Logged paths are neutralized before printing: each line is prefixed with `  path: `, and any `::` is replaced with `:​:`, so a filename cannot inject workflow commands (R-24).
  - Path set (`negative-proof-paths.txt`, broad globs per D-024; no self-audit):
    - `.github/**`, `justfile`, `scripts/ci/**`
    - `product/test/infra-001/**`
    - `packages/unimatrix/lib/**`
    - `packages/unimatrix/bin/**`, `packages/unimatrix/test/helpers/**`, `packages/unimatrix/package.json`. These go beyond the D-024 list because `init-temp-home` runs `bin/unimatrix.js init` and reuses `e2e-harness.js` and `wire-fixture.js`. Accepted (D-029).
- `just negative-proof` runs only when `run=true`. The job uses `t1-provision` with every input the proof needs on (`ort`, `python`, `model`, `node`, `binary`). If it were under-provisioned, the positive control fails and the proof is ERROR, so no separate input check exists (R-09). Each case has three parts, in order (R-01, #6000):
  1. **Positive control.** Run the unmodified gate in the same job and require exit 0 with a `PASS` marker.
  2. **Injection.**
  3. **Fault-specific assertion.**

  A control that does not pass makes the proof ERROR (exit 2). A wrong-reason red therefore cannot satisfy the proof.
  - The controls run real product code (infra-smoke on the real binary; real `init` in setup). A real regression there fails the control, so the proof reports ERROR and the regression's own gate is red too. That is the expected outcome for a real-source break in control code (canary 15, D-046).
  - Work dir: `mktemp -d "${TMPDIR:-/tmp}/np.XXXXXX"`, never `RUNNER_TEMP` (same `assertTmpHome` constraint as §3.7).
  - The control only catches under-provisioning because gates refuse missing prerequisites: infra-smoke verifies the locked model (`model-ensure.sh --verify-only`) and exits 2 if absent, never letting the server download it (canary 11, f9df2cee; ADR-008).
  - **(a) MCP.**
    - Control: `just infra-smoke` on the real binary must PASS.
    - Inject: stage `<tmp>/np-bin/unimatrix`, a mode-0755 copy of `scripts/ci/negative-proof/mcp-corrupt-shim.py`, with the real `build-info.json` copied beside it. Run `UNIMATRIX_BINARY=<tmp>/np-bin/unimatrix NEGATIVE_PROOF_REAL_BINARY=<real> NEGATIVE_PROOF_SHIM_LOG=<tmp>/shim.log just infra-smoke`. `binary-verify` is unchanged and passes: it reads the copied `build-info.json`, and the shim passes `version` through.
    - Assert all of: exit 1; marker `T1-GATE infra-smoke FAIL`; `smoke-report.json` has `failed + error ≥ 1`; `shim.log` records ≥ 1 corrupted `tools/call` response. Fixture-setup errors caused by the corruption count as detection, per the §3.6 classification. A session-level abort (exit 2) never counts (R-31).
    - Runtime: the control plus the injection is about 2× smoke, on the critical path of machinery PRs only. The wall time is recorded in the testing report. If warm T1 on a machinery PR exceeds 15 min, the in-scope response is the smoke split rule (§3.6), which shrinks both runs.
  - **(b1) Layout, read-back.**
    - Control: `init-temp-home-setup` then `init-temp-home-verify` must PASS.
    - Inject: on a fresh setup, add `<16-hex>/remote.json`.
    - Assert all of: exactly 2 `remote.json` markers exist before verify; verify exits 1; marker `T1-GATE init-temp-home FAIL read-back`; the message contains `ambiguous`.
  - **(b2) Layout, install.**
    - Control: shared with (b1).
    - Inject: on a fresh setup, delete `install.json`.
    - Assert all of: `install.json` is absent; verify exits 1; marker `FAIL install-layout`.
  - Outcomes:
    - An injected run that exits 0 → proof FAIL (exit 1: detection broken).
    - A failed control, an injected run that exits 2, a missing marker or a missing fault signal → proof ERROR (exit 2: wrong-reason red, SR-20).
- **Shim contract (`mcp-corrupt-shim.py`, R-03).**
  - **Argv.** Let `args = argv[1:]`. Skip leading global options: `--project-dir <v>` and any `--<name>=<v>`. The shim intercepts only when the first remaining token is `serve` and `--stdio` appears among the tokens after it. That is exactly the harness form `[bin, "--project-dir", d, "serve", "--stdio"]` (`harness/client.py:110`). Every other argv is `os.execv(real, [real] + args)`, unchanged. This covers `version` (GH#685 preflight), `serve --foreground` (`daemon_server`, `conftest.py:345`) and `model-download`.
  - **Proxy.** The child is spawned with stderr inherited (the same fd, so readiness lines pass through unbuffered).
    - The stdin pump forwards bytes line by line and records the `id` of each request whose `method == "tools/call"`. On stdin EOF it closes the child's stdin.
    - The stdout pump passes newline-delimited JSON-RPC lines through byte-identically. The exception is a response whose `id` is a recorded `tools/call` id: its `result` is replaced with the string `"NEGATIVE_PROOF_CORRUPTED"`, and one JSON line is appended to `NEGATIVE_PROOF_SHIM_LOG`. Non-JSON lines pass through.
    - SIGTERM and SIGINT are forwarded to the child, and the shim exits with the child's exit code.
    - A missing or non-executable `NEGATIVE_PROOF_REAL_BINARY` makes the shim exit 2.
  - The shim has no standalone selftest (D-024). Every proof run validates it end to end:
    - `binary-verify` passes only if `version` is passed through;
    - the positive control passes on the real binary;
    - case (a) requires the shim log count ≥ 1 together with a test FAIL.

    A broken shim produces proof ERROR (red), never a false PASS.
- When `run=false`, the job prints `T1-GATE negative-proof PASS no-op (base=<sha>, 0 machinery paths)` and succeeds; it never sits pending.

### 3.9 W0 ratchet (C9) — ADR-012

- `scripts/ci/check-rust-file-size.js` (Node, zero deps; mirrors `check-test-count.js`) over `git ls-files 'crates/**/*.rs'`.
- Kind: `test` if under a crate's `tests/`, `benches/` or `examples/`, or reached (transitively) through a `#[cfg(test)]` / `#[cfg(any(..test..))]` out-of-line `mod x;` declaration (resolves `x.rs`, `x/mod.rs`, `#[path]`); otherwise `prod`. Names are not used for kind.
- Limits: prod 500 raw lines (R2), test 1,000 raw lines (R3), baseline-only exemptions (R5). R1: per-file count of inline `#[cfg(test)] mod x {` blocks, no-grow (warn). R4 excluded.
- Findings: unlisted over limit; listed grew; stale entry (now within limit or deleted); shrank but not tightened; kind changed; entry raised/added vs merge-base baseline without an `approved_raises` item naming a GH issue; R1 count grew; out-of-line test module not test-named.
- `size_ratchet_mode := "warn"` in the justfile. warn → findings as `::warning file=...::` + summary, exit 0; enforce → exit 1. Errors (bad baseline JSON, unresolvable merge-base, unreadable file) → exit 2 in both modes.
- `--write-baseline` and `--tighten` subcommands; baseline committed after lint remediation, regenerated if `main` moves before merge.
- **Gate 3b mode (D-023).** `just size-ratchet-gate` runs `check-rust-file-size.js --feature-gate <merge-base>`. It reports the ratchet findings for `.rs` files the feature created (`git diff --diff-filter=A`) or grew (raw lines > merge-base lines).
  - It exits 1 if any such finding lacks an `approved_raises` entry with a GH issue. Otherwise it exits 0. Errors exit 2.
  - Only the Gate 3b validator runs it. T1's `size-ratchet` job stays warn-only (`size_ratchet_mode := "warn"`).
  - **Renames are not creation (R-32, D-028).** The diff is `git diff --name-status -M <base> HEAD -- 'crates/**/*.rs'` (git's default 50% rename detection).
    1. A rename (`R*`) is the same file. Its current lines are compared with the old path's merge-base lines. A baseline entry that moves with it, at the same or fewer lines, is not a raise.
    2. Any other created file, or any grown file, that is still over its limit FAILs unless `approved_raises` links an issue. This includes split products. A split that leaves a file over its limit needs an `approved_raises` entry naming the split issue. There is no line-conservation exemption (D-028).

    The T1 ratchet's "entry raised/added vs merge-base" finding uses the same rename rule.
  - **Merge-base freshness (R-32).** The recipe runs `git fetch origin main` first, then computes `git merge-base origin/main HEAD` and prints the base SHA and its commit date. A fetch failure or no merge-base is exit 2 (Gate 3b blocker), never a pass against a stale base. A stale `origin/main` would make files merged to `main` after it look feature-created. In CI, `fetch-depth: 0` gives the same fresh base.

### 3.10 cargo-deny (C10) — ADR-013

- `scripts/ci/deny.toml` (not repo root). `just deny` runs `cargo deny --format json check --config scripts/ci/deny.toml <check>` once per check (`advisories`, `bans`, `licenses`) with modes `deny_advisories_mode`, `deny_bans_mode`, `deny_licenses_mode := "warn"`.
- `scripts/ci/deny.sh` classifies JSON output: check diagnostics → findings (warn: annotations, exit 0; deny: exit 1); non-zero exit with no check diagnostics, config/parse errors, advisory-DB fetch failure → exit 2. Three `T1-GATE deny-<check>` markers.

### 3.11 Gate result contract, verdict and slots (C11) — ADR-010

- Every gate script ends with one line `T1-GATE <gate> <PASS|WARN|FAIL|ERROR> [check-id] [detail]` and exits 0 (PASS/WARN), 1 (FAIL), 2 (ERROR). Consumers that must tell FAIL from ERROR (the negative proof, the `ci-pr` table, `t1-verdict` inputs) assert the marker, not the bare exit code.
- **No cross-OS exit-code probe (R-06, D-024).** On Windows and macOS cells, a recipe is a single `npm`/`node` command under the same shell `ci.yml` uses today (pwsh / bash), so only zero versus non-zero matters there. That is demonstrated on real cells by UO-01 canary (iii): a failing hook-client assert must turn the macOS and Windows `node-hook-client` cells red. A probe would only re-test `just` itself.
- Gate jobs declare `outputs: gate: <id>`, `mode: gating|warn|report-only`.
- `t1-verdict`: step `env: T1_NEEDS: ${{ toJSON(needs) }}` with `run: just t1-verdict` → `scripts/ci/t1-verdict.js` reads `process.env.T1_NEEDS`. There is no inline interpolation in `run:` (R-24).
  - Exit 2 if the set of `needs` keys differs from the registry's `gating` ∪ `warn` jobs.
  - Exit 1 if any of those results ≠ `success`. `failure`, `cancelled` and `skipped` all fail, and a matrix job with one failed cell reports `failure`.
  - Report-only jobs (`latency`) are not in `needs`.
  - Writes `t1-gates.json` (schema §6) and uploads it as artifact `t1-gates`.
  - This is the single check to make required after the baseline sweep, and the seed of the P4 manifest.
- Registry consistency (R-04, R-07): the `t1-verdict` needs-equality check above (exit 2) is the only automated workflow↔registry check. Cell drift is caught by `t1-evidence` at Gate 3c. AC-02/AC-03 (no cell or gating status lost) are proven once at Gate 3c: the validator compares the `t1-evidence` cell listing for HEAD with SCOPE inventory rows 1–10 (D-024). There is no inventory-floor file.
- `contract` slot: `just contract` prints `T1-GATE contract PASS 0 contract checks registered` and exits 0 after `binary-verify`. nan-026 replaces the recipe body only.
- `ci-selftest`: `node --test scripts/ci/test/*.test.js` (explicit glob; Linux only) covering logic that could fail open: quarantine validation, ratchet classifier and `--feature-gate`, scope evaluator (fixture git repo: unrelated change → no-op, machinery change → run, rename → run, no base → run), deny classifier, verdict, `t1-evidence` selection, and the `one-method-guard` mutation table. It has no tests of workflow YAML, the shim or `just` itself (D-024).
- `one-method-guard`: `scripts/ci/one-method-guard.js` (Node, zero deps) scans the retirement scope (§8) and fails on any hit (the AC-23 executable test; R-11).
  - Each line is matched with whitespace runs collapsed and quotes removed. Patterns:
    - `cargo test (--workspace|--lib)\b`
    - `cargo clippy --workspace\b`
    - `\bpytest\b.*\s-m\s*smoke\b` (also covers `python3 -m pytest … -m "smoke"`)
    - `PYTEST_ARGS=-m smoke`
    - `cargo audit\b`
  - Allowed: `cargo test -p …` and `just …` only. There is no allow marker (D-024). Explanatory or historical prose that matches is reworded in the same change (for example, "the workspace test run" rather than the literal command).
  - `ci-selftest` runs the mutation table (the variants in RISK-TEST-STRATEGY R-11).

### 3.12 Gate 3c and the single CI method (C12, C13) — ADR-014

- The Stage 3c tester and the Gate 3c validator (delivery and bugfix check sets) run `just ci-pr`, then `just t1-evidence` (`scripts/ci/t1-evidence.js`, R-05). `t1-evidence` works as follows:
  1. Checks `gh auth status` (exit 2 if unauthenticated). Lists runs with `gh run list --workflow t1.yml --limit 100 --json databaseId,status,conclusion,headSha,event,headBranch,createdAt` and keeps runs whose `headSha == git rev-parse HEAD`, filtered in code (the installed gh has no `--commit`, and some versions reject `--json attempt`). For a fork PR (`T1_EVIDENCE_FORK=1`) it uses `t1-pr.yml`. No run on HEAD → blocker.
  2. Any run on HEAD still `in_progress` or `queued` → blocker: "T1 still running on HEAD".
  3. Selects the newest completed run by `createdAt`. A run counts once; `gh` reports its latest attempt, so a "re-run failed jobs" attempt replaces the earlier one. Older runs on the same SHA (another branch, dispatch, a `main` seed) are listed with their conclusions but never selected over the newest. No cherry-picking.
  4. Jobs come from `gh api --paginate "repos/{owner}/{repo}/actions/runs/<id>/jobs?filter=latest&per_page=100"` (latest attempt per job; `gh run view --json jobs` stops at 30 jobs and would report cells missing). The attempt comes from `gh api repos/{owner}/{repo}/actions/runs/<id> --jq .run_attempt`. Each job is classified through the registry:
     - Gating and warn jobs must have conclusion `success`.
     - Report-only `latency` cells may be `failure`; they are shown but do not block.
     - Every expected cell must be present.
     - `t1 / t1-verdict` must be `success`.
     - Name mapping (R-29): job names come from the explicit template `<id> (os=<os>, node=<node>)` (§3.2), parsed by regex, not by matrix-key order. The reusable-workflow prefix `t1 / ` is required. Every registry cell must map to exactly one job, and an unmapped `t1 / ` job is a blocker.
     - The fixture `scripts/ci/test/fixtures/gh-run-view-jobs.json` is captured from a real T1 run on the feature branch (Wave 4), not hand-written. With it, `ci-selftest` covers: newest failed while an older run passed; a re-run attempt; `in_progress`; a missing cell.
  5. Prints `T1-GATE t1-evidence PASS run=<id> attempt=<n> sha=<HEAD>` and every job/cell conclusion. Any later commit (including report-only) needs a fresh citation.

  No run, a SHA mismatch, a missing cell or a non-success gating cell → blocker with a named reason. "Will run on PR" is never PASS.
- At Gate 3c the validator also:
  - compares the cell listing with SCOPE inventory rows 1–10 (AC-02/AC-03, once; see §3.11);
  - greps `t1*.yml` and the composite action for `${{` inside `run:` (R-24);
  - never classifies a failing test as pre-existing in prose: that needs an issue, an N ≥ 5 baseline on `origin/main` and a human register decision, then a `quarantine.json` entry if the test is in the gate selection (D-048, D-049; ADR-007).
- Gate 3b (validator) runs `just size-ratchet-gate` (D-023, §3.9).
- No draft PR is needed: a branch push runs T1.

## 4. Technology Decisions

| Decision | Choice | ADR |
|---|---|---|
| Entry point | `just` (pinned), repo-root `justfile`, logic in `scripts/ci/` | ADR-001 |
| Toolchain pin | 1.89.0 = MSRV = release toolchain, via exported `RUSTUP_TOOLCHAIN`; no `rust-toolchain(.toml)` | ADR-002 |
| Triggers | push (all branches, no tags) + dispatch; pull_request for fork heads only; shared reusable workflow | ADR-003 |
| Workflow files | `ci.yml`, `nan-024-e2e.yml` deleted; `t1.yml`, `t1-pr.yml`, `t1-jobs.yml` | ADR-004 |
| Build-once | one ubuntu-22.04 release build, artifact + `build-info.json`, SHA-verified consumers | ADR-005 |
| Rust caching | rust-cache per class, saved on all refs, `main` seeds | ADR-006 |
| Quarantine | cargo-nextest filterset from `quarantine.json`, exact-match validated | ADR-007 |
| Model cache | `model.lock` sha256 → cache key; verify after restore | ADR-008 |
| Read-back | source release `read_back_project_hash` unmodified; real init legs L + C | ADR-009 |
| Result contract | exit 0/1/2 + `T1-GATE` marker; `t1-verdict` + `t1-gates.json` | ADR-010 |
| Negative proof | merge-base pathspec scope, fail-safe; shim + post-init faults; marker-asserted | ADR-011 |
| W0 | Node script + baseline; R2/R3/R5 + R1 warn; R4 excluded; mode var | ADR-012 |
| cargo-deny | 3 checks, per-check mode, JSON classification | ADR-013 |
| Gate 3c | `just ci-pr` + `just t1-evidence`; retirement inventory | ADR-014 |

## 5. Integration Points

| Point | Direction | Contract |
|---|---|---|
| `release.yml` | none | Not edited; byte-identical to `main` (Gate 3c: `git diff --exit-code origin/main -- .github/workflows/release.yml`). |
| `.github/scripts/install-ort-linux.sh` + `ort-requirements.txt` | consumed | Called unmodified by `just ort-install` (skips if `/usr/local/lib/libonnxruntime.so` present and not in CI). |
| infra-001 `harness/`, `suites/`, `pytest.ini` | consumed | Unmodified. Binary via `UNIMATRIX_BINARY` env only; GH#685 preflight satisfied by same-SHA build. |
| `cloud-cycle-lib.sh` (`read_back_project_hash`) | consumed | Sourced unmodified. The caller defines `log()` and `fail()` before sourcing (the lib chain does not define them; `docker-http-posture-smoke.sh:32-33` is the release-side definer). T1's `fail()` prints the `T1-GATE init-temp-home FAIL read-back <msg>` marker and exits 1. |
| `packages/unimatrix` npm scripts | consumed | `test:hook-client`, `test:package`, `test:opencode-plugin`, `test:audit-suites`, `test:wiring-e2e`, `test:hook-client:layer2` unchanged. |
| `packages/unimatrix/test/helpers/real-server.js` | edited | `UNIMATRIX_BINARY` first. Test-only; not shipped in `lib/`; no size-gate impact. |
| `packages/unimatrix/test/run-hook-client.js` | edited (comments) | Workflow references updated to `t1-jobs.yml`. |
| `product/test/infra-001/Dockerfile` | edited | Remove `RUN cargo test --lib --workspace`. Not used by `release.yml` (release builds the root `Dockerfile`). |
| Rust sources (4 clippy sites, 2 fmt files) | edited | Attribute-only in production (`cap_ceiling.rs`); rest test-only or whitespace. |
| GH branch protection | none (handoff) | No required checks are added in this feature (non-goal). Handoff, after the baseline sweep (D-025): make only `t1 / t1-verdict` required, and enable "require branches to be up to date before merging". A push run tests the branch head; the up-to-date rule makes that head contain `main`, which restores merge-result coverage. The skipped same-repo `t1` check from `t1-pr.yml` is not required, and GitHub treats skipped checks as passing. |
| nan-026 | extension | Fills `just contract`; job already downloads and verifies the build-once binary. |
| nan-027 | extension | Reuses `t1-jobs.yml` via `workflow_call`, `build-info.json`, `t1-gates.json`; decides whether T1 keeps running on `main`. |
| nan-029 | extension | Reads `scripts/ci/quarantine.json` and nextest JUnit XML. |

### Release-shared file evidence (SR-11, SR-21, D-014)

| File | Change | Release-side evidence |
|---|---|---|
| `release.yml` | none | byte-identity diff at Gate 3c |
| `install-ort-linux.sh`, `ort-requirements.txt` | none | byte-identity diff |
| infra-001 `harness/**`, `suites/**`, `pytest.ini`, `scripts/*.sh` | none | byte-identity diff; the release parity job imports the same bytes |
| `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`, root `Dockerfile`, `.dockerignore` | none | byte-identity diff; `toolchain-guard` proves pin parity (1.89) |
| Rust sources (lint remediation) | 1 production attribute + test/whitespace edits | built and tested by T1 at 1.89.0, the release compiler; `infra-smoke` green on the same build |

Any delivery deviation that edits a file in the first four rows must confirm the file is covered by the negative-proof globs (§3.8), run the matching `product/test/infra-001/scripts/release-gate-*-logic-test.sh` scripts, and record their output in the testing report. A deviation without that evidence is a Gate 3c FAIL.

## 6. Integration Surface

| Integration point | Type / signature | Source |
|---|---|---|
| `justfile` variables | `rust_pin := "1.89.0"`, `just_version`, `nextest_version`, `deny_version`, `size_ratchet_mode := "warn"`, `deny_advisories_mode`/`deny_bans_mode`/`deny_licenses_mode := "warn"`, `INFRA_SMOKE_MARK := "smoke"` | new (C1) |
| `justfile` exports | `RUSTUP_TOOLCHAIN`, `CARGO_TERM_COLOR`, `UNIMATRIX_MODEL_CACHE` | new (C1) |
| Gate recipes | `rust-fmt rust-clippy rust-test rust-test-build build-release binary-verify infra-smoke infra-suite init-temp-home init-temp-home-setup <dir> init-temp-home-verify <dir> node-hook-client node-package node-zero-deps node-size node-audit-suites node-test-count node-wiring-e2e node-wiring-local parity-layer2 latency-report <out> inference-sites toolchain-guard size-ratchet deny contract ci-selftest one-method-guard negative-proof-scope negative-proof t1-verdict` | new (C1) |
| Support recipes | `ci-pr ci-env tools tools-check toolchain ort-install py-deps model-ensure e2e-cert <dir> t1-evidence parity-drift size-ratchet-gate` | new (C1); `parity-drift` wraps `scripts/check-parity-drift.sh`, local only |
| Gate marker | `T1-GATE <gate> <PASS\|WARN\|FAIL\|ERROR> [check-id] [detail]` on stdout, last line | new (C11) |
| Exit codes | 0 pass/warn, 1 finding/fail, 2 tool/config/setup error | new (C11) |
| `UNIMATRIX_BINARY` | absolute path to server binary; required by every binary consumer recipe | existing env (conftest.py), now mandatory at recipe layer |
| `E2E_SERVER_BINARY`, `E2E_REQUIRE_LOCAL` | set by `node-wiring-local` from `UNIMATRIX_BINARY`, `1` | existing (wiring-e2e-local.test.js) |
| `NEGATIVE_PROOF_REAL_BINARY` | real binary path read by the shim | new (C8) |
| `NEGATIVE_PROOF_SHIM_LOG` | path; shim appends one JSON line `{"id": <jsonrpc id>, "method": "tools/call"}` per corrupted response | new (C8) |
| Shim argv contract | intercept iff, after skipping leading `--project-dir <v>` / `--<name>=<v>`, first token is `serve` and `--stdio` follows; else `execv(real, [real]+args)` | new (C8); harness `client.py:110`, `conftest.py:345` |
| `.github/actions/t1-provision` | composite action; flag inputs `rust`, `ort`, `python`, `model`, `node`, `binary`, `nextest-deny` (strings, compared `== 'true'`); value inputs `cache-class`, `node-version` (used only in `with:`, never in `if:` or `run:`); env out `T1_NEXTEST_DENY`, `UNIMATRIX_BINARY`; every `run:` has `shell: bash` | new (C2) |
| Matrix job name convention | `<id> (os=${{ matrix.os }}, node=${{ matrix.node }})` | new (C2); parsed by `t1-evidence` |
| `scripts/ci/t1-registry.json` | `{"version": 1, "jobs": [{"id": str, "mode": "gating"\|"warn"\|"report-only", "cells": [{"os": str, "node": str\|null}]}]}` | new (C11); read by `t1-verdict`, `t1-evidence` |
| `scripts/ci/nextest.toml` | nextest config, profile `ci` (fail-fast off, retries 0, slow-timeout 60s×5, `serial` test-group) | new (C5) |
| Artifact `t1-server-linux-x64` | files `unimatrix`, `build-info.json` | new (C4) |
| `build-info.json` | `{"sha": str, "dirty": bool, "version": str, "toolchain": "1.89.0", "profile": "release", "rustflags": str, "built_at": RFC3339}` | new (C4) |
| `scripts/ci/quarantine.json` | `{"version": 1, "entries": [{"binary_id": str, "test": str, "issue": int, "reason": str, "added": "YYYY-MM-DD"}]}`; `binary_id`/`test` are nextest identifiers | new (C5); consumed by nan-029 |
| `scripts/ci/model.lock` | `{"version": 1, "models": [{"dir": str, "source": "sentence-transformers/all-MiniLM-L6-v2", "files": {"model.onnx": sha256, "tokenizer.json": sha256}}]}` | new (C6) |
| `scripts/ci/rust-size-baseline.json` | `{"version": 1, "limits": {"prod": 500, "test": 1000}, "files": {path: {"kind": "prod"\|"test", "lines": int, "inline_test_mods": int}}, "approved_raises": [{"path": str, "issue": int, "lines": int}]}` | new (C9) |
| `scripts/ci/negative-proof-paths.txt` | one git `:(glob)` pathspec per line; `#` comments | new (C8) |
| `scripts/ci/deny.toml` | cargo-deny config (advisories, bans, licenses sections) | new (C10) |
| `scripts/ci/requirements-infra.txt` | exact pins: pytest, pytest-timeout, pytest-json-report | new (C6) |
| `t1-gates.json` | `{"version": 1, "sha": str, "run_id": str, "event": str, "gates": [{"name": str, "result": "success"\|"failure"\|"cancelled"\|"skipped", "mode": "gating"\|"warn"\|"report-only"}]}` | new (C11); P4 seed |
| `smoke-timing.json` | `{"sha": str, "mark": str, "collected": int, "passed": int, "failed": int, "xfailed": int, "wall_s": float, "durations": [{"nodeid": str, "s": float}]}` | new (C6) |
| `read_back_project_hash <cred_root> [fail_prefix]` | bash; sets `PROJECT_HASH`; `fail` on 0 or >1 `<hash>/remote.json` | existing, `cloud-cycle-lib.sh:153` |
| `computeProjectHash(projectRoot)` | JS; first 16 hex of SHA-256 | existing, `lib/hook-client/config.js` |
| e2e helpers | `startStub(cert)`, `bundleFor(stub, cert)`, `initBundle(cli, s, cwd, home, o)`, `makeFixture()`, `stagedCli()` | existing, `test/helpers/e2e-harness.js`, `wire-fixture.js` |
| Check names | `t1 / <job id>` from §3.3 on push and fork-PR paths | new (C2) |

## 7. Modularity Accounting (standard #693: ≤1,000 code lines per new file; W0 R2 applies only to `.rs`)

| File | Est. lines | Notes |
|---|---|---|
| `justfile` | 220 | one-liners + vars |
| `.github/workflows/t1-jobs.yml` | 480 | YAML |
| `.github/workflows/t1.yml`, `t1-pr.yml` | 25 each | |
| `scripts/ci/rust-test.sh` | 140 | incl. override validation (D-032) |
| `scripts/ci/quarantine.js` | 180 | validate + filterset |
| `scripts/ci/infra-smoke.sh` | 120 | |
| `scripts/ci/model-ensure.sh` | 90 | |
| `scripts/ci/init-temp-home.js` | 200 | setup legs L/C |
| `scripts/ci/init-temp-home-verify.sh` | 110 | |
| `scripts/ci/negative-proof-scope.sh` | 90 | |
| `scripts/ci/negative-proof.sh` | 170 | |
| `scripts/ci/negative-proof/mcp-corrupt-shim.py` | 140 | |
| `scripts/ci/check-rust-file-size.js` | 500 | largest new script; incl. `--feature-gate` |
| `scripts/ci/deny.sh` | 120 | |
| `scripts/ci/t1-verdict.js` | 140 | |
| `scripts/ci/t1-evidence.js` | 160 | local only |
| `scripts/ci/one-method-guard.js` | 100 | strict, no allow markers |
| `.github/actions/t1-provision/action.yml` | 120 | composite provisioning |
| `scripts/ci/t1-registry.json`, `scripts/ci/nextest.toml` | — | data/config (registry: id, mode, cells only) |
| `scripts/ci/toolchain-guard.sh` | 70 | |
| `scripts/ci/test/*.test.js` (7 files: quarantine, ratchet, scope, deny, verdict, evidence, guard) | 100–300 each | |
| data files (`quarantine.json`, `model.lock`, baseline, paths, deny.toml, requirements) | — | baseline ≈ 150 entries |

No new file approaches the cap. Edited Rust files shrink or keep their line count, so the W0 baseline (generated after remediation) is unaffected.

**Sizing (SR-07, D-012):** 13 components, about 3,150 new lines (after the D-024 simplification and the D-032 restore, down from about 4,100) of script/YAML/tests plus markdown edits, and 4 lint fixes. No cut is forced. If Wave 1 measurements show a warm T1 run over 15 min, the in-scope response is the smoke split rule (C6), not a cut. Should effort overrun at Gate 3b, the escalation-only cut list in order is: (1) R1 inline-test count and naming warnings (C9); (2) negative-proof case b2 (b1 stays); (3) `t1-evidence` automation (validator cites manually). None is proposed for cutting now.

## 8. Superseded-Path Retirement (D-019, AC-23)

| # | Path | Retired form | Replacement |
|---|---|---|---|
| 1 | `.github/workflows/ci.yml` | whole file | deleted → `t1*.yml` |
| 2 | `.github/workflows/nan-024-e2e.yml` | whole file incl. `push: feature/nan-024` | deleted → `t1*.yml` |
| 3 | duplicate `test-count` job | second run | single `node-audit` step |
| 4 | `.claude/protocols/uni/uni-delivery-protocol.md` Stage 3c tester prompt | unit + `pytest -m smoke` instructions | `just ci-pr`, `just infra-suite`, `just t1-evidence` |
| 5 | same, Gate 3c prompt | "Verify integration smoke tests (pytest -m smoke) passed" | verify `just ci-pr` table + `just t1-evidence` citation on HEAD |
| 6 | same, "Cargo Output Truncation" | `cargo test --workspace` hardened line, `cargo clippy --workspace -- -D warnings`, `cargo audit` | `just rust-test`, `just rust-clippy`, `just deny` |
| 7 | `.claude/protocols/uni/uni-bugfix-protocol.md` (~309–312, ~549–552) | cargo test/clippy/pytest smoke | `just ci-pr` + `just t1-evidence` |
| 8 | `.claude/agents/uni/uni-validator.md` (~109 500-line rule, ~172–174, ~281) | subjective 500-line FAIL, cargo test, pytest smoke | Gate 3b: `just size-ratchet-gate` (a finding on a created or grown file is FAIL unless `approved_raises` links an issue, D-023). Gate 3c: `just ci-pr`, `just t1-evidence`, the one-time inventory comparison and the `${{` grep |
| 9 | `.claude/agents/uni/uni-tester.md` (~114–116, 238, 271, 333–334) | cargo test, pytest smoke | `just rust-test`, `just infra-smoke`, `just infra-suite` |
| 10 | `.claude/agents/uni/uni-scrum-master.md` (~197–200) | cargo test/clippy block | `just rust-test`, `just rust-clippy` |
| 11 | `.claude/agents/uni/uni-rust-dev.md` (104–105, 158) | workspace fmt/clippy/test gate lines | `just rust-fmt`, `just rust-clippy`, `just rust-test` (per-crate `cargo test -p` inner loop stays) |
| 12 | `.claude/rules/rust-workspace.md` (21–24, 36, 51–59, 127–128, 138) | mandated workspace `cargo test`/`clippy`/`audit` forms; explanatory prose quoting them | rule points to `just rust-test` (which carries the hardened invocation), `just rust-clippy` and `just deny`; prose reworded (strict guard, no allow marker) |
| 13 | `.claude/skills/uni-release/SKILL.md` (138, 291) | `cargo test --workspace --no-run` | `just rust-test-build` |
| 14 | `product/test/infra-001/USAGE-PROTOCOL.md` (111, 148, 164, 172–174, 211, 318, 328, 342; `PYTEST_ARGS="-m smoke" docker compose` line 90) | `pytest -m smoke`, `cargo test --lib` gate instructions, Docker smoke | `just infra-smoke`, `just infra-suite`, `just rust-test`; Docker sections relabelled "container portability check — not a gate" |
| 15 | `product/test/infra-001/Dockerfile` | builder `RUN cargo test --lib --workspace` | removed (#979) |
| 16 | `packages/unimatrix/test/run-hook-client.js` comments | `ci.yml` / `nan-024-e2e.yml` references | `t1-jobs.yml` |
| 17 | `CLAUDE.md` | no statement of the CI method | one line: CI runs only through `just` (`just ci-pr` locally; T1 runs the same recipes) (D-022) |

`one-method-guard` scope: `CLAUDE.md`, `.github/workflows/`, `.claude/agents/uni/`, `.claude/protocols/uni/`, `.claude/rules/`, `.claude/skills/uni-*/`, `product/test/infra-001/USAGE-PROTOCOL.md`, `README.md`. Retired regexes: `cargo test --workspace`, `cargo test --lib`, `cargo clippy --workspace`, `pytest[^\n]*-m smoke`, `PYTEST_ARGS="-m smoke"`, `cargo audit`. `justfile` and `scripts/ci/` are exempt. No allow marker exists: every hit in scope is reworded or replaced. Out of scope (D-022: the guard covers the `uni` workflow only): `.claude/agents/ndp/`, `.claude/protocols/implementation-protocol.md` and `.claude/protocols/swarm-protocol.md`. Follow-up GH #1070 decides keep or archive for them.

## 9. Risk Coverage (SR-01..SR-22)

| SR | Resolution |
|---|---|
| SR-01 | No `rust-toolchain(.toml)`; pin exported only to `just` children; `toolchain-guard` fails if a tracked rustup override file exists or if pin major.minor ≠ `Cargo.toml rust-version` ≠ `release.yml` `dtolnay/rust-toolchain@X` ≠ root `Dockerfile` `RUST_VERSION` ≠ infra-001 `rust:X` (ADR-002) |
| SR-02 | Measured: 4 findings at 1.89.0, 0 at 1.97.1; fmt 3 hunks both. `-D warnings` kept |
| SR-03 | Wave 1 measures cold/warm build and smoke; `main` cache seeding; 15-min budget applies to warm runs only (D-026), cold reported separately; smoke split selector (ADR-006, ADR-008) |
| SR-04 | `model.lock` key, verify-after-restore, bounded retry with explicit miss warning (ADR-008) |
| SR-05 | Consumers on ubuntu-22.04; `binary-verify` does chmod + SHA + version; `ort-install` per consumer (ADR-005) |
| SR-06 | Fixed shells (bash / pwsh), shell-neutral Node recipes, `[linux]` guards; per-cell test-count guard unchanged (ADR-001) |
| SR-07 | §7 sizing; no cut; escalation-only list |
| SR-08 | §8 inventory + `one-method-guard` as executable AC-23 test |
| SR-09 | Path + declaration-graph classification, kind stored in baseline, kind-change finding, baseline written by the checking script (ADR-012) |
| SR-10 | Exit 2 for tool/config/parse errors in warn mode, distinct from findings (ADR-010, ADR-012, ADR-013) |
| SR-11 | Zero release-shared edits planned; evidence table §5; deviation rule |
| SR-12 | Exact-one-match validation; stale/over-broad entry → exit 2 (ADR-007) |
| SR-13 | Recipes require `UNIMATRIX_BINARY` and verify `build-info.json` SHA; no fallback at recipe layer (ADR-005) |
| SR-14 | USAGE-PROTOCOL Docker smoke retired in the same change (§8 row 14) |
| SR-15 | `t1.yml` push trigger runs from the branch's own file pre-merge; `workflow_dispatch` only works once `t1.yml` is on `main` (documented) |
| SR-16 | `RUSTUP_TOOLCHAIN` export, `binary-verify`, `ci-pr` NOT-RUN list |
| SR-17 | `t1-evidence` keys on `headSha == git rev-parse HEAD` and all job conclusions (ADR-014) |
| R-01 (RTS) | Same-job positive control before each injection + fault-specific signal (shim counter, marker counts) (ADR-011) |
| R-02 (RTS) | `scripts/ci/nextest.toml` `serial` group, slow-timeout, Wave 1 3× delta triage (ADR-007) |
| R-03 (RTS) | Exact shim argv contract + executed framing truth table (ADR-011) |
| R-04/R-05/R-07 (RTS) | `t1-registry.json` (id, mode, cells) drives `t1-verdict` needs-equality (runtime, exit 2) and `t1-evidence` cell completeness. Gate 3c compares cells with the SCOPE inventory once. No workflow parser (D-024) (ADR-010, ADR-014) |
| R-09/R-10/R-12 (RTS) | Single `t1-provision` composite; `just ci-env` exports the pin and model-cache path before cache steps; recipes exit 2 on a missing prerequisite; proof control catches an under-provisioned proof (ADR-004, ADR-006, ADR-008, ADR-011) |
| R-11 (RTS) | Normalised-line regexes and mutation table; `CLAUDE.md` in scope; strict, no allow marker; matching prose reworded (ADR-014) |
| R-06 (RTS) | No probe (D-024). Single-command recipes under today's shells; UO-01 canary (iii) shows the macOS and Windows hook-client cells red on a real failure (ADR-010) |
| R-08 (RTS) | Broad globs (`.github/**`, `justfile`, `scripts/ci/**`, `product/test/infra-001/**`, `packages/unimatrix/{lib,bin,test/helpers}/**`, `package.json`); no self-audit (D-024) (ADR-011) |
| R-24 (RTS) | `T1_NEEDS` via `env:`; no `${{` in `run:` (Gate 3c grep); logged paths neutralise `::` (ADR-010, ADR-011) |
| R-26 (RTS) | Checkout first; string-compared `if:`; `shell: bash` (GitHub-required); `ci-env` Linux-only; a missing prerequisite exits 2, so under-provisioning is red (ADR-004) |
| R-27 (RTS) | Accepted residual (D-024). A cell removed from both files is caught at Gate 3c by comparison with the SCOPE inventory, not by CI. After merge, removing a cell is a reviewed workflow change (ADR-010) |
| R-28 (RTS) | Every override filter must match ≥ 1 test via `cargo nextest list -E` (exit 2) (D-032); `# shared:` comment convention; model-ensure precedes tests (ADR-007) |
| R-29 (RTS) | Explicit order-independent matrix job names; real-run `gh` fixture; newest-run-wins with named blocker (ADR-014) |
| R-30 (RTS) | Eliminated: no allow marker (D-024) (ADR-014) |
| R-32 (RTS) | Size gate: a `-M` rename is the same file; any other created or grown file over its limit (split products included) FAILs without an issue-linked `approved_raises` (D-028); fetch, then merge-base; exit 2 if stale or unavailable (ADR-012) |
| R-31 (RTS) | infra-smoke FAIL = `failed + error ≥ 1` with `collected > 0`; session abort stays ERROR; proof wall time recorded, smoke split is the lever (ADR-010, ADR-011) |
| SR-18 | Same-repo: push only, exactly one run per SHA (PR or not). Fork: pull_request only. Same-repo PR event creates one skipped check named `t1`, which collides with no gate name (ADR-003) |
| SR-19 | Merge-base diff (not `before`), `--no-renames`, fail-safe run on any error, logged paths (ADR-011) |
| SR-20 | Expected exit 1 plus exact `T1-GATE <gate> FAIL [check]` marker; exit 2 or missing marker = proof ERROR; JSON-report check separates test failure from session abort (ADR-010, ADR-011) |
| SR-21 | Release safety never inferred from T1; release-shared byte-identity at Gate 3c |
| SR-22 | Quarantine validation is inside `just rust-test` (local and CI identical); format check only, no API (D-020 as reworded by D-031) |

## 10. Behavioral Outcomes (UO-01..UO-14) from the real invocation path

Canary branch pushes are decided (D-027, D-034). Delivery pushes up to 16 short-lived canary branches (one per scenario) from feature HEAD for real-run evidence (UO-01/02/08/09/12, plus R-06 via UO-01 (iii)), and deletes each branch once its run ID and result are captured in the testing report.

| UO | Path | How it holds |
|---|---|---|
| UO-01 | push to same-repo PR branch → `t1.yml`; fork PR → `t1-pr.yml` | every gate job named `t1 / <gate>`; `t1-verdict` red names failing gates; negative proof demonstrates MCP/layout detection; advisory until required |
| UO-02 | same | infra-001 drives MCP over stdio against the binary; no source-path coupling; W0 is warn-only |
| UO-03 | `just ci-pr` | same recipes, `RUSTUP_TOOLCHAIN` pin, `binary-verify`; NOT-RUN list printed |
| UO-04 | push with no PR; dispatch | `t1.yml` on that SHA incl. all Node cells |
| UO-05 | Gate 3c | `just ci-pr` + `just t1-evidence` (SHA-matched) |
| UO-06 | machinery change | scope `run=true` → injections asserted |
| UO-07 | unrelated change | scope `run=false` → explicit no-op PASS; job always completes |
| UO-08 | quarantine entry | `issue` missing/invalid → `rust-test` exit 2 → red |
| UO-09 | file growth | `size-ratchet` WARN annotation, job green |
| UO-10 | dependency issue | `deny-<check>` WARN, job green |
| UO-11 | tag | T1 never triggers on tags; `release.yml` byte-identical; pin parity guarded |
| UO-12 | nan-026 | edits `contract` recipe only; job, needs and verdict wiring exist |
| UO-13 | fork PR | `pull_request`, `contents: read`, no secrets |
| UO-14 | "how to run CI" | justfile only; `one-method-guard` enforces |

## 11. Related Issues

- **#979**: closed by C13 (Dockerfile) plus T1's independent `rust-test` and `infra-smoke` jobs.
- **#1044, #1039, #756, #688, #1063 (init part)**: closed by C3, ADR-003, C3 measurement, C7.
- **#970**: narrowed. The ratchet absorbs its measurement and no-grow logic, using D-018 raw-line limits instead of #970's code-only 1,000 cap. Remaining in #970: Gate 3b auto-filing/commenting of `refactor(...)` issues from `just size-ratchet` findings. The synthesizer updates #970 to say so.
- **#693**: for `.rs` files, its 1,000/600 code-only cap is superseded by D-018 limits held by the W0 ratchet. #693 stays open as the PL-10 modularity standard (design-time obligation, delivery-time loud capture), with its "measure" rule pointing at `just size-ratchet`. The synthesizer comments on #693.

## 12. Answers to Specification Open Questions

- **OQ-01:** Not adopted as written. The spec's name rule (`tests/`, `tests.rs`, `*_tests.rs`) misclassifies the 10 out-of-line `#[cfg(test)]` modules named `tests_*`/`usage_test_hooks`. Kind = path (`tests/`, `benches/`, `examples/`) or reachability through a `cfg(test)` out-of-line `mod` declaration (ADR-012). The specification must align §2 to this rule.
- **OQ-02:** Resolved by ADR-003. It covers a branch with no PR, a branch with a PR, a fork PR and the bootstrap push.
- **OQ-03:** No release-shared file changes. `conftest.py` is untouched because the shim enters via `UNIMATRIX_BINARY`. The infra-001 Dockerfile is not release-shared, since `release.yml` builds the root `Dockerfile`.
- **OQ-04:** Measured: 4 findings at 1.89.0. No D-012 escalation.
- **OQ-05:** Decided (D-026). The 15-min budget applies to warm runs only. Cold timings are measured in Wave 1 and reported. A warm overrun triggers the smoke split rule. PL-SHIP is not marked proven at retro.
- **OQ-B (canaries):** Decided (D-027). See §10.
- **OQ-07:** See open question 1 below.

## 13. Open Questions

1. **Spec OQ-07 (UO-07 live evidence):** before merge, every branch's diff against `main` contains the T1 machinery, so a live no-op run is impossible on the feature PR. Evidence is the `ci-selftest` fixture-repo cases plus the first post-merge unrelated run. A dispatch input that overrides the scope base was rejected because it would give Gate 3c citations a skip lever.
2. **Cache budget:** three Rust cache classes plus `release.yml`'s caches share the repo's 10 GB. If Wave 1 sees eviction thrash, restrict saving to `main` (one-line change in ADR-006). nan-027 revisits.
3. **T1 on `main` pushes:** kept for cache seeding and post-merge signal until nan-027 decides whether T2 supersedes it. A rebase-merge that keeps the branch head SHA produces a second run on that SHA. Squash/merge commits do not.

Resolved: retirement scope (D-022); Unimatrix #5973 corrected at retro (D-026); canaries (D-027); negative-proof glob additions `packages/unimatrix/bin/**`, `test/helpers/**`, `package.json` accepted (D-029).
