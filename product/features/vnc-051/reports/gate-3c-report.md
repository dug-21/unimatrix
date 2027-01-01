# Gate 3c Report: vnc-051

> Gate: 3c (Risk Validation)
> Date: 2027-01-01
> HEAD: 8935bb85a6fe7a56b082ef74aa3216312ae8560e (pushed)
> Result: PASS

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| 1. Behavioral outcomes (scope lens) | PASS | All 10 rows have a passing test through the binary or image |
| 2. Risk mitigation | PASS | R-01..R-21 each have passing tests |
| 3. Coverage vs strategy | WARN | R-06.3 not tested end to end; R-16.3 partial (D-111) |
| 4. Specification | WARN | AC-26 partial: PR not open. All other ACs pass |
| 5. CI evidence | PASS | `ci-pr` exit 0 and `t1-evidence` exit 0, both run on HEAD |
| 6. Integration tests | PASS | Counts reported; nothing deleted, disabled or newly marked |
| 7. Architecture and ADRs | PASS | Matches ADR-001..006 and nan-007 ADR-001 as re-stored |
| 8. Knowledge stewardship | PASS | Tester reports (agents 13, 14) have Queried and Stored entries |

## CI evidence

### `just t1-evidence` (exit 0, HEAD 8935bb85)
```
CI machinery changed (6 files): .github/actions/t1-provision/action.yml, .github/workflows/release.yml, justfile, scripts/ci/quarantine.json, scripts/ci/rust-test.sh, scripts/ci/test/quarantine.test.js
run 53077186667 on HEAD ran no gate; the evidence is run 53070637864 attempt 1 sha=14887a6f0b6f969948937d5e9cdd1d23d6a03f55
T1-GATE t1-evidence PASS run=53070637864 attempt=1 sha=14887a6f0b6f969948937d5e9cdd1d23d6a03f55 head=8935bb85a6fe7a56b082ef74aa3216312ae8560e confirmed_by=53077186667 ci_machinery=changed
```
- Every listed cell succeeded: all gating cells (Linux x86_64, arm64, Windows, `t1-verdict`), `deny` and `size-ratchet` (warn), three `latency` cells (report-only).
- A first call returned `BLOCKER: T1 still running on HEAD (run 53077186667)`. That run then succeeded and the command was rerun.

### macOS (not part of T1)
`T1-GATE t1-macos-status PASS run=53077186622 attempt=1 sha=8935bb85a6fe7a56b082ef74aa3216312ae8560e`
Inside the `t1-evidence` output, printed earlier, the line read `FAIL pending` for the same run.

### `just ci-pr` (exit 0, HEAD 8935bb85, `dirty=false`)
- Run with `codex` removed from `PATH` (D-119, issue #1158): a scratchpad directory of symlinks to every entry of the nvm `bin` except `codex` replaced that `bin` for this command only. `which -a codex` printed nothing. Stdin was `/dev/null` (D-118). pytest came from a scratchpad virtual environment (`just py-deps`). Nothing installed was changed.
- All gates PASS, except WARN `size-ratchet` (11), `deny-advisories` (21), `deny-licenses` (6).
- `rust-test`: 7713 run, 7713 passed, 34 skipped, `quarantined=3`. `infra-smoke`: 57 of 57. `negative-proof`: PASS.
- `/tmp/archive` absent before and after (R-21).

### Image evidence (D-047, D-079) and negative control (D-086)
Cited from `testing/RISK-COVERAGE-REPORT.md`; not rerun by this gate.

| Evidence | Commit | Output |
|---|---|---|
| `just docker-smoke` | `14887a6f0b6f969948937d5e9cdd1d23d6a03f55` | `PASS snapshot gate`, `ALL GATES PASSED`, `T1-GATE docker-smoke PASS` |
| `release-gate-snapshot-slug-logic-test.sh` | `14887a6f0b6f969948937d5e9cdd1d23d6a03f55` | `38 passed, 0 failed`; each broken case ended non-zero |

`git log 14887a6f..HEAD` changes only `STALLS.md`, the tester report and the coverage report, so 14887a6f is the last code change. The smoke scripts were read: they cover AC-01, 10(d), 15, 21, 23, 30, 32, 38, 43 to 46. x86_64 only.

### One-time checks
- `${{` inside `run:` in `t1*.yml` and `t1-provision/action.yml`: 0 hits (YAML-parsed scan).
- Cell inventory: the feature adds and removes no T1 job. It adds one `strace` install step to `t1-provision` (D-088).
- `release.yml` differs from `origin/main` by design (D-099): `strace` install in both test jobs. That change runs only at a tag and is unproven.

## Detailed Findings

### 1. Behavioral outcomes
| Scope entry point | Proof |
|---|---|
| Container snapshot, server running | image AC-01; CLI AC-03, AC-11 |
| `exec -u 0` | image AC-21, AC-38 |
| Repeated, parallel | `test_two_runs_give_two_snapshots`, `test_parallel_runs` |
| Interrupted | `test_sigkill_leaves_only_partial` |
| Without `--project-dir` | image AC-30; `test_home_variants` |
| Unknown, reserved, invalid slug | refusals `test_unknown_slug_text` and table |
| `--out` with `--slug`, or neither | `test_usage_errors_create_nothing` |
| `--out` local | `snapshot_slug_cli.rs` `test_out_*` |
| `eval run` on a snapshot | `test_snapshot_slug_round_trip_eval_run`, `..._after_index_warning` (real server) |
| Dangling own `vector`, any command | `test_dangling_vector_of_the_local_project` runs `snapshot`, `export`, `health`, `serve` |

### 2 and 3. Risks and coverage
All test names in the coverage report exist in the sources, except `test_wire_codex_not_detected_yields_skipped_leg`, which is a JS test, not a pattern match of this search. Seven sampled names are in this run's `junit.xml`.

WARN:
- R-06.3: no end-to-end test that an existing `<out>-shm` survives a failure during the SQLite write. The mechanism (`undo` keeps older sidecars) and a failure before the write are tested.
- R-16.3: unset or empty `HOME` only as a dry run (accepted, D-111).
- D-035 link gaps, D-117 (SQLite deletes `<out>-journal`/`-wal`) are accepted.
- `test_ac14_correlated_sweep_non_vacuous` is quarantined (#833) and `bridge::tests` ran with closed stdin (#1126), so these green gates say nothing about either fault (D-118).

### 4. Specification
- AC-26: `CHANGELOG.md` done; the PR's `Closes #1245, #1194, #1204` and `Refs #1190` must be checked when it is opened.
- D-110, D-113 (free space for `--out`) and D-116 (no repair command behind a linked `HOME`) are in the spec, ADRs and tests.

### 6. Integration tests
- From the coverage report: smoke 57/57; `lifecycle edge_cases volume` 164 collected, 156 passed, 0 failed, 7 xfailed, 1 xpassed. This gate reran smoke only.
- The branch adds two tests to `test_lifecycle.py` and changes none. No new xfail or `#[ignore]`.
- The xpass `test_inferred_edge_count_unchanged_by_cosine_supports` has a marker with no issue; older than this branch (WARN).
- The removed unit test `test_failed_copy_says_what_to_delete` is listed in ARCHITECTURE.md (D-027). The `resolve_slug_store` tests moved to `projects/slug_store_tests.rs`.

### 7. Architecture
Module layout under `snapshot/` matches the register (D-097, D-105, D-107). Code review was Gate 3b plus its D-110 delta; this gate did not re-read every source file.

### Small items at the end of the coverage report
- Two test-plan texts differ from the tests: no coverage effect.
- `--dry-run` on the real cloud volume before the first ass-115 snapshot: still open (delivery note 3).
- `query_log` rows lost on an immediate graceful stop: outside this feature, no issue filed. Should be filed.

## Rework Required
None.

## Before merge
- Open the PR and check AC-26's closing words.
- Call out the CI machinery changes (D-088, D-093, D-099, D-109).

## Knowledge Stewardship
- Queried: context_briefing; context_get of the feature's ADRs.
- Stored: nothing novel to store -- the warnings are specific to this feature.
