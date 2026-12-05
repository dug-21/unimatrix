# Risk Coverage Report: nan-025

Final for 413c2541 (T1 run 46783151084; a report-only commit follows and its `just t1-evidence` citation is added after push); earlier HEAD f9df2cee (local gate runs below were on 53d8da9c; commits since: 7b22083a docs, 2db3de9b negative-proof TMPDIR, a5ffb588 t1-evidence fixes + real fixture, f9df2cee infra-smoke model check - all covered by the green T1 run on f9df2cee). Agent nan-025-agent-18-tester. Local host: Linux, 16 cores, Node v18.20.8.
Evidence tags: [LOCAL] done here; [GH-RUN] T1 run 46780347155 on f9df2cee; [CANARY] `testing/canary-evidence.md` (16/16 meet expectation); [POST-MERGE] retro item.

## Local gate results (`just ci-pr`)

Run 1 (as-is environment): 3m11s, exit 2. infra-smoke/negative-proof ERROR (pytest deps missing: `just py-deps` blocked by PEP 668 externally-managed Python). node-wiring-local, node-wiring-e2e, node-package FAIL - **environment, not feature**: stale untracked dir `packages/unimatrix/node_modules/@dug-21/unimatrix-linux-x64` (dated Nov 27, 43 MB binary) -> "refusing to overwrite" (wiring) and resolve-binary "Missing expected exception" (package, 2 fails). Dir moved to scratchpad `stale-linux-x64`.

Run 2 (scratchpad venv on PATH with `requirements-infra.txt`; stale dir removed): **16m37s, exit 0**.

| gate | result | detail |
|---|---|---|
| tools-check, toolchain | PASS | |
| toolchain-guard | PASS | pin=1.89.0 parity Cargo.toml, release.yml x2, Dockerfile, infra-001 |
| rust-fmt / rust-clippy | PASS / PASS | |
| build-release | PASS | wall_s=1 (warm cargo cache; cold not measured locally) |
| rust-test | PASS | 7240 run, 7240 passed, 35 skipped, quarantined=4; wall 39 s (run 1: 42 s) |
| infra-smoke | PASS | collected=37 passed=37 xfailed=0; 275.5 s |
| init-temp-home | PASS | read-back install-layout cred-mode installed-version |
| node-wiring-local / node-wiring-e2e | PASS | 45/45 each |
| parity-layer2, contract | PASS | contract: 0 contract checks registered |
| node-hook-client | PASS | 979 tests, 978 pass, 0 fail (1 skip) |
| node-package | PASS | 978 tests, 976 pass, 0 fail (2 skip) |
| node-zero-deps, node-size, node-audit-suites, node-test-count | PASS | |
| inference-sites | PASS | |
| size-ratchet | WARN | 2 findings (warn-only) |
| deny-advisories / bans / licenses | WARN 24 / PASS 0 / WARN 6 | warn-only |
| ci-selftest | PASS | |
| one-method-guard | PASS | 0 retired forms in 57 files |
| negative-proof | PASS | a, b1, b2 detected; case a failed+error=26, shim_corruptions=41; wall_s=540 |

NOT RUN LOCALLY: node-hook-client macOS/Windows; node-package macOS; node-wiring-e2e macOS/Windows; Node 20/22/24; latency (report-only); t1-verdict. -> [GH-RUN].

## Test Results

### Unit
- Rust nextest: 7240 / 7240 passed, 35 skipped, 4 quarantined (#757, #1072, #833, #1073). Quarantine accepted by human D-047 (#833, #1072, #1073). D-049 adds #1077 (unimatrix-vector `index::tests::test_compact_search_consistency`) and #1078 (unimatrix-server `eval::corpus::fixtures_tests::test_ac14_scenario_search_returns_non_empty_ranked_list`): 6 quarantined once those entries land in `scripts/ci/quarantine.json` (4 present at time of writing).
- `scripts/ci/test/` node tests: 153 / 153 pass (deny, evidence, guard, infra-smoke, quarantine, ratchet, scope, verdict).
- Node package suites: see table above.

### Integration (infra-001)
- smoke: 37/37 (275.5 s native, no docker).
- `protocol tools lifecycle`: collected 362; 354 passed, 7 xfailed, 1 xpassed; 52m56s. xfails pre-existing (GH#405, GH#406, tick-dependent lifecycle xfails); infra-001 harness/suites byte-identical to main, so no new xfails. XPASS `test_inferred_edge_count_unchanged_by_cosine_supports` is pre-existing behaviour, non-strict.
- **Defect found (feature docs):** `just infra-suite SUITES=security` (as written in `uni-tester.md:241`, `uni-delivery-protocol.md:364`, `uni-bugfix-protocol.md:310`, `USAGE-PROTOCOL.md:105,143`) passes the literal `SUITES=security` as the positional arg -> `T1-GATE infra-suite ERROR no such suite: suites/test_SUITES=protocol.py`. Working form: `just infra-suite "protocol tools lifecycle"`. **Fixed in 7b22083a** (docs now use the positional form).

## Evidence checks (Gate 3c one-time)

| Check | Result |
|---|---|
| `${{` inside `run:` bodies of `t1*.yml` + `t1-provision/action.yml` (YAML-parsed) | 0 |
| `pull_request_target` / `secrets.` / `self-hosted` | 0 / 0 / 0 |
| `permissions: contents: read` | t1.yml, t1-pr.yml, t1-jobs.yml |
| release.yml + byte-identical list vs origin/main | empty diff (release.yml, ORT scripts, infra-001 harness/suites/pytest.ini, top-level `scripts/*.sh`, cloud-cycle-lib, release-gate-lib, Cargo.toml/lock, .cargo/config.toml, Dockerfile, .dockerignore). `scripts/ci/*.sh` are new files only |
| `NEGATIVE_PROOF` in crates/ | 0 files |
| ci.yml, nan-024-e2e.yml | absent |
| GH #1070 | OPEN "retire or archive ndp-* agents and legacy implementation/swarm protocols" - https://github.com/dug-21/unimatrix/issues/1070 |
| FR-66 handoff | IMPLEMENTATION-BRIEF.md line 279 (only `t1 / t1-verdict` required; branches up to date; never require skipped `t1`) |

### Inventory comparison (SCOPE rows 1-10 vs t1-jobs.yml / t1-registry.json, static)

| Row | Old (origin/main) | T1 job | Cells | Mode | Match |
|---|---|---|---|---|---|
| 1 | enforce-inference-sites, ubuntu-latest | inference-sites | 1 | gating | yes |
| 2 | hook-client-matrix 3 OS x Node 18/20/22/24, ff=false | node-hook-client | 12 | gating, ff=false | yes |
| 3 | package-suite ubuntu/macos x 4 Node (no Windows) | node-package | 8 | gating, ff=false | yes |
| 4a-d | hook-client-audit (zero-deps, size, audit-suites, test-count) | node-audit | 1 | gating | yes (node-test-count once, in node-audit) |
| 5 | build-server ubuntu-22.04 | build | 1 | gating | yes |
| 6 | wiring-e2e 3 OS x Node 20/24 | node-wiring-e2e | 6 | gating | yes |
| 7 | wiring-e2e-local ubuntu-22.04/N20 | node-wiring-local | 1 | gating | yes |
| 8 | parity-layer2 ubuntu-22.04/N20 | parity-layer2 | 1 | gating | yes |
| 9 | latency-gate 3 OS / N22, continue-on-error | latency | 3 | report-only, coe=true | yes |
| 10 | test-count (dup of 4d) | collapsed into node-audit | - | - | yes (D-005) |

Rust jobs all on ubuntu labels. Confirmed by the `t1-evidence` cell listing on HEAD (run 46780347155).


## T1 evidence on HEAD

`just t1-evidence` (HEAD f9df2ceed46223bd8ca50c4addd33e6d97543d6d): `T1-GATE t1-evidence PASS run=46780347155 attempt=1 sha=f9df2ceed46223bd8ca50c4addd33e6d97543d6d`. Every registry cell mapped and present; all gating cells success incl. node-hook-client 12 (3 OS x 18/20/22/24), node-package 8 (ubuntu/macos), node-wiring-e2e 6; latency x3 report-only success; deny warn; t1-verdict success.
Prior green run: 46733828603 on 2db3de9b, attempt 4 (macOS cells cancelled "not acquired" on earlier attempts, rerun with `--failed`).

### Wall clock vs 15-min warm budget (D-026, AC-16)

Run 46780347155 (gh api jobs): first job created -> last job completed **18.0 min**. Critical path is execution, not queue: build 378 s exec (2 s queue, done +6.3 m) -> negative-proof 683 s exec (2 s queue, done +17.8 m). Other: rust-test 470 s, infra-smoke 454 s, rust-clippy 183 s. macOS queue up to 784 s (node-package macOS/20) but those cells end by +14.6 m, off the critical path.
**Cold run (model cache miss):** negative-proof log shows `Cache not found for input keys: t1-model-v1-5b07cb41...` and `model cache miss` (model downloaded). Warm figure not yet measured on GH; the one measured run exceeds 15 min by ~3 min, driven by negative-proof (positive controls ~double, R-31). **Warm run 46783151084 (413c2541, attempt 1, success):** created 00:56:43Z, updated 01:09:41Z = **13.0 min**. Build 00:56:47-00:59:58, negative-proof 01:00:00-01:09:21, infra-smoke 01:00:01-01:04:54; logs show `Cache hit for: t1-model-v1-5b07cb41...` and `T1-GATE model-ensure PASS cache hit (no network)`. **D-026 warm budget met (13.0 < 15 min); cold 18.0 min.** No split needed. Negative-proof only runs on machinery PRs (scope=run), so non-machinery PRs drop that 11.4 min leg.

## Coverage Summary (risks)

| Risk | Test(s) / evidence | Result | Coverage |
|---|---|---|---|
| R-01 | local controls + shim 41; GH-RUN 46780347155; canaries 10, 11 (attempt 2 run 46780369647), 12 | PASS | Full |
| R-02 | Wave 1 3x triage (wave1-triage.md), rust-test 2 green runs here | PASS | Full |
| R-03 | negative-proof shim_corruptions=41 >0 | PASS [LOCAL] | Full |
| R-04 | verdict.test.js; canary 8 (consumers skipped, verdict names build), canaries 1,2,4,9 | PASS | Full |
| R-05 | evidence.test.js + real fixture (a5ffb588, paginated jobs, no --commit); t1-evidence PASS on HEAD | PASS | Full |
| R-06 | canary 3: all 12 node-hook-client cells red incl. macOS/Windows, none cancelled | PASS | Full |
| R-07 | inventory table + t1-evidence cell listing on HEAD | PASS | Full (one-time) |
| R-08 | scope.test.js; canary 15 run=true; canary 16 run=true explained (new-branch base); live run=false is UO-07 post-merge | PASS | Full (no-op live: post-merge) |
| R-09 | positive controls a/b1/b2 PASS; run-1 missing py deps -> ERROR exit 2 (not false green) | PASS | Full |
| R-10 | toolchain-guard green on GH-RUN | PASS | Full |
| R-11 | guard.test.js mutation table; one-method-guard PASS | PASS | Full |
| R-12 | miss path run 46780347155; hit path run 46783151084 (cache hit, no network); canary 11 | PASS | Full |
| R-13 | native smoke green on GH runner; canary 16 FAIL failed=4 | PASS | Full |
| R-14 | init-temp-home PASS (4 checks) | PASS [LOCAL] | Full |
| R-15 | ratchet.test.js | PASS | Full |
| R-16 | deny.test.js; 3 deny markers | PASS | Full |
| R-17 | toolchain-guard parity | PASS | Full |
| R-18 | canary 14 (no run for non-v* tag); D-025 handoff | PASS / handoff | Full (future via handoff) |
| R-19 | protocol diffs; infra-suite doc defect fixed 7b22083a | PASS | Full |
| R-20 | quarantine.test.js; 4 entries validated, rust-test PASS | PASS | Full |
| R-21 | ci-pr run 1 continued past FAIL/ERROR, exit 2 precedence, NOT RUN list printed | PASS | Full |
| R-22 | node-package/hook-client PASS with UNIMATRIX_BINARY exported | PASS | Full |
| R-23 | build-release reports dirty=true + binary-verify warning | PASS | Full |
| R-24 | `${{` grep 0 | PASS | Full (one-time) |
| R-25 | clippy/fmt PASS; rust-test PASS | PASS | Full |
| R-26 | t1-provision exercised by every job in 46780347155; canary 11 | PASS | Full |
| R-27 | accepted residual; Gate 3c inventory | static PASS | Accepted |
| R-28 | rust-test serial-filter check PASS | PASS | Full |
| R-29 | evidence.test.js + real job-name fixture; t1-evidence mapped all cells | PASS | Full |
| R-30 | eliminated | - | - |
| R-31 | negative-proof wall 540 s | measured | Full |
| R-32 | ratchet.test.js --feature-gate fixtures | PASS | Full |

## Acceptance Criteria Verification

| AC | Status | Evidence |
|---|---|---|
| AC-01 | PASS (fork part POST-MERGE UO-13) | GH-RUN 46780347155 pre-PR incl. macOS/Windows; canary 14 tag no run; steps are checkout/t1-provision/upload/just; cancelled earlier runs on superseded pushes (46712711548, 46712432234); one-run-after-PR check at PR open |
| AC-02 | PASS | inventory table + t1-evidence cell listing on HEAD |
| AC-03 | PASS | Rust jobs ubuntu-22.04/latest; 12/8/6 cells; canary 3 |
| AC-04 | PASS | ci.yml, nan-024-e2e.yml absent |
| AC-05 | PASS | single build job in 46780347155; canary 8 |
| AC-06 | PASS | local fmt/clippy rustc 1.89.0; toolchain-guard green on GH |
| AC-07 | PASS | quarantine.test.js; canary 5 (exit 2 before tests); 4 issue-linked entries |
| AC-08 | PASS | infra-smoke green on GH; local 37/37 native; canary 16 |
| AC-09 | PASS | miss: 46780347155 (warning, download, verify); hit: 46783151084 `Cache hit for: t1-model-v1-5b07cb41`, `model-ensure PASS cache hit (no network)` |
| AC-10 | PASS | init-temp-home green GH + local 4 checks |
| AC-11 | PASS | ratchet selftests; canary 6 |
| AC-11b | PASS | feature-gate fixtures; canary 7 (rename not a raise) |
| AC-12 | PASS | 3 deny markers GH; canary 13 WARN green |
| AC-13 | PASS | GH-RUN negative-proof green; canaries 10, 11 (attempt 2), 16 |
| AC-14 | PASS | local b1/b2; canaries 12, 15 (#1060 shape) |
| AC-15 | PASS (live no-op POST-MERGE UO-07) | scope selftests; canary 15/16 run=true |
| AC-16 | PASS | warm 13.0 min (46783151084) <= 15; cold 18.0 min (46780347155); no T1/T2 split |
| AC-17 | PASS | contract green GH; canary 9; verdict selftest |
| AC-18 | PASS | protocol/validator/tester diffs; infra-suite doc fixed 7b22083a |
| AC-19 | PASS | byte-identity diff empty |
| AC-20 | PASS | t1-evidence PASS run=46780347155 sha=HEAD, all gating cells success |
| AC-21 | PASS | grep 0/0/0/0; contents: read x3 |
| AC-22 | PASS (REPO); `Closes #979` at PR body | |
| AC-23 | PASS | one-method-guard PASS local + ci-selftest GH; #1070 linked |
| AC-24 | PASS | brief line 279 |

## Timings and 15-min warm budget (AC-16)

Local (warm caches, 16 cores): build-release 1 s (cache hit; cold not measured here), rust-test 39-42 s (Wave 1: ~40 s), rust-clippy within 3m11s run-1 total (not separately timed), native infra-smoke 275.5 s (~277 s), negative-proof 540 s (~547 s earlier), full sequential `ci-pr` 16m37s. GH figures: see T1 evidence section (18.0 min, not warm).

## Gaps
- Post-merge only: UO-04, UO-07, UO-13.
- Local env only (not CI): `just py-deps` blocked by PEP 668 (used a venv); old `node_modules/@dug-21/unimatrix-linux-x64` broke 3 node gates locally.

## Rework log
- Gate 3a: 1 rework. Gate 3b: 1 rework (QUARANTINE_FILE override, 53d8da9c).
- Stage 3c findings fixed: infra-suite positional docs (7b22083a); negative-proof work dir under TMPDIR, found by real T1 run (2db3de9b); infra-smoke requires lock-verified model, exit 2 otherwise, found by canary 11 (f9df2cee). t1-evidence pagination/no --commit + real fixture (a5ffb588).

## Retro checklist
- UO-04 (dispatch with t1.yml on main), UO-07 (live no-op negative-proof on unrelated change), UO-13 (fork PR single run, read-only, no secrets): POST-MERGE.
- Correct Unimatrix #5973 (budget is warm-run only; D-026).
- PL-SHIP (#5980): not proven; do not mark.

## Decisions D-045..D-049 (human, DECISIONS.md)
- D-045: AC-10 narrowed real-HOME isolation check accepted.
- D-046: AC-14 canary 15 expectation = negative-proof ERROR via positive control.
- D-047: quarantine of #833, #1072, #1073 accepted.
- D-048 -> resolved by D-049: canary flakes `test_compact_search_consistency` (canary 1 run) and `test_ac14_scenario_search_returns_non_empty_ranked_list` (canary 11 run) are existing flakes, not nan-025 defects: each failed 1/5 isolated on origin/main f6901acc (testing/flake-baseline-d048.md). Quarantined, #1077 and #1078.
