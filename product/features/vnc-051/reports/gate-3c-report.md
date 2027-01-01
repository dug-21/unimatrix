# Gate 3c Report: vnc-051

> Gate: 3c (Risk Validation)
> Date: 2027-01-01
> HEAD: b1b64d0220cf9b545786e7af1605323ad8de52b2. Gate checks ran on e9a9587a; later commits change only files under `product/features/vnc-051/`. Last code change: a1c8f0b4
> Result: PASS

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| 1. Behavioral outcomes (scope lens) | PASS | All 10 rows have a passing test through the binary or image |
| 2. Risk mitigation | PASS | R-01..R-21 each have passing tests |
| 3. Coverage vs strategy | WARN | R-16.3 partial (D-111); two "failed to open" messages untested with a hostile name (D-134) |
| 4. Specification (FR-01..FR-40, AC-01..AC-51) | PASS | Every AC has evidence in the coverage report; `ACCEPTANCE-MAP.md` shows 51 PASS (D-139 included) |
| 5. CI evidence | PASS | `t1-evidence` PASS on b1b64d02; `ci-pr` exit 0 on a1c8f0b4, cited |
| 6. Integration tests | PASS | 57/57 smoke; 156 passed, 7 xfailed, 1 xpassed |
| 7. Architecture and ADRs | PASS | ADR-INDEX rows 6521, 6555, 6543, 6526, 6556, 6536, 6529 match D-129 |
| 8. Security findings | PASS | 1-8 fixed or accepted, 9 deferred (#1248). r5 re-reviewed D-138: low, no findings |
| 9. Knowledge stewardship | PASS | Tester report has Queried and Stored entries |

## CI evidence

### HEAD b1b64d02 (reported by the delivery leader, not rerun by this gate)
- `t1-evidence` PASS: run=53182607471, confirmed_by=53190866227. `gh` shows run 53190866227 on b1b64d02 succeeded.
- macOS: run 53190866194 on b1b64d02 was cancelled before provisioning, so it has no result. The last macOS PASS is run 53189422038 on e9a9587a, with the same code.

### `just t1-evidence` on e9a9587a (run by this gate, exit 0)
```
CI machinery changed (6 files): .github/actions/t1-provision/action.yml, .github/workflows/release.yml, justfile, scripts/ci/quarantine.json, scripts/ci/rust-test.sh, scripts/ci/test/quarantine.test.js
run 53189422086 on HEAD ran no gate; the evidence is run 53182607471 attempt 1 sha=a1c8f0b4d7615d50f949a7b0d4c9eadfa7876a84
T1-GATE t1-evidence PASS run=53182607471 attempt=1 sha=a1c8f0b4d7615d50f949a7b0d4c9eadfa7876a84 head=e9a9587a4dbe73e57c080bc7277ffe1c0449ab1f confirmed_by=53189422086 ci_machinery=changed
```
All gating cells succeeded (Linux x86_64, arm64, Windows, `t1-verdict`); `deny` and `size-ratchet` (warn) and three `latency` cells (report-only) succeeded.

### `just t1-macos-status` on e9a9587a (not part of T1)
`T1-GATE t1-macos-status PASS run=53189422038 attempt=1 sha=e9a9587a4dbe73e57c080bc7277ffe1c0449ab1f`

The coverage report's `FAIL missing` line was about cancelled run 53182607395. This gate corrected that section.

### Tester runs on a1c8f0b4 (not rerun)
Checked against the tester's `run.sh`, `run.log`, `rust-test.log` and `node-package.log` in the session scratchpad.

| Run | Result |
|---|---|
| `just ci-pr`, `codex` off `PATH` (D-119, #1158) | exit 0, `dirty=false`; WARN only `size-ratchet` (11), `deny-advisories` (21), `deny-licenses` (6) |
| `just rust-test` | 7719 passed, 34 skipped, `quarantined=3` |
| `just infra-smoke` | 57 of 57 |
| `infra-suite lifecycle edge_cases volume` | 164 collected, 156 passed, 7 xfailed, 1 xpassed |
| `check-workspace-link-smoke.sh` | exit 0 |
| Negative control (D-086) | 38 passed, 0 failed |
| `just docker-smoke` (D-047, D-079), clean worktree | `ALL GATES PASSED`, `T1-GATE docker-smoke PASS`; x86_64 only |

### Checks by this gate
- `git diff a1c8f0b4..HEAD`: only files under `product/features/vnc-051/`.
- HEAD contains `origin/main` (ac711b71).
- `${{` inside `run:` in `t1*.yml` and `t1-provision/action.yml`: 0 hits.
- `just size-ratchet-gate`: PASS.
- No added `todo!()`, `unimplemented!()`, `TODO`, `FIXME` or `#[ignore]` under `crates/`.
- No T1 job added or removed (cells as listed by `t1-evidence`; `t1-provision` only gains a step).

## CI machinery changed (call out at merge)

| File | Change |
|---|---|
| `.github/actions/t1-provision/action.yml` | installs `strace` (D-088) |
| `.github/workflows/release.yml` | installs `strace` in both test jobs (D-099). **Unproven until a tag** |
| `justfile` | new `docker-smoke` recipe |
| `scripts/ci/rust-test.sh` | requires `strace` and passwordless sudo |
| `scripts/ci/test/quarantine.test.js` | stubs for the above |
| `scripts/ci/quarantine.json` | #833 reason text only (D-118); no entry added |

Not in the `t1-evidence` line but also changed: `.devcontainer/Dockerfile` (`strace`), and under `product/test/infra-001/scripts/` the posture smoke, `gate-credentials-lib.sh` and three new snapshot gate scripts (skipped in the nan-021 parity leg, D-109).

## Detailed Findings

### 1. Behavioral outcomes
| Scope entry point | Proof |
|---|---|
| Container snapshot, server running | image AC-01; CLI AC-03, AC-11 |
| `exec -u 0` | image AC-21, AC-38 |
| Repeated, parallel | `test_two_runs_give_two_snapshots`, `test_parallel_runs` |
| Interrupted | `test_sigkill_leaves_only_partial` |
| Without `--project-dir` | image AC-30; `test_home_variants` |
| Unknown, reserved, invalid slug | `test_unknown_slug_text` and refusals table |
| `--out` with `--slug`, or neither | `test_usage_errors_create_nothing` |
| `--out` local | `snapshot_slug_cli.rs` `test_out_*` |
| `eval run` on a snapshot | `test_snapshot_slug_round_trip_eval_run`, `..._after_index_warning` |
| Dangling own `vector`, any command | `test_dangling_vector_of_the_local_project` |

### 2 to 4. Risks, coverage, specification
- FR-40 and AC-51 match the D-138 code: U+034F, U+17B4-17B5 and U+180B-180F are in `is_deceptive`.
- D-139: FR-40 and AC-51 now also state the handling of non-UTF-8 SQLite error text (invalid bytes in octal, no crash, leftovers removed), citing existing tests. No code change.
- AC-26: `CHANGELOG.md` changed; the body of PR #1247 has `Closes #1245`, `Closes #1194`, `Closes #1204`, `Refs #1190`.
- Accepted gaps: D-035, D-111, D-117, D-124, D-125, D-128, D-132 (space runs), D-134.
- The green gates say nothing about `test_ac14_correlated_sweep_non_vacuous` (quarantined, #833) or the bridge stdin hang (#1126); both pre-existing (D-118).

### 8. Security
r4 reviewed 788ab854 and found nothing blocking. r5 (`agents/vnc-051-security-reviewer-r5-report.md`) reviewed a1c8f0b4 (D-138): low risk, non-blocking, no findings.

## Open items
1. `release.yml` `strace` step is unproven until a tag.
2. #1248: sqlx panic and over-read on non-UTF-8 SQLite error text in other commands (D-137).
3. `--dry-run` on the real cloud volume before the first ass-115 snapshot (delivery note 3).
4. `query_log` rows can be lost at an immediate graceful stop. Outside this feature; no issue filed. Should be filed.
5. The xpass `test_inferred_edge_count_unchanged_by_cosine_supports` has an xfail marker with no issue; older than this branch.

## Rework Required
None.

## Knowledge Stewardship
- Queried: context_briefing; context_get #6031.
- Stored: nothing novel to store -- the warnings are specific to this feature.
