# nan-025 — Implementation Brief: PR Gate (CI tier T1)

GH #1064. Absorbs #1044, #1039, #979, #756, #688, #1063 (init part). Capability PL-SHIP (#5980, not marked proven; D-026).

**DECISIONS.md D-001..D-034 is binding.** Where this brief, the spec and the architecture differ from the register, the register wins. ADRs are binding; only uni-architect changes them. Raise conflicts to the scrum master.

## Source Document Links

| Document | Path |
|----------|------|
| Scope | product/features/nan-025/SCOPE.md |
| Decision Register (binding) | product/features/nan-025/DECISIONS.md |
| Scope Risk Assessment | product/features/nan-025/SCOPE-RISK-ASSESSMENT.md |
| Architecture | product/features/nan-025/architecture/ARCHITECTURE.md |
| ADR Index | product/features/nan-025/architecture/ADR-INDEX.md |
| Specification | product/features/nan-025/specification/SPECIFICATION.md |
| Risk Strategy | product/features/nan-025/RISK-TEST-STRATEGY.md |
| Alignment Report | product/features/nan-025/ALIGNMENT-REPORT.md |
| Acceptance Map | product/features/nan-025/ACCEPTANCE-MAP.md |

## Goal

Prove PR behavior at the PR, not at the release tag. Replace `ci.yml` and `nan-024-e2e.yml` with one T1 workflow family (`t1.yml`, `t1-pr.yml`, `t1-jobs.yml`) in which every step is `just <recipe>`. T1 keeps every current check and cell and adds fmt, clippy, nextest unit tests with an issue-linked quarantine, native infra-001 smoke, real `init` with projectHash read-back, a warn-only W0 size ratchet, warn-only cargo-deny, and an automated negative proof. All run against one build-once release binary. Local runs, T1, and delivery/bugfix Gate 3c share the same recipes; after delivery exactly one CI method remains in the `uni` workflow (D-019, D-022). Making T1 required is a non-goal (handoff in FR-66).

## Component Map

| Component | Tier | Pseudocode | Test Plan |
|-----------|------|-----------|-----------|
| C1 Entry-point layer (`justfile`) | hard | pseudocode/entry-point-layer.md | test-plan/entry-point-layer.md |
| C2 T1 workflows + `t1-provision` | hard | pseudocode/t1-workflows.md | test-plan/t1-workflows.md |
| C3 Toolchain pin, `toolchain-guard`, lint remediation | hard | pseudocode/toolchain-pin.md | test-plan/toolchain-pin.md |
| C4 Build-once + binary identity | hard | pseudocode/build-once.md | test-plan/build-once.md |
| C5 Rust unit tests + quarantine (nextest) | hard | pseudocode/rust-test-quarantine.md | test-plan/rust-test-quarantine.md |
| C6 infra-001 native smoke + model cache + timing | hard | pseudocode/infra-smoke-model-cache.md | test-plan/infra-smoke-model-cache.md |
| C7 init-temp-home + projectHash read-back | hard | pseudocode/init-temp-home.md | test-plan/init-temp-home.md |
| C8 Negative proof | hard | pseudocode/negative-proof.md | test-plan/negative-proof.md |
| C9 W0 size ratchet (+ Gate 3b `size-ratchet-gate`) | hard | pseudocode/size-ratchet.md | test-plan/size-ratchet.md |
| C10 cargo-deny | hard | pseudocode/cargo-deny.md | test-plan/cargo-deny.md |
| C11 Gate result contract, verdict, slots, selftest, one-method-guard | hard | pseudocode/gate-contract.md | test-plan/gate-contract.md |
| C12 Gate 3c + retirement edits | routine | pseudocode/gate3c-retirement.md | test-plan/gate3c-retirement.md |
| C13 #979 Dockerfile + USAGE-PROTOCOL | routine | pseudocode/dockerfile-usage-protocol.md | test-plan/dockerfile-usage-protocol.md |

### Cross-Cutting Artifacts (populated during Stage 3a)

| Artifact | Path | Consumed By |
|----------|------|-------------|
| Pseudocode Overview | pseudocode/OVERVIEW.md | Stage 3b (all agents), Gate 3a |
| Test Strategy + Integration Plan | test-plan/OVERVIEW.md | Stage 3c (tester), Gate 3a, Gate 3c |

Component file names above were confirmed in Stage 3a (all 13 pseudocode and test-plan files exist at the listed paths; OVERVIEW.md in each directory).

### Stage 3a Delivery Leader rulings (within register; flagged to primary in return)

1. Extra helper scripts under `scripts/ci/` (ci-pr.sh, tools-check.js, ci-env.sh, e2e-cert.sh, ort-install.sh, build-release.sh, binary-verify.sh, gate-lib.sh/js, gate-run.sh, smoke-classify.js, deny-classify.js, size-ratchet/*.js) accepted: ADR-001 forbids multi-line justfile logic; no file near cap.
2. `rust-test` model-download on cache miss uses a dev-profile `cargo run -p unimatrix-server -- model-download`; not a release build, so FR-16 holds (no other job builds the release binary).
3. Bugfix validator runs `just ci-pr` per FR-58/D-019 (register wins over lesson #5207).
4. Extra guard-hit edits accepted (`uni-retro/SKILL.md:205`, `USAGE-PROTOCOL.md:123`, no `cargo test ... |` left under `.claude/` for infra-002 lint).
5. Canary 10 neuters the script to print the PASS marker and exit 0 (hits FAIL path).
6. Canary 15: pass-first control runs `init-temp-home` on the broken install code, so `negative-proof` is ERROR (red) via the positive control; `negative-proof` runs (`run=true`); `t1-verdict` red. Replaces the brief's "passes" wording.
7. infra-smoke classifier and rust-test exit mapping get self-tests (new `scripts/ci/test/infra-smoke.test.js`; rust-test cases in `quarantine.test.js`). Fault signal is `failed + error >= 1` (ADR-011).
8. No extra canary for dropping the model cache from `infra-smoke`; covered by missing-prerequisite self-tests + canary 11.
9. `t1-verdict` excluded from its own needs-equality check; `t1-evidence` requires it success.

## Resolved Decisions

| Decision | Resolution | Source | ADR (Unimatrix ID) |
|----------|------------|--------|--------------------|
| Only CI method | Repo-root `justfile`; every workflow step is `just <recipe>`; pinned `just`/nextest/deny + `tools-check`; `ci-pr` Linux subset | D-003, D-019 | ADR-001 (#5982) |
| Toolchain pin | 1.89.0 (= MSRV = release compiler) via exported `RUSTUP_TOOLCHAIN`; no `rust-toolchain(.toml)`; `toolchain-guard` proves parity. Measured: 4 clippy findings, 3 fmt hunks at 1.89.0 | D-013, D-010 | ADR-002 (#5983) |
| Trigger set | push (all branches, no tags) + dispatch; `pull_request` for fork heads only; shared reusable workflow; required-check handoff is `t1 / t1-verdict` only plus "require up-to-date branches" | D-017, D-020, D-025 | ADR-003 (#6022) |
| Fate of old workflows | `ci.yml`, `nan-024-e2e.yml` deleted; every check, cell and gating status kept; test-count once; `t1-provision` composite; recipes exit 2 on missing prerequisite | D-005, D-006, D-011 | ADR-004 (#6013) |
| Build-once | One ubuntu-22.04 release build; artifact + `build-info.json`; consumers require `UNIMATRIX_BINARY`, verified by `binary-verify` | D-007, D-012 | ADR-005 (#5986) |
| Rust caching | rust-cache per class keyed on pin (exported before cache step), saved on all refs, `main` seeds | D-026 | ADR-006 (#6005) |
| Quarantine | nextest `ci` profile, filterset from `quarantine.json` (exact-match, issue-linked), `serial` group, slow-timeout FAIL | D-014 | ADR-007 (#6023) |
| Model cache | Key = hash of committed `model.lock` sha256; verify after restore; bounded retry on miss | D-014 | ADR-008 (#5989) |
| projectHash read-back | Real init legs L (built binary) and C (`init --bundle`) in one temp HOME; `read_back_project_hash` sourced unmodified | D-014 | ADR-009 (#5990) |
| Result contract | Exit 0/1/2 + `T1-GATE` marker; registry-driven `t1-verdict`; AC-02 proven once at Gate 3c; `contract` slot | D-024 | ADR-010 (#6015) |
| Negative proof | Fail-safe merge-base scope over broad globs; same-job positive control; staged counting shim; harness-side only | D-004, D-008, D-015, D-024 | ADR-011 (#6021) |
| W0 ratchet | Node script + baseline; R2/R3/R5 + R1 warn; R4 excluded; CI warn-only; Gate 3b `size-ratchet-gate` (rename = same file; no conservation exemption) | D-018, D-023, D-028 | ADR-012 (#6020) |
| cargo-deny | Three checks, per-check warn/deny variable, JSON classification; tool errors red | D-001 | ADR-013 (#5994) |
| Gate 3c + retirement | `just ci-pr` + `just t1-evidence`; one-time inventory comparison and `${{` grep; strict `one-method-guard`; `uni` scope + CLAUDE.md line | D-019, D-022, D-024 | ADR-014 (#6018) |
| Existing workflows not overwritten blindly; consolidation allowed with no coverage lost | T1 additive in intent; ci.yml fully integrated | D-002, D-006 | ADR-004 (#6013) |
| Gate 3c edits land on feature branch | Protocol/validator edits reach `main` only if the feature validates | D-003 | ADR-014 (#6018) |
| Negative proof is automated and committed | Not a manual demo; runs only when machinery changes (committed mechanism) | D-004, D-008 | ADR-011 (#6021) |
| No fault hook in prod binary | Harness-side shim + post-init fixture break | D-015 | ADR-011 (#6021) |
| #979 | Remove builder `cargo test --lib` from infra-001 Dockerfile; feature PR closes #979 | D-016 | ADR-014 (#6018) |
| Trigger security posture | No `pull_request_target`, no repo secrets, read-only token (`contents: read`) on every T1 trigger; push for same-repo branches, `pull_request` for forks per ADR-003. Supersedes the literal "pull_request only" wording of D-020 | D-020, D-031 | ADR-003 (#6022) |
| One-method scope | `uni` workflow + CLAUDE.md only; `ndp` and legacy protocols excluded; follow-up keep-or-archive issue is GH #1070 (https://github.com/dug-21/unimatrix/issues/1070), filed before delivery | D-022, D-033 | ADR-014 (#6018) |
| Override validation kept | Every nextest `serial`-group filter (`[[profile.ci.overrides]]`) must match >= 1 test, validated by `just rust-test`; a renamed test silently leaving the group is caught. Shim selftest drop stays (covered by canary 11 + shim-log assertion) | D-032 (refines D-024) | ADR-007 (#6023) |
| Gate 3b size rule | Created/grown over-limit file is FAIL unless `approved_raises` links an issue; no per-crate conservation (D-028) | D-023, D-028 | ADR-012 (#6020) |
| Self-checking layer simplified | Keep `t1-verdict` + registry-needs check and proof positive control; drop floor, parser, path self-audit, allow markers, exit probe | D-024 | ADR-010 (#6015), ADR-011 (#6021), ADR-014 (#6018) |
| Budget / PL-SHIP | 15-min budget is warm-run only; cold measured Wave 1; PL-SHIP not marked proven; retro corrects #5973 | D-026 | ADR-006 (#6005) |
| Canary branches | Short-lived canary pushes approved (up to 16, one branch per scenario, see Canaries); delete after evidence captured | D-027, D-030, D-034 | n/a (process) |
| Extra negative-proof globs | `packages/unimatrix/bin/**`, `test/helpers/**`, `package.json` accepted (OQ-C closed); superset only adds runs | D-029 | ADR-011 (#6021) |
| Real-source canaries | Add #1060 install-layout regression and a real Rust-source MCP response break to the canary set | D-030 | n/a (process) |
| No deferral, no cuts | If size forces a cut, escalate to human with the cut list | D-012 | n/a (process) |

## Wave Ordering for Delivery

Wave 1 must report cold and warm `build` time and a first native smoke timing before Wave 2 closes (SR-03).

| Wave | Components | Content and exit conditions |
|------|-----------|-----------------------------|
| 0 (prereqs) | — | `gh auth status` OK (Gate 3c and canaries need `gh`; `t1-evidence` is blocked without it). Network + git auth to `origin` available (`git fetch origin main` at Gate 3b, exit 2 otherwise). Choose tool pins (`just_version`, `nextest_version`, `deny_version`: latest stable at delivery start that is >= 14 days old). |
| 1 | C1, C2, C3, C4 | `justfile` skeleton + `ci-env`/`tools`/`tools-check`; `t1.yml`, `t1-pr.yml`, `t1-jobs.yml` skeleton, `t1-provision`; pin + `toolchain-guard` + 4 clippy fixes + 1 `cargo fmt` (3 hunks); `build-release` + `binary-verify` + artifact. **Push the branch early** so `t1.yml` runs on HEAD (bootstrap, SR-15; dispatch only works once `t1.yml` is on `main`). **Measure and record:** cold and warm times for `build`, `rust-test`, `rust-clippy`; first native smoke timing. **Nextest triage (R-02, FR-26):** run `just rust-test` 3x on HEAD with cold and warm model cache; compare failing set with `cargo test --workspace`; resolve each delta by a `serial` override (with `# shared: <path\|static\|port>` comment), a model-cache fix, or a quarantine entry whose issue says "nextest-only" or "pre-existing flake". Never raise slow-timeout silently. If warm `rust-test` still exceeds the budget, escalate to the SM with figures (do not revert to `cargo test`). |
| 2 | C5, C6, C7, C9, C10, C11 | `rust-test` + quarantine; `infra-smoke` + `model-ensure` + `model.lock` + `smoke-timing.json`; `init-temp-home`; `check-rust-file-size.js` + baseline (generated **after** lint remediation) + `size-ratchet-gate`; `deny`; gate contract, `t1-registry.json`, `t1-verdict`, `contract` slot, `ci-selftest`, `one-method-guard`. Wave 1 triage and timings must be recorded before this wave closes. |
| 3 | C8 | Negative proof: scope evaluator, `negative-proof-paths.txt`, `mcp-corrupt-shim.py`, cases (a), (b1), (b2), controls and fault-specific assertions. Record proof wall time. Apply smoke split rule if a machinery PR exceeds the warm budget. |
| 4 | C12, C13 | **Gate 3c / Gate 3b protocol edits land on the feature branch (D-003)**: delivery protocol, bugfix protocol, `uni-validator.md`, `uni-tester.md`, `uni-scrum-master.md`, `uni-rust-dev.md`, `.claude/rules/rust-workspace.md`, `uni-release` skill, USAGE-PROTOCOL, infra-001 Dockerfile, `run-hook-client.js` comments, CLAUDE.md line. Delete `ci.yml` and `nan-024-e2e.yml`. Capture `gh-run-view-jobs.json` from a **real** T1 run on the feature branch. Run `one-method-guard` and reword any prose that trips it. Link GH #1070 (the `ndp`/legacy follow-up, D-022/D-033) in the testing report. Update #970 and #693 (see Issue Updates). Run canaries (D-027). |

Gate 3b: validator runs `git fetch origin main` then `just size-ratchet-gate` (D-023); fetch failure is exit 2 = Gate 3b blocker. Gate 3c: `just ci-pr`, `just t1-evidence`, one-time inventory comparison against SCOPE rows 1-10, `${{` grep of `t1*.yml` and `t1-provision/action.yml`, `release.yml` byte-identity diff.

## Retirement List (17 paths; D-019, AC-23, FR-61)

| # | Path | Retired form | Replacement |
|---|------|--------------|-------------|
| 1 | `.github/workflows/ci.yml` | whole file | deleted -> `t1*.yml` |
| 2 | `.github/workflows/nan-024-e2e.yml` | whole file incl. `push: feature/nan-024` | deleted -> `t1*.yml` |
| 3 | duplicate `test-count` job | second run | single `node-audit` step |
| 4 | `.claude/protocols/uni/uni-delivery-protocol.md` Stage 3c tester prompt | unit + `pytest -m smoke` instructions | `just ci-pr`, `just infra-suite`, `just t1-evidence` |
| 5 | same, Gate 3c prompt | "Verify integration smoke tests (pytest -m smoke) passed" | verify `just ci-pr` table + `just t1-evidence` citation on HEAD |
| 6 | same, "Cargo Output Truncation" | hardened workspace test line, workspace clippy, `cargo audit` | `just rust-test`, `just rust-clippy`, `just deny` |
| 7 | `.claude/protocols/uni/uni-bugfix-protocol.md` (~309-312, ~549-552) | cargo test/clippy/pytest smoke | `just ci-pr` + `just t1-evidence` (push, wait for T1, then Gate 3c) |
| 8 | `.claude/agents/uni/uni-validator.md` (~109, ~172-174, ~281) | subjective 500-line FAIL, cargo test, pytest smoke | Gate 3b `just size-ratchet-gate`; Gate 3c `just ci-pr`, `just t1-evidence`, inventory comparison, `${{` grep; state network + git auth + `gh` auth preconditions |
| 9 | `.claude/agents/uni/uni-tester.md` (~114-116, 238, 271, 333-334) | cargo test, pytest smoke | `just rust-test`, `just infra-smoke`, `just infra-suite` |
| 10 | `.claude/agents/uni/uni-scrum-master.md` (~197-200) | cargo test/clippy block | `just rust-test`, `just rust-clippy` |
| 11 | `.claude/agents/uni/uni-rust-dev.md` (104-105, 158) | workspace fmt/clippy/test gate lines | `just rust-fmt`, `just rust-clippy`, `just rust-test` (per-crate `cargo test -p` inner loop stays) |
| 12 | `.claude/rules/rust-workspace.md` (21-24, 36, 51-59, 127-128, 138) | mandated workspace cargo forms; prose quoting them | points to `just` recipes; prose reworded (strict guard, no allow marker) |
| 13 | `.claude/skills/uni-release/SKILL.md` (138, 291) | `cargo test --workspace --no-run` | `just rust-test-build` |
| 14 | `product/test/infra-001/USAGE-PROTOCOL.md` (111, 148, 164, 172-174, 211, 318, 328, 342; line 90 compose smoke) | `pytest -m smoke`, `cargo test --lib` gate, Docker smoke | `just infra-smoke`, `just infra-suite`, `just rust-test`; Docker sections relabelled "container portability check - not a gate" |
| 15 | `product/test/infra-001/Dockerfile` | builder `RUN cargo test --lib --workspace` | removed (#979) |
| 16 | `packages/unimatrix/test/run-hook-client.js` comments | `ci.yml` / `nan-024-e2e.yml` references | `t1-jobs.yml` |
| 17 | `CLAUDE.md` | no statement of the CI method | one line: CI runs only through `just` (`just ci-pr` locally; T1 runs the same recipes) |

`one-method-guard` scope: `CLAUDE.md`, `.github/workflows/`, `.claude/agents/uni/`, `.claude/protocols/uni/`, `.claude/rules/`, `.claude/skills/uni-*/`, USAGE-PROTOCOL.md, `README.md`. Exempt: `justfile`, `scripts/ci/`. No allow marker. Out of scope (D-022): `.claude/agents/ndp/`, `implementation-protocol.md`, `swarm-protocol.md`.

## Files to Create/Modify

**Create (root and workflows)**
- `justfile` — only CI method; vars, exports, one-line recipes (~220 lines)
- `.github/workflows/t1.yml`, `t1-pr.yml` — triggers only (~25 lines each)
- `.github/workflows/t1-jobs.yml` — all gate jobs, `workflow_call` (~480 lines)
- `.github/actions/t1-provision/action.yml` — composite provisioning (~120 lines)

**Create (`scripts/ci/`)**
- `rust-test.sh`, `quarantine.js`, `quarantine.json`, `nextest.toml`
- `infra-smoke.sh`, `model-ensure.sh`, `model.lock`, `requirements-infra.txt`
- `init-temp-home.js`, `init-temp-home-verify.sh`
- `negative-proof-scope.sh`, `negative-proof.sh`, `negative-proof-paths.txt`, `negative-proof/mcp-corrupt-shim.py`
- `check-rust-file-size.js`, `rust-size-baseline.json`
- `deny.sh`, `deny.toml`
- `t1-verdict.js`, `t1-evidence.js`, `t1-registry.json`, `one-method-guard.js`, `toolchain-guard.sh`
- `test/*.test.js` (7 files: quarantine, ratchet, scope, deny, verdict, evidence, guard) and `test/fixtures/gh-run-view-jobs.json` (captured from a real run)

**Modify**
- `packages/unimatrix/test/helpers/real-server.js` — `UNIMATRIX_BINARY` first (hard-fail if set and missing); fallbacks unchanged
- `packages/unimatrix/test/run-hook-client.js` — comment references only
- `crates/**` — 4 clippy sites (1 prod attribute in `mcp/cap_ceiling.rs`; 3 test-only) and 3 fmt hunks in `store/cycle_review_index.rs` and `store/graph_queries_ranked_tests.rs`
- `product/test/infra-001/Dockerfile`, `product/test/infra-001/USAGE-PROTOCOL.md`
- Protocol/agent/rule/skill/CLAUDE.md files per the retirement list

**Delete:** `.github/workflows/ci.yml`, `.github/workflows/nan-024-e2e.yml`

**Must stay byte-identical to `main`:** `release.yml`, `.github/scripts/install-ort-linux.sh`, `.github/scripts/ort-requirements.txt`, `product/test/infra-001/{harness,suites}/**`, `product/test/infra-001/pytest.ini`, `scripts/*.sh` (incl. `product/test/infra-001/scripts/cloud-cycle-lib.sh`, `product/test/infra-001/scripts/release-gate-lib.sh`), `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`, root `Dockerfile`, `.dockerignore`. A deviation requires: negative-proof glob coverage confirmed, matching `release-gate-*-logic-test.sh` run, output in the testing report; otherwise Gate 3c FAIL.

## Data Structures

- **Gate marker**: last stdout line `T1-GATE <gate> <PASS|WARN|FAIL|ERROR> [check-id] [detail]`. Exit 0 pass/warn, 1 finding/fail, 2 tool/config/setup error.
- **`t1-registry.json`**: `{"version":1,"jobs":[{"id":str,"mode":"gating"|"warn"|"report-only","cells":[{"os":str,"node":str|null}]}]}`
- **`quarantine.json`**: `{"version":1,"entries":[{"binary_id":str,"test":str,"issue":int,"reason":str,"added":"YYYY-MM-DD"}]}` (nextest identifiers; doctests not quarantinable; nan-029 consumes)
- **`build-info.json`**: `{sha, dirty, version, toolchain:"1.89.0", profile:"release", rustflags, built_at}`
- **`model.lock`**: `{"version":1,"models":[{"dir":str,"source":"sentence-transformers/all-MiniLM-L6-v2","files":{"model.onnx":sha256,"tokenizer.json":sha256}}]}`
- **`rust-size-baseline.json`**: `{"version":1,"limits":{"prod":500,"test":1000},"files":{path:{"kind","lines","inline_test_mods"}},"approved_raises":[{"path","issue","lines"}]}`
- **`t1-gates.json`**: `{"version":1,"sha","run_id","event","gates":[{"name","result","mode"}]}` (P4 seed)
- **`smoke-timing.json`**: `{sha, mark, collected, passed, failed, xfailed, wall_s, durations:[{nodeid, s}]}`
- **`negative-proof-paths.txt`**: one `:(glob)` pathspec per line: `.github/**`, `justfile`, `scripts/ci/**`, `product/test/infra-001/**`, `packages/unimatrix/lib/**`, `packages/unimatrix/bin/**`, `packages/unimatrix/test/helpers/**`, `packages/unimatrix/package.json`
- **Artifact** `t1-server-linux-x64`: `unimatrix` + `build-info.json`, 3-day retention, downloaded to `$GITHUB_WORKSPACE/target/t1-server/`

## Function Signatures (key interfaces)

- Justfile variables: `rust_pin := "1.89.0"`, `just_version`, `nextest_version`, `deny_version`, `size_ratchet_mode := "warn"`, `deny_advisories_mode`/`deny_bans_mode`/`deny_licenses_mode := "warn"`, `INFRA_SMOKE_MARK := "smoke"`. Exports: `RUSTUP_TOOLCHAIN`, `CARGO_TERM_COLOR`, `UNIMATRIX_MODEL_CACHE`.
- Gate recipes: `rust-fmt rust-clippy rust-test rust-test-build build-release binary-verify infra-smoke infra-suite init-temp-home init-temp-home-setup <dir> init-temp-home-verify <dir> node-hook-client node-package node-zero-deps node-size node-audit-suites node-test-count node-wiring-e2e node-wiring-local parity-layer2 latency-report <out> inference-sites toolchain-guard size-ratchet deny contract ci-selftest one-method-guard negative-proof-scope negative-proof t1-verdict`
- Support recipes: `ci-pr ci-env tools tools-check toolchain ort-install py-deps model-ensure e2e-cert <dir> t1-evidence parity-drift size-ratchet-gate`
- `ci-pr` order: `tools-check toolchain toolchain-guard rust-fmt rust-clippy build-release rust-test infra-smoke init-temp-home node-wiring-local parity-layer2 contract node-hook-client node-package node-audit node-wiring-e2e inference-sites size-ratchet deny ci-selftest negative-proof`. Continues past failures, prints `T1-GATE` table, ERROR (2) takes precedence over FAIL (1), ends with NOT RUN LOCALLY list.
- Env contracts: `UNIMATRIX_BINARY` (required by every binary consumer), `E2E_SERVER_BINARY`/`E2E_REQUIRE_LOCAL` (set by `node-wiring-local`), `NEGATIVE_PROOF_REAL_BINARY`, `NEGATIVE_PROOF_SHIM_LOG`, `INFRA_SMOKE_MARK`, `CARGO_TEST_TIMEOUT_SECS` (default 1200).
- Existing, consumed unmodified: `read_back_project_hash <cred_root> [fail_prefix]` (`product/test/infra-001/scripts/cloud-cycle-lib.sh:153`; caller defines `log()`/`fail()` first), `computeProjectHash(projectRoot)`, e2e helpers `startStub`, `bundleFor`, `initBundle`, `makeFixture`, `stagedCli`.
- CLI: `check-rust-file-size.js [--write-baseline | --tighten | --feature-gate <merge-base>]`.
- Shim argv rule: intercept iff, after skipping leading `--project-dir <v>` and `--<name>=<v>`, first token is `serve` and `--stdio` follows; else `os.execv(real, [real]+args)`.
- `t1-verdict`: reads `process.env.T1_NEEDS`; exit 2 if `needs` keys != registry gating+warn jobs; exit 1 if any result != `success`.
- Job-graph (check names `t1 / <id>`): `build`, `rust-fmt`, `rust-clippy`, `rust-test`, `infra-smoke`, `init-temp-home`, `node-wiring-local`, `parity-layer2`, `contract`, `negative-proof`, `inference-sites`, `toolchain-guard`, `size-ratchet`, `deny`, `ci-selftest`, `node-hook-client` (12 cells), `node-package` (8), `node-audit`, `node-wiring-e2e` (6), `latency` (3, report-only), `t1-verdict`. Matrix names: `<id> (os=<os>, node=<node>)`. Full table: ARCHITECTURE.md section 3.3.

## Modularity Accounting (standard #693; W0 R2 applies to `.rs` only)

| File | Est. lines |
|------|-----------|
| `justfile` | 220 |
| `t1-jobs.yml` | 480 |
| `t1.yml`, `t1-pr.yml` | 25 each |
| `t1-provision/action.yml` | 120 |
| `check-rust-file-size.js` (largest script, incl. `--feature-gate`) | 500 |
| `quarantine.js` (validate + filterset + serial-override check) | 200 |
| `init-temp-home.js` | 200 |
| `negative-proof.sh` | 170 |
| `t1-evidence.js` | 160 |
| `negative-proof/mcp-corrupt-shim.py` | 140 |
| `t1-verdict.js` | 140 |
| `infra-smoke.sh`, `deny.sh` | 120 each |
| `rust-test.sh`, `init-temp-home-verify.sh` | 110 each |
| `one-method-guard.js` | 100 |
| `model-ensure.sh`, `negative-proof-scope.sh` | 90 each |
| `toolchain-guard.sh` | 70 |
| `scripts/ci/test/*.test.js` (7 files) | 100-300 each |
| data files (baseline ~150 entries, quarantine, lock, paths, deny.toml, requirements, registry, nextest.toml) | data/config |

Total about 3,150 new lines (down from ~4,100 after D-024). No new file approaches the 1,000-line cap. Edited Rust files shrink or keep line count, so the W0 baseline (generated after remediation) is unaffected. No cut is forced (D-012). If effort overruns at Gate 3b, escalation-only cut order: (1) R1 inline-test count and naming warnings; (2) negative-proof case b2 (b1 stays); (3) `t1-evidence` automation (validator cites manually). Not proposed now; any cut goes to the human.

## Constraints

- D-020/D-031: push (same-repo) and `pull_request` (fork) triggers only, read-only token on every trigger, no `pull_request_target`, no `secrets.*`, no self-hosted labels, `contents: read`; third-party actions pinned by 40-hex SHA.
- D-010: `release.yml` and release-shared files byte-identical; no root `rust-toolchain(.toml)`; pin reaches only `just` children and `ci-env`.
- D-011: Rust jobs Linux-only; Node grid verbatim (hook-client 12, package 8 with no Windows, wiring-e2e 6, latency 3 report-only); OS labels verbatim; binary consumers on `ubuntu-22.04` (glibc match with build).
- No `${{ }}` inside any `run:` body; event/job data reaches steps via `env:` only (R-24). Logged paths neutralise `::`.
- Every non-provisioning step is `run: just <recipe>`; every job runs checkout first, then `t1-provision`; composite `run:` has `shell: bash`; composite inputs compared as strings (`== 'true'`).
- Recipes never skip on a missing prerequisite (exit 2). No `binary-verify` bypass. No fallback to `target/release` at recipe layer.
- Artifacts drop the exec bit: `binary-verify` runs `chmod +x`.
- Python 3.11 required on ubuntu-22.04 (setup-python); infra-001 `harness/`, `suites/`, `pytest.ini` unmodified.
- Negative-proof trigger uses in-job path evaluation, not workflow-level `paths:` (skipped required checks stay pending).
- `.cargo/config.toml` caps `build.jobs = 6`; override with `CARGO_BUILD_JOBS` if needed.
- Never touch the real `~/.unimatrix` (assert unchanged, present or absent; #1054). Layer 1 goldens replayed, never regenerated; parity drift stays local (`just parity-drift`).
- Production binary has no fault hook (grep `crates/` for `NEGATIVE_PROOF` = 0 hits).
- Budget: warm T1 <= 15 min (D-026). Smoke split rule at ~10 min warm smoke, applied only through `INFRA_SMOKE_MARK` + `scripts/ci/infra-smoke-deselect.txt`; no suite edits.
- Anti-stub: no TODO or placeholder; `just contract` is a real no-op that prints `T1-GATE contract PASS 0 contract checks registered`.
- Targeted compile discipline: use `cargo test -p`/`cargo check -p` in inner loops (lessons #2400, #3439, #3815); workspace runs go through the `just` recipes.
- Public repo: all logs and artifacts are public.

## Dependencies

- Tools (pinned): `just`, `cargo-nextest`, `cargo-deny`; rustup 1.89.0; Python 3.11 + `requirements-infra.txt` (pytest, pytest-timeout, pytest-json-report, exact pins); Node 18/20/22/24; openssl; `gh` (authenticated; Gate 3c, `t1-evidence`, canaries).
- Actions: `actions/checkout` (`fetch-depth: 0` for negative-proof, size-ratchet, ci-selftest), `actions/cache`, `upload-artifact`/`download-artifact`, `setup-node`, `setup-python`, `taiki-e/install-action` (SHA), `Swatinem/rust-cache` (SHA), local `t1-provision`.
- Existing assets consumed: `install-ort-linux.sh` + `ort-requirements.txt`, infra-001 harness/suites, `cloud-cycle-lib.sh`, npm test scripts, `check-inference-sites.sh`, `e2e-harness.js`, `wire-fixture.js`, `unimatrix model-download`.
- External service: HuggingFace (model, only on cache miss), advisory DB (cargo-deny).
- Delivery prerequisites: `gh auth` working; `git fetch origin main` works at Gate 3b (network + git auth); permission to push the canary branches (up to 16, one per scenario, approved, D-027/D-030/D-034) and delete them afterward.
- Downstream: nan-026 fills `just contract`; nan-027 reuses `t1-jobs.yml` via `workflow_call`, `build-info.json`, `t1-gates.json`; nan-029 reads `quarantine.json` + nextest JUnit.

## Canaries (D-027, D-030, D-034; delete each branch after its run ID and result are captured in the testing report)

16 scenarios (original 14 plus the two D-030 design-review canaries). D-034 approves up to 16 short-lived same-repo branches, one per scenario, each pushed from feature HEAD with one deliberate change. The run ID and result of each is recorded in the testing report, then the branch is deleted.

| # | Deliberate change | Expected result (gate named) | UO / AC |
|---|-------------------|------------------------------|---------|
| 1 | fmt violation | `t1 / rust-fmt` and `t1-verdict` red | UO-01, AC-06 |
| 2 | clippy violation | `t1 / rust-clippy` and `t1-verdict` red | UO-01, AC-06 |
| 3 | failing hook-client assert | all 12 `t1 / node-hook-client (os=..., node=...)` cells red incl. macOS and Windows, no sibling cancelled | UO-01, AC-03 |
| 4 | failing non-quarantined unit test | `t1 / rust-test` red | UO-01, AC-07 |
| 5 | quarantine entry without issue | `t1 / rust-test` red, exit 2 | UO-08, AC-07 |
| 6 | baselined file grown by 1 | `size-ratchet` WARN annotation naming file; T1 green | UO-09, AC-11 |
| 7 | module move (`git mv` + path fix) | T1 green (size-ratchet WARN allowed) | UO-02 |
| 8 | break `build` | consumers skipped; `t1-verdict` red naming `build` | AC-05 |
| 9 | failing `contract` body | `t1 / contract` and `t1-verdict` red | UO-12, AC-17 |
| 10 | neuter `scripts/ci/infra-smoke.sh` to exit 0 | `t1 / negative-proof` red (FAIL) and `t1-verdict` red | UO-06, AC-15 |
| 11 | remove model cache from `negative-proof` job only | `t1 / negative-proof` ERROR via positive control, not PASS | AC-13 |
| 12 | leg C produces no `remote.json` | `t1 / negative-proof` ERROR via positive control | AC-14 |
| 13 | cargo-deny ban of a present crate | `deny-bans` WARN; T1 green | UO-10, AC-12 |
| 14 | non-`v*` tag push (delete the tag) | no T1 run created | UO-11, AC-01 |
| 15 (D-030) | reintroduce the #1060 install-layout regression in the real install code (`packages/unimatrix/lib/**` / `bin/**`) | `t1 / init-temp-home` red naming `install-layout` or `read-back`; `negative-proof` runs (`run=true`) and passes; `t1-verdict` red | UO-01, UO-06, AC-10, AC-14 |
| 16 (D-030) | break a real MCP tool response in the Rust source (not the harness shim) | `t1 / infra-smoke` red (`T1-GATE infra-smoke FAIL`, `failed + error >= 1`); `t1-verdict` red | UO-01, AC-08, AC-13 |

Canaries 15 and 16 prove detection of real-source breaks, not only the injected shim and fixture faults. Canary 16 edits `crates/**` on a throwaway branch only; it never reaches the feature branch (production binary stays free of fault hooks, FR-51). Delivery asks the human only if more than 16 branches are needed.

## Issue Updates (delivery / synthesizer tasks)

- **GH #1064**: updated by the synthesizer (body synced to approved design).
- **#970** (narrow): the ratchet absorbs measurement and no-grow logic using D-018 raw-line limits instead of #970's code-only 1,000 cap. Remaining in #970: Gate 3b auto-filing/commenting of `refactor(...)` issues from `just size-ratchet` findings. Synthesizer has commented.
- **#693** (superseded for `.rs`): its 1,000/600 code-only cap is superseded by D-018 limits held by the W0 ratchet. #693 stays open as the PL-10 modularity standard, with its "measure" rule pointing at `just size-ratchet`. Synthesizer has commented.
- **#979**: closed by the feature PR (`Closes #979` in PR body, AC-22).
- **Follow-up issue GH #1070** (already filed, D-033; https://github.com/dug-21/unimatrix/issues/1070): keep-or-archive decision for `.claude/agents/ndp/*`, `.claude/protocols/implementation-protocol.md`, `.claude/protocols/swarm-protocol.md` (D-022). Must be filed and linked in the testing report (AC-23).

## Handoffs and Retro Items

- **Required-check handoff (D-025, FR-66, AC-24)** to the baseline-sweep/branch-protection change (this feature changes no branch protection): (1) make only `t1 / t1-verdict` required; (2) enable "require branches to be up to date before merging" (restores merge-result coverage for push-tested heads); (3) never require the skipped same-repo `t1` check from `t1-pr.yml` (GitHub treats skipped as passing). Precondition per scope: T1 green for a week, quarantine list shrinking.
- **Retro checklist (WARN-2, C-3)**: record post-merge-only evidence for UO-04 (dispatch on a branch with `t1.yml` on `main`), UO-07 (live no-op negative-proof run on an unrelated change), UO-13 (fork PR single run, read-only, no secrets). Retro also corrects Unimatrix #5973 (CI model, "Rust validation lives in protocol gates and release.yml") and does **not** mark PL-SHIP (#5980) proven (D-026).
- **nan-027 handoff**: C-4 (a cell removed from both `t1-jobs.yml` and the registry after merge is caught only by review; no inventory floor), R-24 residual (no `${{`-in-`run:` regression check after merge; checked once at Gate 3c), R-27/R-28/R-07 accepted residuals (D-024), cache budget (10 GB shared; restrict saves to `main` if thrash; one-line change in ADR-006), whether T1 keeps running on `main` pushes (rebase-merge with preserved SHA yields a second run), full infra-001 / T2 scope, P4 manifest beyond `t1-gates.json`.
- **nan-026 handoff**: replace the `contract` recipe body only.

## NOT in Scope

- Making `t1 / t1-verdict` or any check required; any branch-protection change (handoff text only).
- nan-026 contract checks beyond the no-op slot; migration/schema/tool-schema/hook-payload checks.
- `release.yml` changes and T4 promotion-by-digest (nan-028).
- T2 (nan-027): full infra-001, HTTPS parity, container build and smoke, version skew, `init --bundle` round-trip (#814) as a gate, SHA-tagged candidates, P4 manifest, merge-commit skew.
- T3 (nan-029/030): nightly eval, flake detector, self-hosted runners.
- Promoting cargo-deny checks or the T1 W0 ratchet to enforcing; W0 R4; any refactor or split to satisfy W0 limits.
- Fixing quarantined tests or xfails (#1038, #1054, #1055, #1051, #958, #757, #746, #815, #976, the 15 xfails); fixing #1062.
- Adding or removing platform/Node cells; Windows package-suite; macOS Rust build.
- Latency enforcement (stays report-only per nan-024 D-096); Layer 1 parity regeneration or drift checks in CI.
- `q9-windows-mcp-proof.yml`, `collective-adoption.yml`, `collective-preadoption-check.yml`.
- Retiring commands in `.claude/agents/ndp/*`, `implementation-protocol.md`, `swarm-protocol.md` (follow-up issue only, D-022).
- Self-checking machinery removed by D-024: inventory floor, `D-NNN` commit rule, workflow parser/lint, path-set self-audit, allow markers, cross-OS exit probe, shim selftest. (Override validation was dropped by D-024 and restored by D-032; it is in scope.)

## Alignment Status

Source: ALIGNMENT-REPORT.md revision 3 (re-read after V-3 closure). Counts: PASS 5, WARN 1, VARIANCE 0, FAIL 0. **No open variances.**

- V-1 (one-method scope) -> D-022, resolved. V-2 (Gate 3b size rule) -> D-023, resolved. V-3 (per-crate line-conservation exemption) -> D-028, resolved: rule dropped, rename = same file, created/grown over-limit files (split products included) need an issue-linked `approved_raises` entry; AC-11b split fixture expects exit 1 without entry and exit 0 with one.
- WARN-3 (branch head vs merge ref) -> D-025, resolved (required-check handoff above). WARN-4/WARN-5 -> D-024, resolved. WARN-6 (Gate 3b `git fetch` precondition) -> resolved in FR-63 / AC-11b (`uni-validator.md` must state network + git auth next to `gh` auth).
- WARN-2 (open, retro item): post-merge-only evidence UO-04, UO-07, UO-13 (spec C-3). See Handoffs and Retro Items.
- Scope Additions WARN (accepted): proof globs `packages/unimatrix/bin/**`, `test/helpers/**`, `package.json` beyond the D-024 list; fail-safe superset, more proof runs on Node-client PRs, covered by the FR-32 split lever (accepted by D-029; OQ-C closed).
- Decision-driven additions beyond SCOPE ACs: AC-11b (D-023/D-028), AC-24 (D-025), FR-65 CLAUDE.md line (D-022).
- AC-02 and AC-03 are proven once at Gate 3c (D-024), not continuously; accepted residual C-4.
- Open items for the human: none. OQ-C closed by D-029; extra canaries added by D-030; D-031 rewords D-020; D-032 restores override validation; D-033 follow-up is #1070; D-034 approves up to 16 canary branches.
