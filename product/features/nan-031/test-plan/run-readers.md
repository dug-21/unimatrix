# C4 run-readers — Test Plan

Covers R-01, R-04, R-06, R-07, R-17, R-20; AC-05, 21, 23. Files: `t1-runs.js`, `t1-evidence.js`, `t1-main-status.js`, `t1-range.sh`, `ci-machinery.sh`, and the six process files.
Tests: `evidence.test.js` (extended), `main-status.test.js`, `machinery.test.js`. Whole commands run with the shared stub `gh`; those needing a chosen HEAD run a copy of `scripts/ci` inside a fixture repository.

## t1-evidence

| ID | Case | Expected |
|---|---|---|
| RR-01 | E-1 to E-10 and the rest | Pass through the re-export of `select` and `classifyJobs`. E-5's macOS cell becomes a Windows cell |
| RR-02 | Proven skip, local non-code, same base | exit 3, `SCOPE-SKIP run= attempt= sha= base= reason=` |
| RR-03 | Proven skip, local code | exit 1, deciding paths named |
| RR-04 | Proven skip, different base | exit 1, both bases, `git fetch origin main` |
| RR-05 | Proven skip, `push` to the main branch | exit 1, names `just t1-main-status` |
| RR-06 | Jobs say skip, manifest says full; and the reverse | exit 1 |
| RR-07 | Manifest missing, expired, malformed, version 1 or other run ID, on any run; `sha` other than HEAD on a run whose event is **not** `pull_request` | exit 1 or 2, never 0 or 3 |
| RR-07a | Fork skip (D-047): GitHub reports event `pull_request` and head SHA = HEAD; manifest `event` is `pull_request`, `sha` is another 40-hex SHA (the merge commit), same `run_id`; local non-code, same base | exit 3 `SCOPE-SKIP` |
| RR-07b | RR-07a with one condition broken at a time: manifest `event` is `push` or absent; `sha` empty, 39 characters, non-hex or with a trailing newline; other `run_id`; run listed under another head SHA; local result code; different base; manifest and job list disagree | exit 1 or 2 each, never 0 or 3 |
| RR-07c | `T1_EVIDENCE_FORK=1`, but the selected run's event is `push` and the manifest SHA differs from HEAD | exit 1 or 2: the exception follows the run's event, not the variable |
| RR-08 | Non-code run in which `latency` ran | exit 1. `latency` failing on a full run: exit 0 |
| RR-09 | Skipped matrix jobs with unexpanded names | mapped by job ID; output has no "unmapped" or "missing cell" noise |
| RR-10 | One gate `success` among skips; scope failed with all skipped; verdict not success | exit 1 |
| RR-11 | Skip run plus a newer full run on the same HEAD, in progress and completed; and the reverse order | documented selection: running blocks; else the newest |
| RR-12 | `gh` missing, unauthenticated, rate-limited, bad JSON | exit 2 |
| RR-13 | macOS lookup errors, hangs, or returns failed or missing | exit code and marker identical to a run without it; line reads UNKNOWN on error; a hang is bounded (assert wall time) |
| RR-14 | Duration and cache line | minutes, `warm`, `cold` or `unknown`, limit; 16 minutes does not change the exit code |
| RR-15 | More than 30 jobs: 130 jobs with the only failure last, and a missing cell found only on a later page (stub `gh` serves pages and fails without `--paginate`) | exit 1 naming that job; all green: exit 0 |
| RR-16 | HEAD's run is not among the newest 100 listed | exit 1 "no T1 run on HEAD", never a pass |

`runKind`: table of `full`, `scope-skip`, `incomplete`, including a pre-gate run without `scope` (judged by its gating and warn jobs).

RR-02 uses the skip fixture. It is synthetic until STEP 3a, then captured. The test rewrites only SHA, run ID and base on a copy, reading the originals from the fixture itself. REV at Gate 3c: `synthetic` is gone from it, and any other hand-written fixture carries the label.

## CI machinery line (AC-23)

- RR-30: `ci-machinery.sh` in git fixtures: one add under each of `.github/`, `scripts/ci/` and `justfile`; an edit; a deletion; renames out of and into `scripts/ci/`: `changed`, with file names (both sides of a rename where covered).
- RR-31: `scripts/other.sh`, `docs/justfile`, `sub/.github/x`: `unchanged`.
- RR-32: no `origin/<main>`, git error, HEAD on or behind the main branch: `unknown`, reason given, exit 0.
- RR-33: `machineryLine`: exact text for the three states; `unknown` contains `treat as changed`.
- RR-34: 20 files: all listed. 21: 20 names and total 21.
- RR-35: names with newline + `T1-GATE t1-evidence PASS`, `::`, ANSI: one physical line through `escName`, no forged marker.
- RR-36: whole command on pass, fail, skip, running no run on HEAD, and `gh` unauthenticated (exit 2): exactly **one** line starting `CI machinery`, printed before run output. The PASS marker carries `ci_machinery=<state>`.
- RR-37: same `gh` data with and without a machinery change, for pass, fail and no-run: identical exit codes. For the skip case use `unknown` against `unchanged` at function level, because a machinery change is always code.
- RR-38 (REV): the path list is read from `ALWAYS_CODE`, not repeated.

## t1-main-status

Fixture: a bare "remote" and a clone, so the fetch is real. Each case asserts exit, state word, run ID and SHA.

| ID | Runs, newest first | Expected |
|---|---|---|
| RR-40 | Full green on the tip | 0, `newer_skipped=0` |
| RR-41 | One, then three skips over a green full run; only docs in between | 0, `newer_skipped` counted |
| RR-42 | One, then three skips over a red full run | 1 `failed`, red run and SHA named |
| RR-43 | Green Z, code commit A with no run, docs commit B skipped | 1 `untested-code`, commit A and its paths named |
| RR-44 | Code commit A and its revert, no runs, then a docs skip | 0 (empty comparison of code) |
| RR-45 | `noncode-paths.txt` changed between Z and the tip | 1 `untested-code` |
| RR-46 | Non-code run with `latency` run; green run with a gating job skipped; green run with a warn job missing | 1 `incomplete` each |
| RR-47 | Newest full run queued, in progress, cancelled, failed, timed out, with an older green one | 1 with its state; the older run is never used |
| RR-48 | No runs; only skips in the window, with a full run beyond the newest 100 | 1 `none` |
| RR-49 | Tip has no run | 1 `no-run-on-tip` |
| RR-50 | Run SHA not an ancestor of the tip (force-push) | 1 `not-ancestor` |
| RR-51 | `git fetch` fails while the stale local ref would read green | **2** |
| RR-52 | Two states together | 1, first in this order: the run's own state (`running`, `cancelled`, `failed`, `incomplete`), `not-ancestor`, `no-run-on-tip`, `untested-code`. Cases: `failed` + no run on tip: `failed`; `incomplete` + untested code: `incomplete`; no run on tip + untested code: `no-run-on-tip` |
| RR-53 | Re-run of an older run; dispatch on main; runs of other branches in the list | documented order; other branches ignored |
| RR-54 | Skip whose manifest contradicts the job list | not passed over; not green |
| RR-55 | `gh` failure or bad JSON | 2 |

- RR-56: `t1-range.sh <from> <to>` prints NUL-separated records: `code=true` or `code=false`, then the deciding paths **raw**. A path with a newline comes back as one record. It uses the **tip's** allowlist. Missing or invalid tip allowlist: exit 0, `code=true`. Bad or unknown SHA, or a git error: exit 2. Empty range: exit 0, `code=false`.
- RR-56a: `t1-main-status` prints those paths through `escName`: with a changed file named newline + `T1-GATE t1-main-status PASS`, the result is `untested-code`, exit 1, and no line starts with a forged marker. Exit 2 from `t1-range.sh` gives exit 2.
- RR-57: RR-43 is proven by fixture only. The report says so. The fork path (RR-07a to RR-07c) is also fixture-only and stays **unproven** until a real fork PR (E4).

Real: FB-5, FB-6, STEP 1, 3a, 5, 6.

## Consumers (FR-21) — CHK and REV

- RR-60: for each of the six files, the shared-rule paragraph appears exactly once, and each replacement line from the brief is present verbatim (`grep -F -c`). The old text is gone. Not a selftest: the files are pruned in CI.
- RR-61: `uni-zero-delivery/SKILL.md` has both CI machinery lines. Lines `SKILL.md:42`, `uni-validator.md:149` and `uni-tester.md:158` (pre-edit numbers) are unchanged in the diff (D-040).
- RR-62: a fresh search of tracked files outside `product/features`, `product/research` and `docs/research` for `t1-evidence`, `gh pr checks` and `macOS` finds no consumer missing from ARCHITECTURE section 5.
- RR-63: `just one-method-guard` passes on the edited files.
