# C5 macos-workflow — Test Plan

Covers R-08, R-18, R-22; AC-15, 18, 22. Files: `t1-macos.yml`, `t1-macos.js`, `t1-macos-leg.sh`. Tests: `scripts/ci/test/macos.test.js`.

## Outcome table (`macosOutcome`, first match wins)

Assert outcome, detail, reporter exit and reader exit for each.

| ID | Input | Expected |
|---|---|---|
| MW-01 | Scope failed, cancelled, or `code` absent or unknown; any job state | missing, red |
| MW-02 | Non-code, job skipped | `missing (not required: non-code change)`, green; reader exit 3 `SCOPE-SKIP`, `outcome=missing` |
| MW-03 | Code; job cancelled (unassigned), no legs | missing, red |
| MW-04 | Code; cancelled after one leg failed | **missing**, failed leg listed (row 5 before 6) |
| MW-05 | Code; cancelled with every leg success | **missing**, never passed (row 5 before 8) |
| MW-06 | Code; finished; one leg failed, one empty | **failed**, both listed (row 6 before 7) |
| MW-07 | Code; finished; no failure, one leg empty or `not-run` | missing, empty leg listed |
| MW-08 | Code; job success, every leg success | passed; reader exit 0 |
| MW-09 | Catch-all: non-code but the job ran; job `failure` with all legs success; unknown leg value; unknown job result; legs object missing | missing, red |

Property: over the full product of scope × job result × leg values, `passed` appears for exactly one input shape.

## Record (FR-31, for #1068)

- MW-10: every record has `version, macos_run_id, attempt, sha, event, ref, finished_at, scope, outcome, reason, legs[]` with only the documented values. Legs cover every registry `macos` cell and suite, including Node 22 latency.
- MW-11: on a code change with the job cancelled or skipped, `reason` **starts with** `cancelled before provisioning` when `started` is empty, and `cancelled after start` otherwise. Failed legs follow. An unassigned and a superseded job give the same record: a documented limit (R-22, ARCHITECTURE section 2). A case with identical inputs for both asserts it.
- MW-11a (REV): the #1068 post states the limit and the rule for nan-029: a cancelled job counts as superseded if another `t1-macos` run with the same `ref` was created after this run and before its `finished_at`; `main` runs are never superseded.
- MW-11b: `sha` is the **head** commit. With a fork `pull_request` event whose `GITHUB_SHA` is a merge commit, the record holds the head SHA, and `t1-macos-status <head>` finds it.
- MW-12: a sample completion rate computed from fixture records alone leaves out `non-code` ones. With run list data added, the MW-11a rule also leaves out a superseded run and keeps an unassigned one.
- MW-13 (R): a re-run replaces the artifact and raises `attempt`.
- MW-14: hostile `ref` or reason text is escaped (`escName`) in summary and marker.

## Reader (`just t1-macos-status [sha]`)

- MW-15: no run: 1 `missing`. Finished, no record or malformed record: 1 `missing`. Record for another SHA, run or attempt, or `passed` with an expected leg not success: not used, `missing`. Argument not 40 hex: 2. Running: 1 `pending`. Passed 0; failed 1. `gh` failure or unauthenticated: 2.
- MW-16: a same-repo `pull_request` run with all jobs skipped is ignored, and used only with `T1_EVIDENCE_FORK=1`. Push and dispatch runs on one SHA: selection stable and documented. Default SHA is HEAD.
- MW-17: two runs on the main branch for different SHAs, one unassigned and one passed: each SHA reads its own record, and neither changes the other's.

## Leg script (`t1-macos-leg.sh`, bash 3.2, stub `just`/`node` on PATH)

- MW-20: suites run in order: `node-hook-client`, `node-package`, and on 20 and 24 `e2e-cert` + `node-wiring-e2e`. Outcomes go to `$GITHUB_OUTPUT` as each ends.
- MW-20a: `e2e-cert` fails inside a leg: `node-wiring-e2e` is `not-run`, not `failure`; earlier outcomes stay; exit 2.
- MW-21: first suite fails: the others still run, exit 1, outcomes `failure`, `success`, ….
- MW-22: `node --version` major differs from the argument: exit 2, no outcome written as success. Missing or invalid argument: exit 2.
- MW-23: sets `T1_DEADLINE_EPOCH_MS` to 270 s ahead (stub records it; tolerance 5 s).
- MW-24: killed in the second suite: the first keeps its outcome, the rest are empty, and `macosOutcome` reads the empty ones as not run.
- MW-25: every version hangs (short deadline through a script copy): each of the four legs ends itself, has its own result, and none is `success`.
- MW-26 (CHK): step limits in `t1-macos.yml` add up to 28, at most the job's 30, with `e2e-cert` 1 min and `latency-report` 2 min as separate steps. One-time command, output pasted into RISK-COVERAGE-REPORT.md (D-046). Each leg runs with `!cancelled()` and only after its own provision step succeeded.

Runner-side deadline behaviour is RN-07 to RN-09 in suite-modes-runner.

## A hang outside the Node runner (R-18, scenario 5)

**Proven locally**
- A leg that is killed keeps the outcomes already written; the rest are empty and read as not run (MW-24).
- The limits add up to no more than the job limit (MW-26).
- MW-27: `e2e-cert` and `latency-report` on Node 22 are steps of their own. Their result arrives as `steps.lat22.outcome`: `failure` maps to a failed leg; `skipped` (certificate step failed) and `cancelled` map to not run. None reads as passed.

**Not provable locally, reported as a limit in RISK-COVERAGE-REPORT.md, never as passed**
- GitHub's step limit really ends a hung `e2e-cert`, `latency-report` or leg step.
- Outputs written by a step that then times out reach the job outputs.
- The job goes on to the next Node version after such a timeout.

These stay unproven unless an arm64 runner is assigned **and** a step really times out. If that happens, cite the run. A failure of any of them costs macOS coverage only; T1 is not affected.

## Real

- CAN-6: isolation while **never assigned**, then cancelled. Reading configuration does not count.
- STEP 3b: non-code record. STEP 6: macOS runs of B and C finish uncancelled.
- A failed macOS job is a fixture (MW-06, RR-13), plus a real one if a runner is assigned.
- If assigned: per-leg seconds against 270, provisioning against 60, executed-file list without `local` files.
- REV: record format posted to #1068, with MW-11a. No macOS upload of `latency.json` (D-045); its table appears in the step log and run summary, and Linux and Windows keep the upload.
