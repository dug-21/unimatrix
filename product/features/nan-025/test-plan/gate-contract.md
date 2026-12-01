# C11 Gate result contract, verdict, slots, selftest, one-method-guard — Test Plan

ADR-010 #6015, ADR-014 #6018, D-024. Risks: R-04, R-05, R-11, R-29, R-06. ACs: AC-17, AC-20 (selftest), AC-23. UOs: UO-12, UO-14.

## SELFTEST — `verdict.test.js` (spawn `t1-verdict.js` with `T1_NEEDS` + fixture registry)
| Case | Expect |
|---|---|
| V-1 all gating+warn jobs `success` | exit 0; `t1-gates.json` lists each `{name,result,mode}`, `sha`, `run_id`, `event` |
| V-2 one `failure` | exit 1, names job |
| V-3 one `cancelled` | exit 1 |
| V-4 one `skipped` (build failed) | exit 1, names skipped jobs |
| V-5 needs has extra key not in registry | exit 2 |
| V-6 needs missing a gating job | exit 2 |
| V-7 needs includes report-only `latency` | exit 2 |
| V-8 `T1_NEEDS` unset / invalid JSON | exit 2 |
| V-9 registry malformed | exit 2 |
| V-10 warn-mode job `success` with WARN marker | exit 0 |

## SELFTEST — `evidence.test.js` (fixture `test/fixtures/gh-run-view-jobs.json` captured from a real T1 run, run ID recorded; `gh` stubbed)
| Case | Expect |
|---|---|
| E-1 real fixture | every registry cell maps to exactly one job; exit 0 |
| E-2 newest run failed, older passed, same SHA | blocker (non-zero) |
| E-3 re-run attempt 2 green over attempt 1 red | accept attempt 2, counted once |
| E-4 newest `in_progress` | blocker |
| E-5 missing cell (drop macOS node 24) | blocker naming cell |
| E-6 unmapped `t1 / foo` job | blocker |
| E-7 latency `failure` (report-only) | not blocking |
| E-8 gating cell `cancelled` | blocker |
| E-9 no run for SHA | blocker "no run on HEAD" |
| E-10 two runs same SHA (dispatch + push) | newest completed selected or named blocker; never silent pick |

## SELFTEST — `guard.test.js` (temp tree mirroring scope)
Must hit: `cargo test --workspace`, `cargo  test --workspace`, `cargo test --lib`, `cargo clippy --workspace`, `pytest -m smoke`, `pytest -m "smoke"`, `python3 -m pytest suites/ -m smoke`, `PYTEST_ARGS="-m smoke"`, `cargo audit`; each in `.md` prose and in `.yml`; one in `CLAUDE.md`, one in `.claude/skills/uni-release/SKILL.md`.
Must not hit: `cargo test -p unimatrix-store`, `just rust-test`, any form inside `justfile` or `scripts/ci/`, any form in `.claude/agents/ndp/`, `implementation-protocol.md`, `swarm-protocol.md` (D-022 out of scope). No allow-marker syntax suppresses a hit.

## LOCAL
| ID | Assert |
|---|---|
| GC-1 | `just one-method-guard` on HEAD exit 0 |
| GC-2 (UO-14) | append `cargo test --workspace` to `.claude/rules/rust-workspace.md` prose -> non-zero naming file:line; revert |
| GC-3 | `just ci-selftest` exit 0, runs all 8 files incl. `infra-smoke.test.js` (explicit glob) |
| GC-4 | `just contract` prints `T1-GATE contract PASS 0 contract checks registered` after `binary-verify`; exit 0; no TODO |
| GC-5 | every gate script last stdout line matches `^T1-GATE \S+ (PASS|WARN|FAIL|ERROR)` (grep logs from `ci-pr`) |

## GH-RUN
`t1 / ci-selftest` green incl. `one-method-guard PASS`; `t1 / contract` green with binary-verify PASS; `t1-gates` artifact lists every gate result + mode matching registry modes (AC-02 partial).

## CANARY #9
Change only `contract` recipe body to a failing check -> `t1 / contract` failure, `t1-verdict` failure; diff touches justfile only (UO-12).
