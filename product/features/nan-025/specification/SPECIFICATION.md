# nan-025 — Specification: PR Gate (CI tier T1)

GH #1064. Absorbs #1044, #1039, #979, #756, #688, #1063 (init part). Capability PL-SHIP (#5980).

Binding inputs:
- SCOPE.md
- DECISIONS.md (D-001..D-034)
- SCOPE-RISK-ASSESSMENT.md (SR-01..SR-22)
- `architecture/ARCHITECTURE.md`
- RISK-TEST-STRATEGY.md (R-01..R-31)

ADRs (Unimatrix IDs):

| ADR | ID | ADR | ID |
|---|---|---|---|
| ADR-001 | #5982 | ADR-008 | #5989 |
| ADR-002 | #5983 | ADR-009 | #5990 |
| ADR-003 | #6022 | ADR-010 | #6015 |
| ADR-004 | #6013 | ADR-011 | #6021 |
| ADR-005 | #5986 | ADR-012 | #6020 |
| ADR-006 | #6005 | ADR-013 | #5994 |
| ADR-007 | #6023 | ADR-014 | #6018 |

Where this spec names a concrete mechanism, the cited ADR and ARCHITECTURE section are the authority.

FR numbers are stable across revisions. Withdrawn FRs (D-024 simplification) keep their number, marked **withdrawn**.

## 1. Objective

Prove PR behavior at the PR, not at the release tag. Replace `ci.yml` and `nan-024-e2e.yml` with one T1 workflow family whose every step calls a `just` recipe.

T1 runs every current check with no lost cell. It adds:
- Rust hygiene and Rust unit tests;
- native infra-001 smoke;
- real `init`;
- the W0 ratchet;
- cargo-deny;
- an automated negative proof.

It runs against one build-once release binary. Local runs, T1 and Gate 3c (delivery and bugfix) call the same recipes. After delivery, that is the only CI method in the `uni` workflow.

## 2. Domain Model / Ubiquitous Language

| Term | Definition |
|------|------------|
| **T1** | The PR-tier workflow family (ADR-003). It is logically one workflow with two triggers:<br>- **`t1-jobs.yml`** (`workflow_call`) holds every gate job.<br>- **`t1.yml`** runs on push (all branches, no tags) and on `workflow_dispatch`.<br>- **`t1-pr.yml`** runs on `pull_request` to `main`, for fork heads only. |
| **Gate / check name** | A job in `t1-jobs.yml`, reported as `t1 / <job id>`. A matrix job is named `<id> (os=<os>, node=<node>)`, for example `t1 / node-hook-client (os=windows-latest, node=18)`, regardless of matrix-key order (ARCH §3.2). |
| **Gate registry** | `scripts/ci/t1-registry.json`. It lists every gate job with its id, mode (`gating` \| `warn` \| `report-only`) and expected cells `{os, node}`. It has no other fields. Only `t1-verdict` (needs equality) and `t1-evidence` (cell completeness) read it (D-024). |
| **Cell** | One (OS, Node) or (OS) instance of a gate. Its identity is the verbatim OS label plus the Node version. |
| **Inventory rows 1–10** | The SCOPE "Current check inventory" table. It is the reference for the one-time Gate 3c cell comparison (FR-64). |
| **Gating / warn / report-only** | **Gating**: a non-success result makes `t1-verdict` red.<br>**Warn**: findings exit 0 with `::warning::`; tool, config or setup errors exit 2 and are red.<br>**Report-only**: runs with `continue-on-error` and is not in `t1-verdict.needs` (latency). |
| **Required** | A branch-protection required status check. This feature adds none. In the handoff (D-025), only `t1 / t1-verdict` becomes required, together with "require branches to be up to date before merging" (FR-66). |
| **Recipe** | A target in the repo-root `justfile`. Recipes are one-line calls into `scripts/ci/*`. A recipe never skips on a missing prerequisite: a missing tool, ORT, model or binary is exit 2. |
| **`t1-provision`** | The composite action `.github/actions/t1-provision/action.yml`. It is the only provisioning path. Its inputs are `rust`, `ort`, `python`, `model`, `node` and `binary`; they are strings, compared `== 'true'`. |
| **`just ci-env`** | A `[linux]` recipe, run only when `rust` or `model` is `'true'`. It appends `RUSTUP_TOOLCHAIN=<rust_pin>` and `UNIMATRIX_MODEL_CACHE=<dir>` to `$GITHUB_ENV`. It is the single source for the rust-cache key and for the model-cache path. |
| **`just ci-pr`** | The local aggregate for the Linux subset. It continues past failures and prints a `T1-GATE` table. It exits 1 if any gate failed and 2 if any errored (ERROR takes precedence). It ends with a NOT RUN LOCALLY list. |
| **Gate result contract** | The last stdout line is `T1-GATE <gate> <PASS\|WARN\|FAIL\|ERROR> [check-id] [detail]`. Exit 0 means pass or warn, 1 means finding or fail, 2 means tool, config or setup error. Consumers that must tell FAIL from ERROR assert the marker (ADR-010). |
| **Toolchain pin** | `rust_pin := "1.89.0"`, exported to every `just` child as `RUSTUP_TOOLCHAIN`. There is no `rust-toolchain(.toml)` file (ADR-002). |
| **Build-once binary** | Artifact `t1-server-linux-x64`, containing `unimatrix` and `build-info.json` `{sha, dirty, version, toolchain, profile, rustflags, built_at}` (ADR-005). |
| **`binary-verify`** | A dependency of every binary consumer. It requires `UNIMATRIX_BINARY` to be set and be a file (exit 2 otherwise), then runs `chmod +x`. It checks that `build-info.json` sits beside the binary with `sha` equal to HEAD; a dirty tree is allowed locally only, with a warning. It checks that `<bin> version` equals the workspace version. It has no bypass. |
| **Binary consumer** | infra-smoke, init-temp-home, node-wiring-local, parity-layer2, contract, negative-proof. |
| **HEAD SHA** | `git rev-parse HEAD`. A run "on HEAD" has `headSha` equal to it. |
| **Quarantine list** | `scripts/ci/quarantine.json`. Each entry is `{binary_id, test, issue, reason, added}`, using nextest identifiers. The list becomes a nextest exclusion filterset. Doctests are not quarantinable. nan-029 consumes it (ADR-007). |
| **Nextest profile** | `scripts/ci/nextest.toml`, profile `ci`: `fail-fast = false`, `retries = 0`, and `slow-timeout = 60s × 5`. A test terminated by the slow-timeout is a FAIL. Test-group `serial` has `max-threads = 1`. |
| **`serial` override** | A `[[profile.ci.overrides]]` filter that assigns a shared-state test to `serial`, preceded by a `# shared: <path\|static\|port>` comment. This is a Gate 3b review convention and is not machine-validated (D-024). It is not quarantine. |
| **Model lock** | `scripts/ci/model.lock`, holding the sha256 of each model file. The cache key is `t1-model-v1-<hash of model.lock>` (ADR-008). |
| **W0 ratchet** | `scripts/ci/check-rust-file-size.js` plus `scripts/ci/rust-size-baseline.json` (ADR-012). In T1 it is warn-only. In Gate 3b it runs in feature-gate mode (FR-63). |
| **Test file / production file (W0)** | A `crates/**/*.rs` file is a **test file** if either:<br>- it is under a crate's `tests/`, `benches/` or `examples/`; or<br>- it is reached transitively through a `#[cfg(test)]` / `#[cfg(any(..test..))]` out-of-line `mod x;` (resolving `x.rs`, `x/mod.rs` and `#[path]`).<br>Every other file is a **production file**. File names are not used for classification. |
| **Raw lines** | The `wc -l` count, with comments and blanks included. |
| **W0 baseline** | Per file: `{kind, lines, inline_test_mods}`, plus `approved_raises: [{path, issue, lines}]`. It is written only by the checking script. It is the only exemption path (R5). |
| **T1 machinery** | The broad globs in `scripts/ci/negative-proof-paths.txt` (FR-48). |
| **Negative proof** | Three cases: (a) MCP shim, (b1) duplicate `remote.json` (read-back), (b2) missing `install.json` (install-layout). Each case runs **positive control → injection → fault-specific assertion** in one job (ADR-011). |
| **Positive control** | The unmodified gate, run in the negative-proof job just before an injection. It must PASS; if it does not, the proof is ERROR. The control also catches an under-provisioned proof job and a broken shim. |
| **Fault-specific signal** | Evidence that the injected fault caused the red:<br>- (a): ≥ 1 shim-log entry and `failed + error ≥ 1`.<br>- (b1): exactly 2 `remote.json` files and `ambiguous` in the message.<br>- (b2): `install.json` absent. |
| **MCP corrupt shim** | `scripts/ci/negative-proof/mcp-corrupt-shim.py`, staged as `<tmp>/np-bin/unimatrix` beside a copied real `build-info.json`. It uses `NEGATIVE_PROOF_REAL_BINARY` and `NEGATIVE_PROOF_SHIM_LOG`. It is harness-side only, and its contract is FR-50. |
| **projectHash read-back** | `read_back_project_hash` from `product/test/infra-001/scripts/cloud-cycle-lib.sh`, sourced unmodified (ADR-009). |
| **`t1-verdict` / `t1-gates.json`** | The aggregator job and its manifest `{version, sha, run_id, event, gates[{name, result, mode}]}`. This is the P4 seed (ADR-010). |
| **`t1-evidence`** | A local recipe (`scripts/ci/t1-evidence.js`). It selects the T1 run on HEAD and classifies every job and cell through the registry (ADR-014; FR-58). |
| **`one-method-guard`** | `scripts/ci/one-method-guard.js`. It is strict: there are no allow markers. It scans the retirement scope for retired command forms on normalized lines (ADR-014; FR-62). |
| **Retirement scope** | The `uni` workflow plus `CLAUDE.md` (D-022). The `ndp` family and the legacy implementation and swarm protocols are excluded. |
| **Canary** | A short-lived same-repo branch, pushed from feature HEAD with one deliberate change. There are up to 16 canaries, one per scenario. Its run ID is captured, then the branch is deleted (D-027, D-034). |
| **Release-shared file** | One of:<br>- `install-ort-linux.sh`, `ort-requirements.txt`;<br>- infra-001 `harness/**`, `suites/**`, `pytest.ini`, `scripts/*.sh`;<br>- `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`;<br>- the root `Dockerfile`, `.dockerignore` (ARCH §5).<br>The infra-001 Dockerfile is not release-shared. |

## 3. Functional Requirements

### FR-A Entry points (Goal 2; D-003; ADR-001)

- **FR-01** A repo-root `justfile` defines every gate and support recipe in ARCH §6, including `size-ratchet-gate`. Every check in §6 maps to at least one recipe. Recipes are one-line calls into `scripts/ci/*` or npm/node commands.
- **FR-02** Each workflow step is `actions/checkout` (always step 1), `t1-provision`, an artifact upload, or `run: just <recipe>`. Jobs provision only through `t1-provision`. Its steps run in order:
  1. Install `just` and the pinned tools, then run `just tools-check`. It prints versions and the effective `RUSTUP_TOOLCHAIN` / `UNIMATRIX_MODEL_CACHE`.
  2. `just ci-env`, only when `rust` or `model` is `'true'`.
  3. `just toolchain`, then rust-cache.
  4. `ort-install`; setup-python 3.11 plus `py-deps`; the model cache plus `model-ensure`; setup-node; artifact download plus `UNIMATRIX_BINARY`.

  Composite conditionals compare strings explicitly (`if: inputs.x == 'true'`). Every composite `run:` declares `shell: bash`. A recipe whose prerequisite is missing exits 2, so an under-provisioned job is red, never vacuously green.
- **FR-03** Tool versions `just_version`, `nextest_version` and `deny_version` are pinned in the justfile.
  - CI installs them via a SHA-pinned `taiki-e/install-action`.
  - `just tools-check` exits 2 on a mismatch.
  - `just tools` installs the pins locally.
- **FR-04** Binary-consumer recipes depend on `binary-verify`. They never fall back to `target/release` or `target/debug` (SR-13).
  - Local `ci-pr` sets `UNIMATRIX_BINARY` after `build-release`.
  - `real-server.js` resolves `UNIMATRIX_BINARY` first and hard-fails if it is set and missing. When it is unset, the existing fallbacks are unchanged.
- **FR-05** `just ci-pr` runs the Linux subset in the ARCH §3.1 order and continues past failures.
  - It prints the `T1-GATE` table and flags DIRTY on a dirty tree.
  - It exits per the contract, with ERROR taking precedence over FAIL.
  - It ends with the NOT RUN LOCALLY list: macOS and Windows cells, other Node versions, and latency.
- **FR-06** The justfile exports `RUSTUP_TOOLCHAIN=1.89.0`, `CARGO_TERM_COLOR=always` and `UNIMATRIX_MODEL_CACHE` to every recipe process (SR-16).
- **FR-07** Shells are `bash -euo pipefail` and, on Windows, `pwsh -NoLogo -NoProfile`. Recipes for Windows and macOS cells are single `npm` or `node` commands. Linux-only recipes carry `[linux]`. Cross-OS failure propagation is proven by a real canary on the macOS and Windows cells (AC-03), not by a probe recipe (D-024).
- **FR-07a** — **withdrawn** (D-024: no `exit-probe-check`).

### FR-B Workflows and triggers (Goals 1, 10; D-005, D-006, D-017, D-025, D-031; ADR-003, ADR-004)

- **FR-08** `ci.yml` and `nan-024-e2e.yml` (including `push: feature/nan-024`) are deleted. They are replaced by `t1.yml`, `t1-pr.yml` and `t1-jobs.yml`. No check exists in two workflows. The test-count guard runs once, as a `node-audit` step.
- **FR-09** `t1.yml` runs on push with `branches: ['**']`, so tags never trigger it, and on `workflow_dispatch`. Concurrency is `t1-${{ github.ref }}`, with cancel-in-progress except on `main`.
- **FR-10** `t1-pr.yml` runs on `pull_request` to `main`. Its single `t1` job has `if: head.repo.full_name != github.repository` and passes no secrets.
- **FR-11** Exactly one gate-bearing T1 run exists per SHA in each case:
  - a same-repo branch with no PR (push);
  - a same-repo branch with a PR (push, plus one skipped `t1` check);
  - a fork PR (`pull_request`).

  Bootstrap comes from a push of the branch's own `t1.yml`. Dispatch is available only after `t1.yml` is on `main` (SR-15, SR-18).
- **FR-12** Trigger security posture (D-031, which supersedes the D-020 wording): no `pull_request_target`, no repo secrets, and a read-only token on every T1 trigger (push for same-repo branches, `pull_request` for forks, per ADR-003). Security rules for all three workflows and `t1-provision`:
  - `permissions: contents: read`.
  - No `pull_request_target`, no `secrets.*` and no self-hosted label.
  - Third-party actions are pinned by commit SHA.
  - No `${{` appears inside any `run:` body. Event- and job-derived data, including `T1_NEEDS`, reaches steps only through `env:` (R-24).

  These are verified by grep at Gate 3c (FR-64), not by a selftest (D-024).
- **FR-13** Every gate job is named per ARCH §3.3 and reports as `t1 / <job id>`. Matrix jobs set `name: <id> (os=${{ matrix.os }}, node=${{ matrix.node }})`. Each gate job has exactly one registry entry `{id, mode, cells}`. Drift between the registry and the workflow is caught at runtime by `t1-verdict` (FR-55) and by `t1-evidence` (FR-58).
- **FR-13a** — **withdrawn** (D-024: no inventory floor and no `D-NNN` commit rule. Replaced by the one-time Gate 3c comparison, FR-64).

### FR-C Build once (Goal 3; D-007, D-012; ADR-005, ADR-006)

- **FR-14** Exactly one job, `build` (ubuntu-22.04), runs `just build-release`. That is `cargo build --release --locked` with the `release.yml` ORT and rpath flags. It writes `build-info.json` and uploads `t1-server-linux-x64` with 3-day retention.
- **FR-15** Every binary consumer:
  - has `needs: build`;
  - runs on ubuntu-22.04;
  - receives the artifact through `t1-provision` (`binary: 'true'`) at `$GITHUB_WORKSPACE/target/t1-server/`, with `UNIMATRIX_BINARY` set;
  - passes `binary-verify`.
- **FR-16** No job other than `build` compiles the release server binary. `Swatinem/rust-cache` is SHA-pinned and uses:
  - `shared-key` per class: `t1-release`, `t1-dev`, `t1-clippy`;
  - `key: ${{ env.RUSTUP_TOOLCHAIN }}`, from `just ci-env`, with the pin installed before the cache step (R-10).

  Caches are saved on all refs, and `main` pushes seed them.

### FR-D Rust hygiene and unit tests (Goals 4, 5; #1044, #979; ADR-002, ADR-007)

- **FR-17** The pin is 1.89.0, which is both the MSRV and the release compiler. No tracked `rust-toolchain` or `rust-toolchain.toml` file exists.
- **FR-18** `just toolchain-guard` is gating. It exits non-zero in either case:
  - a tracked rustup override file exists;
  - the pin's major.minor differs from any of: `Cargo.toml rust-version`, `release.yml` `dtolnay/rust-toolchain@X`, the root `Dockerfile` `RUST_VERSION`, or the infra-001 `rust:X` image (SR-01).
- **FR-19** `just rust-fmt` (`cargo fmt --all --check`) is gating.
- **FR-20** `just rust-clippy` (`cargo clippy --workspace --all-targets --all-features -- -D warnings`) is gating. The 4 clippy findings at 1.89.0 and the 3 fmt hunks are fixed in source. The only production change is attribute-only, in `mcp/cap_ceiling.rs`. `-D warnings` is never loosened.
- **FR-21** `just rust-test` is gating. It runs, in order:
  1. Quarantine validation.
  2. `cargo nextest run --workspace --profile ci --config-file scripts/ci/nextest.toml --no-fail-fast -E '<generated filterset>'`, under `setsid -w timeout ${CARGO_TEST_TIMEOUT_SECS:-1200}`, logging to a file.
  3. `cargo test --workspace --doc`.

  JUnit XML goes to `target/nextest/ci/junit.xml`. The filterset is valid when the list is empty.
- **FR-22** Quarantine validation exits 2 before any test runs if any entry:
  - lacks an integer `issue > 0`;
  - lacks a non-empty `reason`;
  - has a `(binary_id, test)` that matches zero tests, or more than one, in `cargo nextest list --message-format json`.

  Validation is identical locally and in CI, with no network access (SR-12, SR-22).
- **FR-23** The `quarantine.json` schema doc is the nan-029 contract, together with the JUnit XML. It states that doctests cannot be quarantined and that a renamed test needs its entry updated.
- **FR-24** `rust-test` and `infra-smoke` have no `needs:` relation (#979).
- **FR-25** A failing or slow-timeout-terminated test is FAIL (exit 1). Only the whole-run `timeout` (124) or a nextest infrastructure exit is ERROR (exit 2).
- **FR-26** Wave 1 nextest triage (R-02):
  - Run `just rust-test` 3× on HEAD with a cold and a warm model cache.
  - Compare the failing set with `cargo test --workspace`.
  - Resolve each delta by one of: a `serial` override with a `# shared:` comment; a model-cache fix; a quarantine entry whose issue says "nextest-only" or "pre-existing flake".
  - Never resolve slow-timeout kills by silently raising the timeout. `model-ensure` runs before tests.
  - Record the results in the testing report.

  If warm `rust-test` still exceeds the budget, escalate to the SM with the figures.
- **FR-26a** Override validation (D-032, which restores it after D-024). In the same pass as quarantine validation, before any test runs, `rust-test.sh` evaluates each `[[profile.ci.overrides]]` filter that assigns the `serial` test-group with `cargo nextest list --profile ci -E '<filter>' --message-format json`. A filter that matches 0 tests exits 2. This behaves identically locally and in CI. The `# shared:` comment remains a Gate 3b review convention.

### FR-E infra-001 native smoke (Goal 6; D-009; ADR-008)

- **FR-27** `just infra-smoke` is gating. It runs `binary-verify`, then `pytest -m "$INFRA_SMOKE_MARK"` (default `smoke`) with `--timeout=60` and a JSON report.
  - Runtime: Python 3.11 with `requirements-infra.txt` pins.
  - No docker.
  - infra-001 `harness/`, `suites/` and `pytest.ini` stay unmodified.
- **FR-28** Exit classification (R-31):

  | Pytest outcome | Result |
  |---|---|
  | Exit 0 with `collected > 0` | PASS |
  | Exit 1 with `collected > 0` and `failed + error ≥ 1` (per-test setup or fixture errors count) | FAIL (exit 1) |
  | Exit 1 with no failed or errored test (session abort, e.g. the GH#685 preflight); `collected == 0`; or pytest exit 2/3/4/5 | ERROR (exit 2) |
- **FR-29** The model cache key is `t1-model-v1-${{ hashFiles('scripts/ci/model.lock') }}`. Its path is `${{ env.UNIMATRIX_MODEL_CACHE }}`, from `just ci-env`. After restore, `just model-ensure` verifies sha256. A verified hit makes no network fetch.
- **FR-30** On a miss or mismatch, `model-ensure` runs `unimatrix model-download` (3 attempts × 120 s), emits `::warning::model cache miss`, then verifies again. Either of the following exits 2:
  - a verify failure after download;
  - a tampered lock.
- **FR-31** `infra-smoke` writes `smoke-timing.json` and a step-summary table. Wave 1 reports cold and warm times for `build`, `rust-test` and `rust-clippy`, the first smoke timing, the negative-proof wall time and the total T1 wall time, each with run IDs (SR-03).
- **FR-32** T1/T2 split rule: if warm smoke takes more than ~10 min, a subset stays in T1. The split is made only through `INFRA_SMOKE_MARK` and a committed `scripts/ci/infra-smoke-deselect.txt`. No suite is edited.
- **FR-33** `just infra-suite "<suites>"` runs named suites natively, the same way. It is local only and serves the Stage 3c feature suites.

### FR-F Real init (Goal 7; #1063; ADR-009)

- **FR-34** `just init-temp-home` is gating. It runs setup and then verify in a temp dir under `${RUNNER_TEMP:-$TMPDIR}`. HOME and USERPROFILE are set to `<tmp>/home`. The temp dir is removed on exit.
- **FR-35** Setup runs two legs into the same HOME:
  - leg L: real `init` with the built binary staged as the platform package;
  - leg C: real `init --bundle` against the e2e HTTPS stub.

  It writes `expect.json`. The hash comparison holds under a symlinked `TMPDIR`.
- **FR-36** Verify defines `log()` and `fail()`, then sources `cloud-cycle-lib.sh` unmodified. It asserts four named checks:
  - `read-back`;
  - `install-layout`;
  - `cred-mode` (0600);
  - `installed-version`.
- **FR-37** The real `~/.unimatrix` is never read or written, and the isolation check is never skipped:
  - present: its listing and mtime are unchanged;
  - absent: it is still "absent before, absent after" (#1054, R-14).

### FR-G W0 size ratchet (Goal 8; D-018, D-023; ADR-012)

- **FR-38** `just size-ratchet` runs a zero-dependency Node script over `git ls-files 'crates/**/*.rs'`, using the §2 classification.
  - Limits: production 500 raw lines, test 1,000.
  - The baseline is the only exemption.
  - The job checks out with `fetch-depth: 0`.
- **FR-39** Findings name the file, kind, count and limit or baseline. A finding is any of:
  - an unlisted file over its limit;
  - a listed file that grew;
  - a stale entry (now within limit, or deleted), reported as WARN;
  - a file that shrank but was not tightened;
  - a kind change;
  - an entry added or raised against the merge-base without an `approved_raises` item naming an issue;
  - an R1 inline-test count that grew;
  - an out-of-line test module that is not test-named.
- **FR-40** `size_ratchet_mode := "warn"`:
  - warn mode: findings are reported as `::warning file=…::` plus a summary, with exit 0;
  - enforce mode: findings exit 1;
  - errors exit 2 in both modes: bad baseline JSON, an unresolvable merge-base (including a shallow clone), or an unreadable file.

  Enforcing is a one-variable change. The T1 `size-ratchet` job stays warn-only (D-023).
- **FR-41** The classifier handles:
  - `cfg(all(test, …))`;
  - attributes interleaved between `cfg` and `mod`;
  - `#[path]` from both `foo.rs` and `foo/mod.rs` parents;
  - `tests_*` out-of-line modules.

  A `mod` inside `macro_rules!` is classified prod, and this is documented (R-15).
- **FR-42** R4 is excluded. R1 is only the warn-only inline-count no-grow check. The baseline is generated after lint remediation with a deterministic `--write-baseline`. No source file is refactored or split for size.
- **FR-43** #970 is narrowed to Gate 3b auto-filing. For this ratchet, #693's `.rs` cap is superseded, and #693 stays open as the PL-10 standard. The synthesizer updates both issues.

### FR-H cargo-deny (Goal 9; ADR-013)

- **FR-44** `just deny` runs `cargo deny --format json check --config scripts/ci/deny.toml <check>` once for each of `advisories`, `bans` and `licenses`. It emits three `T1-GATE deny-<check>` markers.
- **FR-45** `deny_advisories_mode`, `deny_bans_mode` and `deny_licenses_mode` are all `"warn"`. Promoting one check is a one-line change.
- **FR-46** Classification:
  - check diagnostics are findings (warn → exit 0, deny → exit 1);
  - a non-zero exit with no diagnostics, a config or parse error, or an advisory-DB fetch failure → exit 2.

### FR-I Negative proof (Goal 11; D-004, D-008, D-015, D-024; ADR-011)

- **FR-47** `just negative-proof-scope` decides whether the proof runs.
  - Base: `git merge-base origin/main HEAD`; on `main` pushes, `github.event.before`. The job checks out with `fetch-depth: 0`.
  - Diff: `git diff --name-only --no-renames <base> HEAD -- <:(glob) pathspecs>`, giving `run=true|false`.
  - Logging: the base, the changed paths (prefixed, with `::` neutralized) and the matched patterns.
  - Any error means `run=true`: no base, a zero SHA, a git failure, or an unreadable path file.
  - An empty match means `run=false`. The job then prints `T1-GATE negative-proof PASS no-op (base=<sha>, 0 machinery paths)` and succeeds. It never sits pending, and no workflow-level `paths:` filter is used.
- **FR-48** Path set (broad globs, D-024). `negative-proof-paths.txt` contains:
  - `.github/**`
  - `justfile`
  - `scripts/ci/**`
  - `product/test/infra-001/**`
  - `packages/unimatrix/lib/**`
  - `packages/unimatrix/bin/**`
  - `packages/unimatrix/test/helpers/**`
  - `packages/unimatrix/package.json`

  There is no automated path-set self-audit.
- **FR-49** When `run=true`, the job uses `t1-provision` with every input on. Each case runs control → injection → fault-specific assertion:

  | Case | Positive control (must PASS) | Injection | Required assertions |
  |---|---|---|---|
  | (a) MCP | `just infra-smoke` on the real binary | Stage the shim as `<tmp>/np-bin/unimatrix` (0755), beside a copied real `build-info.json`. Then run `UNIMATRIX_BINARY=<tmp>/np-bin/unimatrix NEGATIVE_PROOF_REAL_BINARY=<real> NEGATIVE_PROOF_SHIM_LOG=<tmp>/shim.log just infra-smoke` | exit 1; `T1-GATE infra-smoke FAIL`; `failed + error ≥ 1` in `smoke-report.json` (a session abort never counts); `shim.log` has ≥ 1 entry |
  | (b1) read-back | `init-temp-home-setup` + `init-temp-home-verify` | Fresh setup, then add `<16-hex>/remote.json` | exactly 2 `remote.json` before verify; exit 1; `FAIL read-back`; message contains `ambiguous` |
  | (b2) install-layout | shared with b1 | Fresh setup, then delete `install.json` | `install.json` absent; exit 1; `FAIL install-layout` |

  Outcomes:
  - An injected run exiting 0 → proof FAIL (exit 1).
  - Proof ERROR (exit 2) if any of: a failed control, an injected exit 2, a missing marker, or a missing fault signal (SR-20, R-01).

  Wall time is recorded. On a warm machinery-PR overrun, the response is the smoke split rule.
- **FR-50** Shim contract (R-03).
  - **Argv.** Let `args = argv[1:]`. Skip leading `--project-dir <v>` and `--<name>=<v>`. Intercept only if the first remaining token is `serve` and `--stdio` appears after it. Otherwise call `os.execv(real, [real] + args)`. This passes `version`, `serve --foreground` and `model-download` through unchanged.
  - **Proxy input and errors.** stderr is inherited. stdin is forwarded line by line, and `tools/call` request ids are recorded. Stdin EOF closes the child's stdin. Non-JSON stdout lines pass through.
  - **Proxy output.** JSON-RPC stdout passes byte-identically, except that a response to a recorded `tools/call` id gets `result: "NEGATIVE_PROOF_CORRUPTED"` and one log line.
  - **Signals and exit.** SIGTERM and SIGINT are forwarded. The shim exits with the child's code. A missing or non-executable real binary → exit 2.
  - **Validation.** The shim has no standalone selftest (D-024). Every proof run validates it: `binary-verify`, the positive control, and the case (a) signal. A broken shim yields proof ERROR, never PASS.
- **FR-51** The production binary has no fault hook, flag, env var or feature gate (D-015). A grep of `crates/` for `NEGATIVE_PROOF` or shim identifiers returns 0 hits.

### FR-J Release isolation (D-010, D-014)

- **FR-52** `release.yml` and every release-shared file are byte-identical to `main` (`git diff --exit-code origin/main -- <files>`). The only planned Rust edits are the FR-20 remediation.
- **FR-53** If delivery deviates by editing a release-shared file, it must do all of the following. Without that evidence the deviation is a Gate 3c FAIL (SR-11, SR-21).
  - Confirm the file is covered by the FR-48 globs.
  - Run the matching `release-gate-*-logic-test.sh`.
  - Record the output in the testing report.

### FR-K Result contract, verdict and slots (Goal 12; AC-17; ADR-010)

- **FR-54** Every gate script follows the gate result contract. Gate jobs declare `outputs: gate` and `mode`.
- **FR-55** `t1-verdict` runs with `if: always()`. Its step has `env: T1_NEEDS: ${{ toJSON(needs) }}` and `run: just t1-verdict`. It:
  - exits 2 if the `needs` keys differ from the registry's gating and warn jobs;
  - exits 1 if any of those results is not `success` (`failure`, `cancelled` and `skipped` all fail, as does a matrix with one failed cell);
  - excludes report-only jobs from `needs`;
  - writes and uploads `t1-gates.json`.

  A failed `build` surfaces as a red verdict that names `build` and its skipped consumers.
- **FR-56** `just contract` runs `binary-verify`, prints `T1-GATE contract PASS 0 contract checks registered` and exits 0. Its job already consumes the build-once binary. It has no TODO.
- **FR-57** `just ci-selftest` (`node --test scripts/ci/test/*.test.js`) is gating. It covers only logic that could fail open:
  - quarantine validation and override validation (FR-26a);
  - the ratchet classifier, including the FR-41 edges and `--feature-gate`;
  - the scope evaluator, on a fixture git repo: unrelated → no-op; machinery → run; rename → run; no base or zero SHA → run; plus inert `::` logging;
  - the deny classifier;
  - the infra-smoke JSON classifier (FR-28 table);
  - the rust-test exit classification (stub 100/101 → FAIL, 124 → ERROR);
  - the verdict truth table;
  - `t1-evidence` selection;
  - the `one-method-guard` mutation table.

  It has no tests of workflow YAML, the shim or `just` itself (D-024).

### FR-L Gate 3b, Gate 3c and the single CI method (Goals 13–15; D-003, D-016, D-019, D-022, D-023, D-025; ADR-014)

- **FR-58** The Stage 3c tester and the Gate 3c validator run `just ci-pr`, then `just t1-evidence`. This applies to both the delivery and bugfix check sets. `t1-evidence`:
  1. Lists runs with `gh run list --workflow t1.yml --commit $(git rev-parse HEAD)` (`t1-pr.yml` for a fork PR).
  2. Treats a run on HEAD that is `in_progress` or `queued` as a blocker.
  3. Selects the newest completed run by `createdAt`, at its latest attempt. Older runs on the same SHA are listed but never selected.
  4. Maps jobs by regex over the fixed name convention `t1 / <id> (os=<os>, node=<node>)`. Every registry cell must map to exactly one job. An unmapped `t1 / ` job is a blocker.
  5. Requires:
     - gating and warn jobs `success`;
     - every expected cell present;
     - `t1 / t1-verdict` `success`.

     Report-only latency failures are shown but do not block.
  6. Prints the run ID, attempt and every job and cell conclusion.

  Blockers, each with a named reason: no run, a SHA mismatch, a missing cell, a non-success gating cell, or `gh` unavailable or unauthenticated. "Will run on PR" is never PASS (#5915, SR-17).

  The selection fixture `gh-run-view-jobs.json` is captured from a real feature-branch run, not hand-written.
- **FR-59** The bugfix protocol requires the branch to be pushed and T1 to complete before Gate 3c. The validator states that `gh` auth is a precondition. These protocol and validator edits are delivered on the feature branch (D-003).
- **FR-60** `product/test/infra-001/Dockerfile` drops `RUN cargo test --lib --workspace`. The feature PR closes #979 (D-016).
- **FR-61** The 17 superseded paths in ARCH §8 are each removed or replaced by the listed recipe. Row 17 is the `CLAUDE.md` single-method line. Docker compose remains only as a labelled non-gate portability check.
- **FR-62** `one-method-guard` is gating and runs in the `ci-selftest` job. It is strict.
  - **Scope (D-022):** `CLAUDE.md`, `.github/workflows/`, `.claude/agents/uni/`, `.claude/protocols/uni/`, `.claude/rules/`, `.claude/skills/uni-*/`, `product/test/infra-001/USAGE-PROTOCOL.md` and `README.md`.
  - **Exempt:** `justfile` and `scripts/ci/`.
  - **Matching:** each line is normalized (whitespace collapsed, quotes removed), then matched against:
    - `cargo test (--workspace|--lib)\b`
    - `cargo clippy --workspace\b`
    - `\bpytest\b.*\s-m\s*smoke\b`
    - `PYTEST_ARGS=-m smoke`
    - `cargo audit\b`
  - **Allowed:** only `cargo test -p …` and `just …`. There is no allow marker. Explanatory or historical prose that matches is reworded in the same change.
  - **Out of scope:** `.claude/agents/ndp/*`, `implementation-protocol.md` and `swarm-protocol.md`. Their keep-or-archive decision is tracked in GH #1070 (D-022, D-033).
- **FR-63** Gate 3b size rule (D-023). The Gate 3b validator runs `just size-ratchet-gate`, which is `check-rust-file-size.js --feature-gate <merge-base>`. It reports ratchet findings only for `.rs` files the feature created (`--diff-filter=A`) or grew (raw lines above the merge-base count). It exits:
  - 1 if any such finding lacks an `approved_raises` entry with a GH issue;
  - 0 otherwise;
  - 2 on error.

  Only Gate 3b runs it. T1 stays warn-only. The `uni-validator.md` 500-line rule is replaced by this recipe.

  Renames and splits (R-32, D-028):
  1. **Rename-aware diff.** The diff is `git diff --name-status -M <base> HEAD -- 'crates/**/*.rs'`. A rename (`R*`) is the same file: its current lines are compared with the old path's merge-base lines. Moving its baseline entry to the new path is not a raise.
  2. **Everything else counts.** Any other created or grown file still over its limit FAILs unless `approved_raises` links an issue. This includes files created by a split; there is no line-conservation exemption.
  3. **T1 uses the same rules.** The T1 ratchet's "entry raised/added vs merge-base" finding uses the same rename rule, in warn mode.

  **Merge-base freshness (R-32).** The recipe first runs `git fetch origin main`, then `git merge-base origin/main HEAD`, and prints the base SHA and its commit date. A fetch failure or a missing merge-base exits 2, which blocks Gate 3b. It never passes against a stale base. In CI, `fetch-depth: 0` provides the same fresh base.

  **Preconditions (WARN-6).** Network access and git auth to `origin` must be available at Gate 3b, as `gh` auth is at Gate 3c. If they are missing, the gate is blocked, not skipped. `uni-validator.md` states this.
- **FR-64** Gate 3c one-time checks. The validator performs these in addition to FR-58.
  - **Inventory comparison (D-024):** compare the `t1-evidence` cell listing for HEAD with SCOPE inventory rows 1–10 (OS labels, Node versions, gating status, test-count once). Record the comparison table in the Gate 3c report. Any lost or added cell, or any changed gating status, is a FAIL.
  - **`${{` grep:** grep `t1*.yml` and `.github/actions/t1-provision/action.yml` for `${{` inside any `run:` body. Any hit is a FAIL (R-24).
- **FR-65** `CLAUDE.md` gains one line stating the single CI method: CI runs only through `just` (`just ci-pr` locally, and T1 runs the same recipes) (D-022).
- **FR-66** Required-check handoff (D-025). The feature's handoff to the baseline-sweep and branch-protection change states three things:
  - make only `t1 / t1-verdict` required;
  - enable "require branches to be up to date before merging", which restores merge-result coverage for push-tested branch heads;
  - never require the skipped same-repo `t1` check, because GitHub treats skipped checks as passing.

  The text goes into the synthesizer's brief and the GH issue. This feature changes no branch protection.

## 4. Non-Functional Requirements

- **NFR-01 Budget (D-026).** A warm-cache T1 run takes ≤ 15 min of wall-clock time. Cold times are measured in Wave 1 and reported, not budgeted. On a warm overrun:
  - smoke over budget → the smoke split rule (FR-32);
  - `rust-test` over budget → escalate to the SM (FR-26).
- **NFR-02 Smoke split threshold.** About 10 min of warm smoke.
- **NFR-03 Local/CI parity.** On the same clean SHA, `just ci-pr` gives the same result for every Linux gate as that run's `t1-gates.json`.
- **NFR-04 Fail closed.** Every warn-only, skip or no-op path exits 2 (red) on a tool, config, evaluation or missing-prerequisite error. Exit 2 is never folded into WARN.
- **NFR-05 Security.** No secrets, live-store data or real-home reads appear in logs or artifacts. The token is read-only. Third-party actions are SHA-pinned, Python deps are exact-pinned, and the model is sha256-locked. Event data reaches steps only via `env:`.
- **NFR-06 Platform.** Rust components are Linux-only. Node-grid OS labels are kept verbatim. Binary consumers run on ubuntu-22.04 (D-011).
- **NFR-07 Compatibility.** Layer 1 goldens are replayed, never regenerated. Parity drift stays local (`just parity-drift`). Package suites keep serial execution, file-list registration and home isolation.
- **NFR-08 Modularity.** No new file approaches 1,000 lines (ARCH §7).
- **NFR-09 Anti-stub.** No TODO, `todo!()`, `unimplemented!()` or placeholder.

## 5. Acceptance Criteria

**Evidence classes** (RISK-TEST-STRATEGY; lesson #5915):

| Class | What counts as evidence |
|---|---|
| **[GH-RUN]** | A real T1 run on the feature HEAD SHA, cited via `just t1-evidence` (run ID and SHA). Evidence comes from its job logs, `T1-GATE` markers, summaries and `t1-gates.json`. Reading workflow YAML never discharges a GH-RUN criterion. |
| **[CANARY]** | A real run on a short-lived same-repo branch pushed from feature HEAD with one deliberate change (D-027; up to 16 per D-034). It is cited by run ID in the testing report, and the branch is deleted after capture. |
| **[SELFTEST]** | A case executing inside `t1 / ci-selftest` on HEAD. |
| **[GATE3C]** | A one-time validator check recorded in the Gate 3c report. |
| **[LOCAL]** | A recipe run on HEAD. |
| **[REPO]** | File or diff inspection. |

| AC | Criterion (from SCOPE) | FRs | Verification |
|----|------------------------|-----|--------------|
| AC-01 | A single T1 workflow runs on every `pull_request` to `main` and can run on HEAD before Gate 3c without a PR. One SHA does not produce duplicate runs. Every job step invokes a `just` recipe, with no inline logic beyond provisioning. | FR-02, FR-08..FR-11 | [GH-RUN] Before the PR, a `t1.yml` run on HEAD includes every macOS and Windows cell. After the PR, `gh run list --commit HEAD` shows one gate-bearing run plus one skipped `t1-pr.yml` `t1` job. Two quick pushes: the first is cancelled and `t1-evidence` cites the second. [CANARY] A non-`v*` tag push creates no T1 run; the tag is then deleted. [REPO] Every step is checkout, `t1-provision`, upload or `just <recipe>`. The fork single-run is shown post-merge (C-3). |
| AC-02 | Every inventory check (rows 1–10) is present with an identical cell set and gating status. parity-layer2 is gating. Latency is report-only on 3 OSes. package-suite has no Windows cell. test-count runs once. | FR-08, FR-13, FR-58, FR-64 | [GATE3C] The validator compares the `t1-evidence` cell listing for HEAD with SCOPE rows 1–10: OS label, Node version, gating or report-only status, latency `continue-on-error`, no Windows package-suite cell, `node-test-count` once. The comparison table goes in the report, and any difference is a FAIL. [GH-RUN] `t1-gates.json` modes match the registry. |
| AC-03 | Rust jobs are Linux-only. The Node matrices are unchanged. No cell is added or removed. | FR-07, FR-13, FR-15, FR-64, NFR-06 | [GATE3C] Same comparison: hook-client 12, package 8, wiring-e2e 6, latency 3, single-cell labels verbatim, and every Rust job on a Linux label. [CANARY] A failing hook-client assert turns all 12 `node-hook-client (os=…, node=…)` cells red, including macOS and Windows, with no sibling cancelled. This proves cross-OS failure propagation (UO-01 iii; R-06). |
| AC-04 | `nan-024-e2e.yml` is deleted (and `ci.yml`, ADR-004). No check exists in two workflows. | FR-08 | [REPO] Both files are absent. No other workflow invokes a T1 recipe. |
| AC-05 | Exactly one job executes `cargo build --release`. All binary consumers use its artifact. | FR-14..FR-16 | [GH-RUN] One job log contains the release build. Each consumer shows the artifact via `t1-provision` and a `binary-verify` PASS with `sha` = HEAD. [CANARY] Break `build`: consumers are skipped and `t1-verdict` is red, naming `build` (R-04). |
| AC-06 | A committed toolchain pin is used locally and in T1. fmt and clippy pass and are gating. `release.yml`'s effective toolchain is unchanged. | FR-06, FR-16..FR-20 | [LOCAL] With a 1.97.1 default, `just rust-fmt` and `just rust-clippy` PASS and report `rustc 1.89.0`. A temporary `rust-toolchain.toml` or a mutated pin makes `toolchain-guard` exit non-zero. [GH-RUN] Logs show 1.89.0. `toolchain-guard` is green. A rerun on an unchanged tree hits all three cache classes. [CANARY] An fmt violation and a clippy violation each turn their gate and `t1-verdict` red. [REPO] No toolchain file. The `release.yml` diff is empty. |
| AC-07 | `just rust-test` runs the workspace unit tests minus a committed quarantine list. Every entry carries a GH issue, and an unlinked entry fails the target. The format is documented for nan-029. The unit job is independent of infra-001. | FR-21..FR-26a | [SELFTEST] Each of these exits 2 before tests run: no issue, `issue: 0`, an empty reason, zero matches, multiple matches. [LOCAL] One lib-test entry and one integration-test entry validate and are absent from the JUnit output. [CANARY] An entry without an issue turns `t1 / rust-test` red with exit 2 (UO-08). A failing non-quarantined test turns it red (UO-01 ii). [LOCAL] The Wave 1 3× triage is recorded. Every added quarantine entry cites "nextest-only" or "pre-existing flake". Every `serial` override carries `# shared:`, reviewed at Gate 3b. [SELFTEST] Override validation: a `serial` filter that matches 0 tests exits 2 before tests run (D-032). [LOCAL] Every committed `serial` filter matches ≥ 1 test via `cargo nextest list --profile ci -E '<filter>'`. [REPO] The schema doc includes the doctest and rename notes. There is no `needs:` between `rust-test` and `infra-smoke`. [GH-RUN] `rust-test` is green with JUnit output and wall time. |
| AC-08 | `just infra-smoke` runs `-m smoke` natively against the build-once binary via `UNIMATRIX_BINARY`, with no docker compose. The GH#685 version preflight passes. | FR-27, FR-28 | [GH-RUN] Logs show a `binary-verify` PASS, the preflight passing, `T1-GATE infra-smoke PASS`, `smoke-timing.json`, and no docker. [SELFTEST] The FR-28 table: `failed + error ≥ 1` with `collected > 0` → FAIL; a session abort, `collected == 0` or pytest exit 2–5 → ERROR. [LOCAL] An unset `UNIMATRIX_BINARY` or a stale-SHA binary → exit 2. A forced preflight abort → ERROR. |
| AC-09 | The embedding model is restored from an `actions/cache` entry keyed by a model hash. A warm-cache run makes no model download. | FR-29, FR-30 | [GH-RUN] The first run shows the `model cache miss` warning, a download and a verify PASS. A later run hits `t1-model-v1-<hash>` with no `model-download`. [REPO] The cache path is `${{ env.UNIMATRIX_MODEL_CACHE }}` from `ci-env`. [LOCAL] A corrupted cached file is re-downloaded. A tampered lock → exit 2. |
| AC-10 | `just init-temp-home` runs real Node `init` into a temporary HOME against the built binary and asserts projectHash read-back. It is gating and never touches the real `~/.unimatrix`. | FR-34..FR-37 | [GH-RUN] Legs L and C are logged, and all four check IDs PASS. [LOCAL] Real-home isolation holds in both the present and absent cases, and the hash matches under a symlinked `TMPDIR`. |
| AC-11 | `just size-ratchet` checks production files at 500 and test files at 1,000 raw lines. A committed no-grow baseline is the only exemption. It warns, naming each file, and never fails T1. Enforcing is one config change. No refactors. | FR-38..FR-43 | [SELFTEST] Each of these → WARN, exit 0: an unlisted production file at 501 lines; a baselined file grown by 1; a `cfg(test)` out-of-line module at 1,001 lines (test kind). The FR-41 edge cases pass. A malformed baseline or a shallow clone → exit 2. Enforce mode → exit 1. [REPO] `--write-baseline` run twice is byte-identical to the committed file. The baseline follows remediation. No size-driven split. [CANARY] A baselined file grown by 1 produces an annotation naming the file, kind, count and baseline, and the job stays green (UO-09). |
| AC-11b | Gate 3b size rule (D-023): a ratchet finding on a `.rs` file the feature created or grew (renames excepted; splits count) fails Gate 3b unless `approved_raises` links an issue. The T1 ratchet stays warn-only. | FR-63 | [SELFTEST] `--feature-gate` fixtures: a created file over the limit → exit 1; a grown baselined file → exit 1; the same with an `approved_raises` issue → exit 0; an untouched over-limit file → exit 0; a pure `git mv` of a baselined file → exit 0 (PASS); a split of a baselined file that leaves a created file over its limit → exit 1 (FAIL), and the same split with an `approved_raises` issue → exit 0; bad input → exit 2. [LOCAL] An unreachable `origin` (fetch failure) or no merge-base → exit 2. The printed output shows the base SHA and its date. [REPO] `uni-validator.md` lists network and git auth as Gate 3b preconditions. [LOCAL] The Gate 3b report for this feature includes `just size-ratchet-gate` output. [REPO] `uni-validator.md` Gate 3b instructs `just size-ratchet-gate`, and the subjective 500-line rule is removed. `size_ratchet_mode` is still `"warn"`. |
| AC-12 | `just deny` runs cargo-deny advisories, bans and licenses as three independently reported checks, all warn-only. Promoting one to deny is a single-line change per check. | FR-44..FR-46 | [GH-RUN] Three `T1-GATE deny-<check>` markers, and the job is green. [SELFTEST] Diagnostics → WARN or FAIL by mode. No diagnostics with a non-zero exit, a DB fetch failure or a parse error → ERROR. [CANARY] If there is no live finding, ban a present crate: WARN, job green (UO-10). [REPO] Three mode variables. |
| AC-13 | Negative proof (MCP): a committed job injects a broken MCP response through a harness-side stdio shim and asserts the infra-001 T1 target exits non-zero, naming the failed gate. The production binary contains no fault hook. | FR-47, FR-49..FR-51 | [GH-RUN] Feature run with `run=true`. Case (a) control PASS. The injection exits 1 with `T1-GATE infra-smoke FAIL`, `failed + error ≥ 1` and a shim-log count > 0. The proof is PASS, and its wall time is recorded. [CANARY] Remove the model cache from `negative-proof` only: the proof is ERROR via the control, not PASS (R-01). [CANARY 16, D-030] Break a real MCP tool response in Rust source. `t1 / infra-smoke` is red with `failed + error ≥ 1`, and `t1-verdict` is red. The branch is deleted after evidence is captured (D-027, D-034). [REPO] A grep of `crates/` for `NEGATIVE_PROOF` and the shim identifiers finds 0 hits. |
| AC-14 | Negative proof (install layout): the job breaks the install layout after `init` and asserts the projectHash read-back target exits non-zero. | FR-49 | [GH-RUN] Same job, control PASS. b1: 2 `remote.json` files, exit 1, `FAIL read-back`, `ambiguous`. b2: `install.json` absent, exit 1, `FAIL install-layout`. [CANARY] Leg C produces no `remote.json`: the proof is ERROR via the control. [CANARY 15, D-030] Reintroduce the #1060 install-layout regression in the real install code. `t1 / init-temp-home` is red, naming `install-layout` or `read-back`. `negative-proof` runs and passes. `t1-verdict` is red. The branch is deleted after evidence is captured (D-027, D-034). |
| AC-15 | The negative-proof job triggers on every PR. It runs the injections whenever a committed path set covering T1 machinery is touched, and otherwise passes as an explicit no-op. A PR that touches T1 machinery cannot complete T1 green unless the injections ran and failed as expected. | FR-47..FR-49, FR-57 | [REPO] `negative-proof-paths.txt` equals the FR-48 glob list. [GH-RUN] The feature run logs `run=true`, the base and the matched paths. [SELFTEST] Fixture-repo scope cases. [CANARY] Neuter `scripts/ci/infra-smoke.sh` to always exit 0: `negative-proof` is red (FAIL) and `t1-verdict` is red (R-08). The live no-op is shown post-merge (C-3). |
| AC-16 | Smoke wall-clock time is captured from the first T1 runs. The T1/T2 split decision is recorded with the measured figures in the feature's testing report. | FR-31, FR-32, NFR-01 | [GH-RUN] `smoke-timing.json` and the summary. Cold and warm times for `build`, `rust-test` and `rust-clippy`, plus the negative-proof wall time. Total warm wall time ≤ 15 min, or the split applied. [REPO] The testing report records figures, run IDs and the decision. |
| AC-17 | Each T1 gate job exposes a stable job name and result output. A reserved `just contract` target and T1 slot exist for nan-026 (a real no-op that passes; no TODO stub). | FR-54..FR-57 | [GH-RUN] `t1 / contract` is green with `binary-verify` PASS and the `contract PASS 0 contract checks registered` marker. The `t1-gates` artifact lists every gate's result and mode. [SELFTEST] The verdict truth table, including a needs-vs-registry mismatch → exit 2. [CANARY] A failing `contract` body only: `t1 / contract` and `t1-verdict` are red (UO-12). [REPO] No TODO. |
| AC-18 | `uni-delivery-protocol.md` (Stage 3c, Gate 3c), `uni-bugfix-protocol.md` and `uni-validator.md` (Gate 3c and bugfix) instruct running `just ci-pr` and citing the T1 run ID on HEAD. These edits are delivered on the feature branch. | FR-58, FR-59, FR-63, FR-64 | [REPO] The diffs of those files and `uni-tester.md` show: `just ci-pr` + `just t1-evidence`; the HEAD and all-cells rules; push-then-wait in bugfix; `gh` auth as a precondition; the FR-64 one-time checks; and Gate 3b `just size-ratchet-gate`. [LOCAL] This feature's own Gate 3c follows the edited text verbatim. |
| AC-19 | `release.yml` is byte-identical to `main`. Any change to a file it consumes is justified as release-neutral, and `release.yml` stays green. | FR-52, FR-53, FR-18 | [REPO] `git diff --exit-code origin/main --` over `release.yml` and every release-shared file. Any deviation carries FR-53 evidence. The `cap_ceiling.rs` diff is attribute-only. [GH-RUN] `toolchain-guard` is green. No release tag is pushed for testing. |
| AC-20 | On the feature branch's own PR, T1 runs green on HEAD across all cells. Gate 3c cites that run ID. | All | [GATE3C] The report contains `just ci-pr` output and `just t1-evidence` output: newest completed run, `headSha` = HEAD, `t1-verdict` success, every registry cell mapped and present, every gating cell success (macOS and Windows included). [LOCAL] `t1-evidence` on an unpushed commit exits non-zero. [SELFTEST] Selection on the real-run fixture: newest failed while an older run passed; a re-run attempt; `in_progress`; a missing cell; an unmapped `t1 / ` job → blocker. |
| AC-21 | No T1 workflow uses `pull_request_target`, references a repo secret or targets a self-hosted runner. Permissions are `contents: read`. | FR-12, FR-55, FR-64 | [GATE3C] Checked against the D-031 posture. A grep of `t1*.yml` and `t1-provision/action.yml` finds 0 hits for each of: `pull_request_target`; `secrets.`; `self-hosted`; `${{` inside any `run:` body (`T1_NEEDS` is via `env:`). Permissions are present in all three workflows. Third-party `uses:` are 40-hex SHAs. [GH-RUN] The same-repo PR shows the `t1-pr.yml` `t1` job skipped. The fork run is shown post-merge. |
| AC-22 | `product/test/infra-001/Dockerfile` no longer runs `cargo test --lib --workspace` in its builder stage. #979 is closed by the feature PR. | FR-60 | [REPO] Dockerfile diff. The PR body contains `Closes #979`. |
| AC-23 | Exactly one CI method remains. Every superseded workflow, protocol, validator and doc command path is removed or replaced by a `just` target. A repo search for the retired command forms finds only `just` invocations. | FR-61, FR-62, FR-65 | [GH-RUN] `one-method-guard` PASS inside `t1 / ci-selftest`. [SELFTEST] Mutation table: every R-11 variant hits, and `cargo test -p` / `just …` do not. [LOCAL] Re-inserting a retired form, even in prose, makes the guard exit non-zero. [REPO] The 17 ARCH §8 rows map to diff hunks. `CLAUDE.md` has the single-method line. The follow-up issue for `ndp` and legacy protocols is GH #1070, filed before delivery and linked in the testing report (D-022, D-033). |
| AC-24 | Required-check handoff (D-025). | FR-66 | [REPO] The IMPLEMENTATION-BRIEF and GH #1064 handoff text name `t1 / t1-verdict` as the only future required check, require "branches up to date before merging", and state that the skipped `t1` check must not be required. Branch protection is unchanged by this feature. |

### UO coverage (entry-point scenarios; canaries per D-027, D-034)

| UO | Covered by |
|----|-----------|
| UO-01 Red on breakage, failing gate named | AC-06 canaries (fmt, clippy). AC-07 canary (unit). AC-03 canary (hook-client, all OSes). AC-13 and AC-14 (MCP, layout). Advisory until required (AC-24). PL-SHIP is not marked proven (D-026). |
| UO-02 Behavior-safe change stays green | [CANARY] Module move (`git mv` plus path fix). T1 green, size-ratchet WARN allowed. |
| UO-03 Local `just` parity | [LOCAL] On a clean HEAD with a 1.97.1 default, `ci-pr` per-gate results equal that SHA's `t1-gates.json`. A stale `target/release` with `UNIMATRIX_BINARY` unset → consumers exit 2. A forced `rust-fmt` red still runs later gates. ERROR takes precedence over FAIL. |
| UO-04 Pre-PR run on HEAD | AC-01 (dispatch post-merge only) |
| UO-05 Gate 3c cites run on HEAD | AC-18, AC-20 |
| UO-06 Machinery change runs proof | AC-13..AC-15 |
| UO-07 Unrelated change gives no-op pass | AC-15 (selftest pre-merge; live post-merge, C-3) |
| UO-08 Quarantine needs issue | AC-07 |
| UO-09 W0 warns, T1 green | AC-11 (Gate 3b strictness: AC-11b) |
| UO-10 cargo-deny reported, T1 green | AC-12 |
| UO-11 Release unchanged | AC-19, AC-01 tag canary |
| UO-12 nan-026 slot | AC-17 |
| UO-13 Fork PR safe | AC-21 |
| UO-14 One CI method | AC-23 |

## 6. T1 Check Inventory (target state; ARCH §3.3; committed as `t1-registry.json`)

| Job (`t1 / …`) | Cells | Needs | Mode | Inventory row |
|---|---|---|---|---|
| build | ubuntu-22.04 | — | gating | 5 |
| rust-fmt | ubuntu-22.04 | — | gating | new |
| rust-clippy | ubuntu-22.04 | — | gating | new |
| rust-test | ubuntu-22.04 | — | gating | new |
| infra-smoke | ubuntu-22.04 | build | gating | new |
| init-temp-home | ubuntu-22.04 / Node 20 | build | gating | new |
| node-wiring-local | ubuntu-22.04 / Node 20 | build | gating | 7 |
| parity-layer2 | ubuntu-22.04 / Node 20 | build | gating | 8 |
| contract | ubuntu-22.04 | build | gating (no-op) | slot |
| negative-proof | ubuntu-22.04 / Node 20 | build | gating; no-op pass when out of scope | new |
| inference-sites | ubuntu-latest | — | gating | 1 |
| toolchain-guard | ubuntu-latest | — | gating | new |
| size-ratchet | ubuntu-latest / Node 20 | — | warn (errors red) | new |
| deny | ubuntu-22.04 | — | warn per check (errors red) | new |
| ci-selftest (+ one-method-guard) | ubuntu-latest / Node 20 | — | gating | new |
| node-hook-client | {ubuntu,macos,windows}-latest × Node 18/20/22/24 (12) | — | gating | 2 |
| node-package | {ubuntu,macos}-latest × Node 18/20/22/24 (8) | — | gating | 3 |
| node-audit (zero-deps, size, audit-suites, test-count) | ubuntu-latest / Node 20 | — | gating | 4a–4d, 10 |
| node-wiring-e2e | {ubuntu,macos,windows}-latest × Node 20/24 (6) | — | gating | 6 |
| latency | {ubuntu,macos,windows}-latest / Node 22 (3) | — | report-only | 9 |
| t1-verdict | ubuntu-latest | all gating and warn jobs; `if: always()` | gating | P4 slot |

## 7. User Workflows

1. **PR author (same repo).** Push the branch. `t1.yml` runs on that SHA, and opening a PR adds no second run. A red `t1 / <gate>` and `t1-verdict` name the failing gate. Reproduce it with `just <recipe>`.
2. **Fork contributor.** Open a PR. `t1-pr.yml` runs `t1-jobs.yml` with a read-only token and no secrets.
3. **Gate 3b.** The validator runs `just size-ratchet-gate`. A created or grown file over its limit needs an `approved_raises` issue.
4. **Gate 3c (delivery or bugfix).**
   1. Push the branch.
   2. Run `just ci-pr`.
   3. When T1 completes, run `just t1-evidence`.
   4. Complete the FR-64 inventory comparison and the `${{` grep.

   Any blocker stops the gate.
5. **Quarantine a flake.** Open a GH issue. Add `{binary_id, test, issue, reason, added}` to `quarantine.json`. Run `just rust-test` to validate. For a shared-state test, prefer a `serial` override with a `# shared:` comment.
6. **Change T1 machinery.** The negative proof runs the controls and the injections. It goes red if detection regressed or a control failed.
7. **Add a T1 job.** Update `t1-jobs.yml` and `t1-registry.json` together. `t1-verdict` (exit 2) and `t1-evidence` catch a mismatch.
8. **Raise a W0 baseline entry.** Add an `approved_raises` item naming a GH issue. This is a human decision.
9. **nan-026.** Replace the `contract` recipe body only.
10. **Write docs about retired commands.** Reword the text so it does not quote the literal command. There is no allow marker.

## 8. Constraints

- **D-031** (rewords D-020): no `pull_request_target`, no repo secrets, and a read-only token (`contents: read`) on every T1 trigger. Push runs serve same-repo branches and `pull_request` (`t1-pr.yml`) serves forks, per ADR-003. No self-hosted runners.
- **D-010:**
  - `release.yml` and the release-shared files stay byte-identical.
  - The pin reaches only `just` children and the `ci-env` job env.
  - `toolchain-guard` proves parity.
- **D-011:** Rust is Linux-only. The Node grid is exactly §6.
- **D-012:** no cut. D-024 is a simplification, not a scope cut. If effort overruns at Gate 3b, the escalation-only order is:
  1. R1 count and naming warnings;
  2. case b2;
  3. `t1-evidence` automation (ARCH §7).
- **D-018 / D-023:** the S8 limits apply. T1 is warn-only, with baseline-only exemptions, no refactors and R4 excluded. Gate 3b fails on findings for created or grown files.
- **D-026:** the 15-min budget applies to warm runs only. PL-SHIP is not marked proven at retro. The retro corrects Unimatrix #5973.
- **D-027 / D-034:** up to 16 short-lived canary branches are approved, one per scenario. This includes D-030 canaries 15 and 16. Each branch is deleted after its evidence is captured.
- **Runner and artifact behavior:**
  - Artifacts drop the exec bit, so `binary-verify` runs `chmod`.
  - ubuntu-22.04 needs setup-python 3.11.
  - The 10 GB cache is shared with `release.yml`. If it thrashes, saves are restricted to `main`.
  - `main` pushes also run T1 until nan-027 decides otherwise.

## 9. Dependencies

- **Tools:**
  - `just`, `cargo-nextest`, `cargo-deny` (all pinned);
  - rustup 1.89.0;
  - Python 3.11 + `requirements-infra.txt`;
  - Node 18–24;
  - openssl;
  - `gh` (authenticated; Gate 3c only).
- **Actions:**
  - `actions/checkout` (`fetch-depth: 0` for negative-proof, size-ratchet and ci-selftest);
  - `actions/cache`;
  - `upload-artifact` / `download-artifact`;
  - `setup-node`, `setup-python`;
  - `taiki-e/install-action` (SHA), `Swatinem/rust-cache` (SHA);
  - the local `t1-provision`.
- **New config and data:**
  - `t1-registry.json` (id, mode, cells);
  - `nextest.toml`;
  - `quarantine.json`;
  - `model.lock`;
  - `rust-size-baseline.json`;
  - `negative-proof-paths.txt`;
  - `deny.toml`;
  - `requirements-infra.txt`;
  - `gh-run-view-jobs.json` (captured from a real run);
  - `infra-smoke-deselect.txt`, only if the split applies.
- **Existing, consumed unmodified:**
  - `install-ort-linux.sh`, `ort-requirements.txt`;
  - infra-001 `harness/`, `suites/`, `pytest.ini`;
  - `cloud-cycle-lib.sh`;
  - the npm test scripts;
  - `check-inference-sites.sh`;
  - `computeProjectHash`;
  - `e2e-harness.js`, `wire-fixture.js`;
  - `unimatrix model-download`.
- **Edited:**
  - `real-server.js`;
  - `run-hook-client.js` (comments);
  - the infra-001 Dockerfile;
  - 4 clippy sites and 2 fmt files;
  - the 17 ARCH §8 paths, including `CLAUDE.md`.

## 10. NOT in Scope

- Making `t1 / t1-verdict` or any other check required, or any branch-protection change. Only the handoff text (FR-66) is in scope.
- nan-026 contract checks, beyond the no-op slot.
- `release.yml` changes and T4 promotion-by-digest (nan-028).
- T2 work (nan-027):
  - full infra-001;
  - HTTPS parity;
  - container build;
  - version skew;
  - the `init --bundle` round-trip (#814) as a T2 gate;
  - SHA-tagged candidates;
  - the P4 manifest beyond the `t1-gates.json` seed;
  - merge-commit skew.
- T3 work (nan-029/030): nightly eval, the flake detector, self-hosted runners.
- Promoting a cargo-deny check or the T1 W0 ratchet to enforcing. W0 R4.
- Fixing quarantined tests or xfails (#1038, #1054, #1055, #1051, #958, #757, #746, #815, #976), or #1062.
- Adding or removing platform or Node cells. Windows package-suite. macOS Rust.
- Latency enforcement. Parity-drift checks in CI.
- `q9-windows-mcp-proof.yml`, `collective-adoption.yml`, `collective-preadoption-check.yml`.
- Retiring commands in `.claude/agents/ndp/*`, `implementation-protocol.md` and `swarm-protocol.md` (D-022; follow-up GH #1070).
- Self-checking CI machinery removed by D-024:
  - the inventory floor;
  - the workflow parser and lint;
  - the path-set self-audit;
  - allow markers;
  - the exit-code probe;
  - the shim selftest.
- Source refactors or splits for W0.

## 11. Conflicts / Interpretations

- **C-1 (resolved, ARCH §3.4/§3.8, ADR-011 #6021).** The shim is staged beside a copied `build-info.json`. `binary-verify` is unchanged and has no bypass.
- **C-2 (interpretation, for the vision guardian).** SCOPE AC-01 says "a single T1 workflow runs on every `pull_request` to `main`". This spec reads it as one gate definition (`t1-jobs.yml`) with two trigger wrappers, giving exactly one gate-bearing run on every PR head SHA. Same-repo PRs get that run via push (ADR-003). Merge-result coverage is restored by the D-025 up-to-date rule once T1 is required.
- **C-3 (accepted evidence limit).** Three items can only be shown after merge:
  - the AC-15 live no-op (UO-07);
  - the fork single-run (UO-13);
  - dispatch (UO-04).

  Before merge, the evidence is SELFTEST cases inside the real HEAD run. Post-merge confirmation is recorded at retro.
- **C-4 (residual accepted, D-024).** Without the inventory floor, a cell removed from both `t1-jobs.yml` and the registry after this feature merges is not caught by CI. It is caught only by review of that workflow change. AC-02 and AC-03 are proven once, at this feature's Gate 3c (FR-64).

## 12. Open Questions

- **Closed:**
  - OQ-01..OQ-05 and OQ-07 (see prior revisions).
  - **OQ-A** by D-022: `uni` workflow plus `CLAUDE.md` only. The follow-up issue for `ndp` and legacy is GH #1070 (D-033).
  - **OQ-B** by D-027 and D-034: up to 16 canaries approved, one per scenario, each branch deleted after evidence.
- **OQ-06 (info):** UO-01's "cannot merge" holds only once `t1 / t1-verdict` is required (FR-66). PL-SHIP is not marked proven (D-026).
- **OQ-C** Closed by D-029: the extra FR-48 globs (`packages/unimatrix/bin/**`, `test/helpers/**`, `package.json`) are accepted.
