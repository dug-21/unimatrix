# nan-025 Test Plan Overview

Sources: RISK-TEST-STRATEGY.md (rev 4), ACCEPTANCE-MAP.md, ARCHITECTURE.md, SPECIFICATION.md, DECISIONS.md (D-001..D-034 binding), ADRs #5982 #5983 #6022 #6013 #5986 #6005 #6023 #5989 #5990 #6015 #6021 #6020 #5994 #6018.

## Strategy

This feature is CI machinery. Rust behavior is unchanged except 4 clippy sites and 3 fmt hunks. Evidence classes (RTS evidence rule, lesson #5915):

| Class | Meaning | Where it runs |
|---|---|---|
| SELFTEST | `node --test scripts/ci/test/*.test.js` case | `t1 / ci-selftest` on HEAD + locally |
| LOCAL | `just <recipe>` on HEAD, output captured in testing report | devcontainer |
| GH-RUN | real T1 run, `headSha` = cited SHA, read from logs/markers/`t1-gates.json` | GitHub |
| CANARY | throwaway same-repo branch from feature HEAD, one deliberate change, run ID cited, branch deleted (D-034) | GitHub |
| GATE3C | one-time validator check | Gate 3c |
| REPO | file/diff/grep inspection | Gate 3b/3c |

Rule: reading YAML never discharges a GH-RUN/CANARY row. A SELFTEST alone never discharges a UO row (except UO-07 bounded exception C-3). Floor tests drive the assembled path: `just` recipe -> script -> real binary / real `gh` / real git, not a hand-built proxy.

## Selftest files (8, `scripts/ci/test/`)

| File | Component | Risks |
|---|---|---|
| `quarantine.test.js` | C5 | R-20, R-28, R-06 (rust-test classification) |
| `ratchet.test.js` | C9 | R-15, R-32 |
| `scope.test.js` | C8 | R-08, R-24 |
| `deny.test.js` | C10 | R-16 |
| `verdict.test.js` | C11 | R-04 |
| `evidence.test.js` | C11/C12 | R-05, R-29 |
| `guard.test.js` | C11 | R-11 |
| `infra-smoke.test.js` | C6 | R-13 s2, R-31 (classifier table S-1..S-7) |

Classifiers are factored to run on fixture input: `infra-smoke.sh` classification in `infra-smoke.test.js` (ruling 7); `rust-test.sh` exit mapping (R-06 s1, stub nextest / 124) in `quarantine.test.js`.

## Risk-to-test mapping

| Risk | Priority (rev 4) | Component plan | Key tests |
|---|---|---|---|
| R-01 | High | negative-proof | GH-RUN controls + shim count; canaries 11, 12, 15, 16 |
| R-02 | High | rust-test-quarantine | Wave 1 3x triage; GH-RUN green + JUnit |
| R-03 | Low | negative-proof | GH-RUN case (a) shim log, wall < 10 min, no orphans |
| R-04 | Low | gate-contract | verdict truth table; canary 8 |
| R-05, R-29 | Low/Med | gate-contract, gate3c-retirement | evidence selection fixtures on captured `gh-run-view-jobs.json`; LOCAL unpushed -> non-zero |
| R-06 | Low | rust-test-quarantine, t1-workflows | exit-map selftest; canary 3 (12 cells incl. macOS/Windows) |
| R-07, R-27 | accepted | t1-workflows, gate3c-retirement | GATE3C cell comparison vs SCOPE rows 1-10; canary 3 fail-fast |
| R-08 | Low | negative-proof | scope selftest; canaries 10, 15 (`run=true`), 16 (`run=false`) |
| R-09, R-26 | Low | t1-workflows | prerequisite-missing exit 2 selftests; GH-RUN tools-check log |
| R-10 | Med | build-once | GH-RUN cold/warm times, cache hits per class |
| R-11 | Med | gate-contract, gate3c-retirement | guard mutation table; LOCAL re-insert; #1070 cited |
| R-12 | Med | infra-smoke-model-cache | GH-RUN miss then hit; LOCAL corrupt/tamper |
| R-13 | Med | infra-smoke-model-cache | classifier fixtures; GH-RUN green; LOCAL preflight abort -> 2 |
| R-14 | Med | init-temp-home | four check ids; home present/absent; symlinked TMPDIR |
| R-15, R-32 | Med/Low | size-ratchet | classifier edge table; `--feature-gate` fixture repo; canary 7 |
| R-16 | Med | cargo-deny | classifier fixtures; GH-RUN 3 markers; canary 13 |
| R-17, R-25 | Med/Low | toolchain-pin | LOCAL 1.89.0 under 1.97.1 default; guard negatives; attribute-only diff |
| R-18 | Med | t1-workflows | GH-RUN single run, skipped `t1-pr` job, cancel-in-progress; canary 14 |
| R-19 | Med | gate3c-retirement | own Gate 3c runs edited text verbatim |
| R-21 | Low | entry-point-layer | LOCAL forced-fmt-red `ci-pr` |
| R-22, R-23 | Low | build-once | real-server.js both branches; dirty flag |
| R-24 | accepted | t1-workflows, negative-proof | GATE3C `${{` grep; inert `::` selftest |
| R-28 | Low | rust-test-quarantine | override zero-match -> 2 |
| R-31 | Med | negative-proof, infra-smoke | GH-RUN proof wall time; case (a) `failed+error>=1` |

## Canaries (D-027/D-030/D-034, up to 16 branches)

Each: branch `canary/nan-025-NN-<slug>` from feature HEAD, one change, push, wait, record run ID + named gate conclusion + `t1-verdict` conclusion in RISK-COVERAGE-REPORT, delete branch (and tag for #14).

| # | Change | Expected | Plan file |
|---|---|---|---|
| 1 | fmt violation | `rust-fmt` red, verdict red | toolchain-pin |
| 2 | clippy violation | `rust-clippy` red, verdict red | toolchain-pin |
| 3 | failing hook-client assert | all 12 `node-hook-client` cells red (macOS + Windows cited), none cancelled | t1-workflows |
| 4 | failing non-quarantined unit test | `rust-test` red | rust-test-quarantine |
| 5 | quarantine entry without issue | `rust-test` red, `T1-GATE rust-test ERROR`, exit 2 before tests | rust-test-quarantine |
| 6 | baselined file +1 line | `size-ratchet` WARN annotation naming file/kind/count/baseline; T1 green | size-ratchet |
| 7 | `git mv` module + path fix | T1 green; `just size-ratchet-gate` on SHA exits 0 | size-ratchet |
| 8 | break `build` | consumers skipped; verdict red naming `build` | build-once |
| 9 | failing `contract` body | `contract` red, verdict red, only justfile changed | gate-contract |
| 10 | `infra-smoke.sh` neutered to print `T1-GATE infra-smoke PASS` then exit 0 (ruling 5) | `negative-proof` FAIL, verdict red | negative-proof |
| 11 | model cache removed from `negative-proof` job | `negative-proof` ERROR via control | negative-proof |
| 12 | leg C writes no `remote.json` | `negative-proof` ERROR via control | negative-proof |
| 13 | deny ban on present crate | `deny-bans` WARN; T1 green | cargo-deny |
| 14 | non-`v*` tag push | no T1 run created; tag deleted | t1-workflows |
| 15 | #1060 regression in real install code | `init-temp-home` red naming `install-layout`/`read-back`; `negative-proof` `run=true`, ERROR via positive control (ruling 6); verdict red | init-temp-home |
| 16 | real MCP tool response broken in `crates/**` | `infra-smoke` FAIL `failed+error>=1`; `negative-proof` `run=false`; verdict red; never merged | infra-smoke-model-cache |

## Integration harness plan (infra-001)

- infra-001 `harness/`, `suites/`, `pytest.ini` stay byte-identical to `main` (REPO diff at Gate 3c). No new infra-001 tests: this feature adds no MCP-visible behavior.
- Smoke gate: `just infra-smoke` (native pytest `-m smoke`, `--json-report`, build-once binary via `UNIMATRIX_BINARY`). Replaces raw `pytest -m smoke` (retirement row 14). Run LOCAL in Stage 3c and GH-RUN via `t1 / infra-smoke`.
- Suites in Stage 3c (local, `just infra-suite SUITES=...`): `protocol`, `tools` (lint fixes touch `mcp/cap_ceiling.rs` attribute + store test files; confirm no behavior change), `lifecycle` (store fmt hunks). Others not required.
- Negative proof drives infra-smoke through the shim (case a) and canary 16 drives it with a real source break: both validate the smoke gate detects failures, not only passes.
- Failure triage per USAGE-PROTOCOL: pre-existing -> GH issue + xfail (suites edit forbidden here; escalate to SM instead, because suites must stay byte-identical).

## Cross-component dependencies

C1 recipes underpin all. C4 `binary-verify` gates C6, C7, C8, C11 `contract`. C8 depends on C6 + C7 controls and the shim staging satisfying C4. C11 verdict depends on C2 job ids == registry. C12 Gate 3c depends on C11 `t1-evidence` and a real GH-RUN on HEAD.

## Stage 3c execution order

1. `just ci-pr` on clean HEAD (LOCAL, all Linux gates, NOT RUN LOCALLY list).
2. `just infra-suite SUITES="protocol tools lifecycle"`.
3. Push; wait for T1; `just t1-evidence` (HEAD).
4. Canaries 1-16; record; delete branches.
5. Wave timings (cold/warm build, rust-test, clippy, smoke, proof, total) recorded.
6. REPO/GATE3C checks: byte-identity list, `${{` grep, `NEGATIVE_PROOF` grep in `crates/`, AC-21 grep, cell comparison table.

## Open Questions

- **OQ-T1**: closed by ruling 7 (`infra-smoke.test.js`, 8 selftest files).
- **OQ-T2**: closed by ruling 6 (canary 15: `negative-proof` ERROR via positive control, `run=true`, `t1-verdict` red).
- **OQ-T3**: RTS R-01 s2 says `failed >= 1`; ADR-011/ARCH say `failed + error >= 1`. Plan asserts `failed+error >= 1` (binding ADR) and records R-31 s2 `failed >= 1` observation.
- **OQ-T4**: closed by ruling 8 (no extra canary; SELFTEST + canary 11).
