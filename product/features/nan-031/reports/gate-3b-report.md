# Gate 3b Report: nan-031

> Gate: 3b (Code Review)
> Date: 2026-12-24
> Result: PASS (after rework 1; first pass was REWORKABLE FAIL on report lines only)

## Rework 1 re-check

| Item | Status | Evidence |
|---|---|---|
| `Unimatrix entries consulted` line | **PASS** | present in all developer reports 3 to 11 |
| No code changed by the rework | PASS | `git status` shows only feature docs modified |
| W-1, `t1-main-status` part | Closed | ADR-006 is now #6112; ARCH 6 states the manifest proof, and it matches `t1-main-status.js` (contradiction is `incomplete`, failed download exit 2, full-run manifest not read) |
| W-1, `t1-evidence` full-run manifest requirement | Open, non-blocking | to be recorded in `DECISIONS.md` (pending; not there at re-check). Gate 3c should confirm the entry |
| W-2, 33 vs 42 | Closed | ARCH 7 says 42 |

W-3 to W-5 stand. Code checks were not re-run. The sections below are the first pass, unchanged.

## Summary (first pass)

| Check | Status | Notes |
|-------|--------|-------|
| Pseudocode fidelity | PASS | Deviations (a)-(e) judged acceptable |
| Architecture compliance | PASS | Two ADR/ARCH text drifts (W-1, W-2) |
| Interfaces | PASS | ARCH 11 signatures, exit codes, markers, record and registry shapes match |
| Test case alignment | PASS | Test-plan IDs present in tests; PD-04a..g covered under descriptive names, RR-01 via re-export |
| Risk coverage | PASS | Fixture-level coverage present; real-run evidence belongs to 3c |
| Build and stubs | PASS | Build, clippy, fmt clean; no TODO/todo!/unimplemented! in added lines |
| Size | PASS | `size-ratchet-gate` PASS; largest changed production file 522 code lines (`t1-jobs.yml`) |
| Security | PASS | File names escaped; no production Rust change; no secrets; `deny` WARN (licenses, advisories; no dependency change) |
| Process files (D-042) | PASS | Scripted check: all 23 added lines are brief text, each present once; diff holds nothing else |
| Knowledge stewardship | PASS | Every developer report has Queried and Stored entries |
| `Unimatrix entries consulted` line | **FAIL** | Missing in agent reports 4, 5 and 7 |

## Evidence run

| Command | Result |
|---|---|
| `just ci-selftest` | 359 pass, 0 fail |
| `cargo build --workspace` | clean |
| `just rust-clippy`, `rust-fmt`, `toolchain-guard` | PASS |
| `cargo test -p unimatrix-server` (three `pipeline_*`) | 26 pass |
| `just node-hook-client` | 33 files, 0 failed |
| `just node-audit-suites`, `node-size`, `node-zero-deps`, `node-test-count`, `one-method-guard` | PASS |
| `size-ratchet-gate` | PASS |
| Stand-in simulation (scratch clone, `main` substituted) | exactly five files changed; 359 pass unpruned and pruned (13,204 files) |

Not run here: `just rust-test`, `node-package`, `node-wiring-e2e`, `infra-smoke`, link smoke. No workflow has run.

## Judged choices

- **(a) Manifest agreement.** Accept. ADR-014 (#6103) lists job-based conditions for a full run; ARCH 5 defines "proven" (job list and `t1-gates.json` agree) for a skip. Requiring agreement on full runs and on skips that `t1-main-status` passes over only tightens: neither path can turn a fail into a pass. RR-06 and RR-07 ask for it. Cost: an expired or missing artifact gives exit 2.
- **(b) `t1-gh.js`, `main-pin.test.js`.** Accept. The simulation changed exactly `t1.yml`, `t1-macos.yml`, `change-base.sh`, `t1-runs.js`, `main-pin.test.js`. The brief's wording ("the test that pins them") still holds.
- **(c) `t1-macos-status` exit 3.** Accept. ARCH 2 row 4 is the only exit 3 row; a non-code run whose job ran is row 9 (missing, exit 1). The pseudocode test was looser.
- **(d) nextest override.** Does not weaken the quarantine rule. The override sets only `success-output`; it has no `test-group`, so `quarantine.js` emits nothing for it and the `-E` filterset is unchanged. The new assertion is stronger than "no overrides" was for the dangerous cases: it allows one header and exactly two lines, so `retries`, `slow-timeout`, a serial group or a second override fails. See W-3.
- **(e) C10.** Accept. `reach_loop` is generic as specified; the declarative `Topology` replaces only the build closure. `ACTIVE_K = 12` matches the existing test; the pseudocode table is wrong. Tests and rate checks share the `*_K` constants and fixture points; `EF_SEARCH` = 32 matches `search.rs`.
- **(f) 33 vs 42.** Documentation drift. `origin/main` has 33 sites; C9 added 9, all in the same UDS-only suite. The set of permitted losses is unchanged. ARCH 7 and SM-20 should say 42.

## Detailed finding

### `Unimatrix entries consulted` line
**Status**: FAIL
**Evidence**: `nan-031-agent-4-platform-declaration-report.md`, `-agent-5-uds-test-clock-report.md` and `-agent-7-state-test-carry-in-report.md` have no such line (nor an `unavailable` line). Their `Queried:` entries show Unimatrix was used.
**Fix**: add the line to each. Re-check is a grep; no code is re-reviewed.

## Rework Required

| Issue | Which Agent | What to Fix |
|-------|-------------|-------------|
| Missing consulted line | uni-js-dev (agents 4, 5, 7) | Add `Unimatrix entries consulted: #...` to the three reports |

## Warnings (non-blocking)

| ID | Warning | Owner |
|---|---|---|
| W-1 | ADR-014 (#6103) and ARCH 5/6 do not describe the manifest requirement of (a) | uni-architect |
| W-2 | ARCH 7 and SM-20 say 33 `transport-uds` cases; 42 | uni-architect, tester |
| W-3 | A renamed `loss_rate_*` test would silently stop printing counts: non-serial overrides are not checked for matches | tester |
| W-4 | `run-hook-client.test.js` and `suite-modes.test.js` are not in the `test-counts.json` baseline | rust/js dev |
| W-5 | Full-run and skip evidence fixtures are still synthetic (planned: replace in 3c) | tester |

## For Gate 3c

- **20 ms `parity-layer2-uds` latency.** Not attributable to the change on current evidence. The AC-05 block does not use the held clock (only the other describe blocks do), and `--only` keeps the same file concurrency. It passed 3 of 3 here at load 2 to 8 (p95 sync 0.39, 2.58, 15.68 ms; fnf under 0.6 ms), against an older release daemon binary; no server source changed. Agent 9 saw failures on both HEAD and the committed version at load 40 to 60. Check: the T1 `parity-layer2` job is green on HEAD; record its p95 values. If red, run base and HEAD on the same runner class before classifying; do not raise the limit.
- Run what was not run here (above). Confirm the Node 20 `ci-selftest` in T1 (local runs were Node 18).
- Real runs: feature-branch runs, canaries, stand-in steps, pruned-tree counts, Windows `taskkill` and prune, `uds-clock` preload on Node 18 to 24.
- Replace both synthetic fixtures; paste WG-10 and MW-26 (D-046).
