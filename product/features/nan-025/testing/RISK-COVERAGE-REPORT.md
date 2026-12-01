# Risk Coverage Report: nan-025

HEAD 53d8da9c (tree dirty: STALLS.md, gate-3b-report.md docs only). Agent nan-025-agent-18-tester. Local host: Linux, 16 cores, Node v18.20.8.
Evidence tags: [LOCAL] done here; [GH-RUN] needs `just t1-evidence` on HEAD (T1 run 46713309520 on 53d8da9c was *queued* at time of writing); [CANARY] from `testing/canary-evidence.md` (agent 17; **not yet present** - pending); [POST-MERGE] retro item.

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
- Rust nextest: 7240 / 7240 passed, 35 skipped, 4 quarantined (#757, #1072, #833, #1073).
- `scripts/ci/test/` node tests: 153 / 153 pass (deny, evidence, guard, infra-smoke, quarantine, ratchet, scope, verdict).
- Node package suites: see table above.

### Integration (infra-001)
- smoke: 37/37 (275.5 s native, no docker).
- `protocol tools lifecycle`: collected 362; 354 passed, 7 xfailed, 1 xpassed; 52m56s. xfails pre-existing (GH#405, GH#406, tick-dependent lifecycle xfails); infra-001 harness/suites byte-identical to main, so no new xfails. XPASS `test_inferred_edge_count_unchanged_by_cosine_supports` is pre-existing behaviour, non-strict.
- **Defect found (feature docs):** `just infra-suite SUITES=security` (as written in `uni-tester.md:241`, `uni-delivery-protocol.md:364`, `uni-bugfix-protocol.md:310`, `USAGE-PROTOCOL.md:105,143`) passes the literal `SUITES=security` as the positional arg -> `T1-GATE infra-suite ERROR no such suite: suites/test_SUITES=protocol.py`. Working form: `just infra-suite "protocol tools lifecycle"`. Rework: fix the doc form (or make the recipe parameter accept the `SUITES=` form).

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

Rust jobs all on ubuntu labels. Static match only; AC-02/AC-03 GH-RUN cell listing via `t1-evidence` pending.

## Coverage Summary (risks)

| Risk | Test(s) / evidence | Result | Coverage |
|---|---|---|---|
| R-01 | negative-proof local: per-case control PASS, shim count 41, failed+error 26 | PASS [LOCAL]; GH-RUN + CANARY (model-cache removal) pending | Partial |
| R-02 | Wave 1 3x triage (wave1-triage.md), rust-test 2 green runs here | PASS | Full |
| R-03 | negative-proof shim_corruptions=41 >0 | PASS [LOCAL] | Full |
| R-04 | verdict.test.js (selftest); CANARY break build | selftest PASS; canary pending | Partial |
| R-05 | evidence.test.js; t1-evidence on HEAD | selftest PASS; GH-RUN pending | Partial |
| R-06 | CANARY UO-01(iii) macOS/Windows hook-client red | pending | Pending |
| R-07 | inventory comparison above | PASS (static); GH-RUN listing pending | Partial |
| R-08 | scope.test.js; negative-proof-paths.txt | PASS | Full |
| R-09 | positive controls a/b1/b2 PASS; run-1 missing py deps -> ERROR exit 2 (not false green) | PASS | Full |
| R-10 | toolchain-guard PASS; cache classes on GH rerun | LOCAL PASS; GH-RUN pending | Partial |
| R-11 | guard.test.js mutation table; one-method-guard PASS | PASS | Full |
| R-12 | AC-09 cache hit/miss | GH-RUN pending | Pending |
| R-13 | infra-smoke.test.js classification; native smoke 37/37 | PASS [LOCAL]; GH runner pending | Partial |
| R-14 | init-temp-home PASS (4 checks) | PASS [LOCAL] | Full |
| R-15 | ratchet.test.js | PASS | Full |
| R-16 | deny.test.js; 3 deny markers | PASS | Full |
| R-17 | toolchain-guard parity | PASS | Full |
| R-18 | CANARY non-v* tag; D-025 handoff | pending / handoff | Partial |
| R-19 | protocol diffs; **infra-suite `SUITES=` doc defect** | FAIL (doc) | Partial |
| R-20 | quarantine.test.js; 4 entries validated, rust-test PASS | PASS | Full |
| R-21 | ci-pr run 1 continued past FAIL/ERROR, exit 2 precedence, NOT RUN list printed | PASS | Full |
| R-22 | node-package/hook-client PASS with UNIMATRIX_BINARY exported | PASS | Full |
| R-23 | build-release reports dirty=true + binary-verify warning | PASS | Full |
| R-24 | `${{` grep 0 | PASS | Full (one-time) |
| R-25 | clippy/fmt PASS; rust-test PASS | PASS | Full |
| R-26 | t1-provision on GH | GH-RUN pending | Pending |
| R-27 | accepted residual; Gate 3c inventory | static PASS | Accepted |
| R-28 | rust-test serial-filter check PASS | PASS | Full |
| R-29 | evidence.test.js name template | PASS (selftest) | Partial |
| R-30 | eliminated | - | - |
| R-31 | negative-proof wall 540 s | measured | Full |
| R-32 | ratchet.test.js --feature-gate fixtures | PASS | Full |

## Acceptance Criteria Verification

| AC | Status | Evidence |
|---|---|---|
| AC-01 | PENDING [GH-RUN][CANARY][POST-MERGE fork] | REPO: steps are checkout/t1-provision/upload/just |
| AC-02 | PARTIAL | static inventory table PASS; t1-evidence listing pending |
| AC-03 | PARTIAL | Rust jobs Linux; matrices 12/8/6; canary pending |
| AC-04 | PASS | both files absent |
| AC-05 | PENDING [GH-RUN][CANARY] | |
| AC-06 | PASS [LOCAL]; GH-RUN pending | fmt/clippy PASS, toolchain-guard pin 1.89.0 |
| AC-07 | PASS | quarantine.test.js; rust-test quarantined=4 all issue-linked |
| AC-08 | PASS [LOCAL]; GH-RUN pending | native smoke 37/37, binary-verify PASS, no docker |
| AC-09 | PENDING [GH-RUN] | |
| AC-10 | PASS [LOCAL]; GH-RUN pending | 4 check ids PASS |
| AC-11 | PASS | ratchet selftests; size-ratchet WARN exit 0 |
| AC-11b | PASS | ratchet.test.js feature-gate fixtures |
| AC-12 | PASS [LOCAL]; canary pending | 3 deny markers, warn-only |
| AC-13 | PASS [LOCAL]; GH-RUN + CANARY pending | case a detected, shim 41 |
| AC-14 | PASS [LOCAL]; canary pending | b1, b2 detected |
| AC-15 | PASS (selftest); GH-RUN pending | scope.test.js |
| AC-16 | PARTIAL | local timings below; GH cold/warm pending |
| AC-17 | PASS [LOCAL]; GH-RUN pending | contract PASS 0 checks registered; verdict selftest |
| AC-18 | PARTIAL | protocol edits present; `SUITES=` form broken (defect above) |
| AC-19 | PASS | byte-identity diff empty |
| AC-20 | PENDING [GH-RUN] | run 46713309520 queued on 53d8da9c |
| AC-21 | PASS (static) | grep 0/0/0/0, contents: read x3 |
| AC-22 | PASS (REPO) | Dockerfile per gate 3b; `Closes #979` in PR body pending |
| AC-23 | PASS [LOCAL] | one-method-guard PASS; #1070 linked above |
| AC-24 | PASS | brief line 279 |

## Timings and 15-min warm budget (AC-16)

Local (warm caches, 16 cores): build-release 1 s (cache hit; cold not measured here), rust-test 39-42 s (Wave 1: ~40 s), rust-clippy within 3m11s run-1 total (not separately timed), native infra-smoke 275.5 s (~277 s), negative-proof 540 s (~547 s earlier), full sequential `ci-pr` 16m37s. In T1 jobs run in parallel; warm critical path is build + negative-proof (~9 min + build) - expected within 15 min, but the GH-RUN warm wall time is the deciding figure and is **pending**.

## Gaps
- All [GH-RUN] items: T1 run on HEAD not completed at writing; `just t1-evidence` not run.
- All [CANARY] items: `testing/canary-evidence.md` absent; Delivery Leader to fill.
- Defect: `just infra-suite SUITES=...` doc form (5 places) fails.
- Local env: `just py-deps` blocked by PEP 668 (used venv); stale node_modules dir breaks 3 node gates locally (not in CI).

## Retro checklist
- UO-04 (dispatch with t1.yml on main), UO-07 (live no-op negative-proof on unrelated change), UO-13 (fork PR single run, read-only, no secrets): POST-MERGE.
- Correct Unimatrix #5973 (budget is warm-run only; D-026).
- PL-SHIP (#5980): not proven; do not mark.
