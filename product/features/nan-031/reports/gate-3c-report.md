# Gate 3c Report: nan-031

> Gate: 3c (Final Risk-Based Validation)
> Date: 2026-12-24
> HEAD: 8453fc05a76c6602a1fde9c2d5d6eb334fbc0276
> Result: REWORKABLE FAIL (one report-lines item; no code, test or evidence gap)

## Summary

| Check | Status | Notes |
|---|---|---|
| Behavioral outcomes (E1-E13) | PASS | E4 (fork) unproven, as the strategy allows ("or recorded as unproven") |
| Risk mitigation proof (R-01 to R-25) | PASS | Every risk has evidence; limits listed below, not counted as passes |
| Coverage vs strategy | WARN | R-18 scenario 5 and R-22 scenario 3 not run; R-16 name list not attached |
| Specification / ACs (AC-01 to AC-23) | PASS | Stated proofs present; limits stand |
| CI evidence | PASS | `just ci-pr` and `just t1-evidence` pass on HEAD |
| Integration tests | PASS | `infra-smoke` 37/37; none deleted, no xfail added |
| Architecture compliance | PASS | Registry cells match the run; concurrency and name pin as designed |
| Knowledge stewardship | **FAIL** | No Stage 3c tester agent report exists |

## CI evidence (run by this gate)

`just ci-pr` on 8453fc05: exit 0, 28 gates, 25 PASS, 3 WARN (`size-ratchet`, `deny-advisories`, `deny-licenses`; warn-only). `negative-proof PASS a b1 b2 detected`. `py-deps` in a scratch venv. `dirty=true` is from untracked `product/features/1079/` only. Linux, Node 18 only.

`just t1-evidence` on 8453fc05: exit 0, run 51598662483 attempt 1, 36 jobs success, 13.8 min, cache warm.

```
CI machinery changed (47 files): .github/actions/t1-provision/action.yml, .github/workflows/t1-jobs.yml, .github/workflows/t1-macos.yml, .github/workflows/t1-pr.yml, .github/workflows/t1.yml, justfile, scripts/ci/change-base.sh, scripts/ci/ci-machinery.sh, scripts/ci/ci-pr.sh, scripts/ci/gate-lib.js, scripts/ci/gate-lib.sh, scripts/ci/negative-proof-scope.sh, scripts/ci/nextest.toml, scripts/ci/noncode-paths.txt, scripts/ci/noncode-prune.sh, scripts/ci/one-method-guard.js, scripts/ci/rust-size-baseline.json, scripts/ci/t1-evidence.js, scripts/ci/t1-gh.js, scripts/ci/t1-macos-leg.sh, ...
T1-GATE t1-evidence PASS run=51598662483 attempt=1 sha=8453fc05a76c6602a1fde9c2d5d6eb334fbc0276 ci_machinery=changed
```

macOS (not part of T1, not a pass, not waited for):

```
T1-GATE t1-macos-status FAIL pending run=51598662350 sha=8453fc05a76c6602a1fde9c2d5d6eb334fbc0276
```

## One-time checks

- Cell listing: nan-031 SCOPE has no rows 1-10 table; compared with the nan-025 SCOPE inventory and `t1-registry.json`. Rows 1, 4, 5, 7, 8, 10 present and gating; rows 2, 3, 6 keep all Linux and Windows cells; row 9 report-only. macOS cells moved to `t1-macos.yml`, non-gating (D-004, D-015, D-016).
- `${{` in `run:`: 0 in `t1*.yml` and `t1-provision/action.yml` (the report's script did not scan the action; scanned here).
- `release.yml` identical to `origin/main`; no `.github/scripts` or infra-001 script changed.
- AC-18 output (WG-10, MW-26) is pasted in RISK-COVERAGE-REPORT.

## Verification of claims

- 29 cited run IDs checked with `gh run view`: branch, SHA and conclusion match the evidence.
- PR #1100 draft, closed, unmerged; no `canary/*` branch on the remote; all four name sites say `main`; #1051 closed.
- DD-9: only `scope-skip-run.json` differs under `scripts/ci`, `.github`, `justfile` since `ef8b15f3`.
- R-16: 16 `pipeline_e2e` tests before; none lost, 10 added.
- AC-14: Windows job log shows image `20261213.340.1`.
- AC-17: repetition table present in agent-6 report (7,000 runs, 0 failures; developer-run, not repeated).
- Process files: the shared rule and CI machinery lines are present. AC-23 call-out not judged here (brief, Delivery Instructions 4).
- Gate 3b W-1 open item is recorded as D-049.

## Detailed findings

### Knowledge stewardship
**Status**: FAIL
**Evidence**: `agents/` has no Stage 3c `uni-tester` report. `testing/RISK-COVERAGE-REPORT.md` and `canary-evidence.md` contain no `Knowledge Stewardship` block and no `Unimatrix entries consulted` line. No GH #1080 comment holds one.
**Fix**: `uni-tester` writes its agent report under `agents/` with `## Knowledge Stewardship` (`Queried:`, `Stored:` or reason) and `Unimatrix entries consulted:` (or `unavailable`). Record what was actually done. Re-check is a read of that file; no code re-review. A new commit needs its own T1 run before `t1-evidence` is cited for it.
If the tester's return already carried these lines, the gate could not see it; filing it closes the item.

### Coverage (WARN)
- R-18 scenario 5 (hang in `e2e-cert`/`latency-report`, step limit ends it) not exercised. The stated coverage requirement (one hang, hang in every version) is met.
- R-22 scenario 3 marked (R); fixture only (MW-13).
- R-16 requires the name comparison attached; only the summary is (verified above).
- UC-07 assertion messages not added to the exposed test bodies (agent-5 report); not in the coverage report.
- W-3, W-4 (Gate 3b) still open.

### AC-12
Cited warm run 51502558225 13.0 min; HEAD 13.8 min. Warm run 51575699350 took 17.7 min under runner contention. The stated proof is met; the 15 min budget does not hold with overlapping runs.

## Accepted residuals (brief), cited by ID
#1098/D-025; D-027/#1068; #1099/D-009; D-033; D-035/#1065; ADR-009; D-015, D-019; SR-07; #6049; ADR-003.

## Limits against human-decided register entries

Only `Decided-by = human` counts. "Method only" means the entry permits fixtures as proof but does not name the gap; it is listed as unmapped.

| # | Item | Human entry | Note |
|---|---|---|---|
| 1 | Fork scope-skip (D-047 path) | D-047 | "Unproven until a real fork PR" |
| 2 | Fork PR in general (E4: same outcomes as E1-E3) | **none** | D-047 covers only the `t1-evidence` skip path |
| 3 | Literal `main` in a live push run | D-040, D-041 | observations needing code on `main` |
| 4 | Real docs-only PR merge | D-040, D-041 | same |
| 5 | Real `main` green (reads red today) | D-040, D-041 | same |
| 6 | Git errors, no `origin/main`, no merge-base, non-ancestor `before`, bad allowlist: fixtures only | **none** (D-040 method only) | |
| 7 | Untested code then docs on `main`: fixture only | **none** (D-040 method only) | |
| 8 | Code HEAD citing a skip: fixture only | **none** (D-040 method only) | |
| 9 | macOS step-limit kill of a hung `e2e-cert`, `latency-report` or leg (R-18 partial) | **none** | D-046 covers the arithmetic proof and later timeout removal, not this |
| 10 | Superseded-while-queued job not observed; record cannot separate it from unassigned | **none** | D-019 asks for tracking only |
| 11 | MW-13 re-run: fixture only | **none** | |
| 12 | Seed-loss rise under about 2% | **none** | D-036 asks to detect "well above" ~0.7%; names no 2% |
| 13 | Loss outside the vector index | **none** | |
| 14 | AC-12: 17.7 min warm run under contention | **none** | D-026 covers cold vs warm only; D-006 says 15 min |
| 15 | Unlisted local primitive not found by the audit (SM-07) | **none** | ADR-005 only |
| 16 | W-3 renamed `loss_rate_*` test stops printing its count | **none** | |
| 17 | W-4 two test files missing from `test-counts.json` | **none** | |
| 18 | CAN-1 to CAN-5 ran before fix `86f67446`, not repeated | **none** | reason given in canary-evidence |
| 19 | Later removal of a timeout or step limit not caught | D-046 | |
| 20 | PR rewriting classifier or workflow can self-green | D-033 | |
| 21 | macOS may rarely get a runner | D-015 | |

Uni-zero-only, not counted: D-009 (the `hnsw_rs` root cause deferred to #1099), D-028 (non-code macOS wording).
Unmapped: 2, 6-18. None breaks an AC's stated proof or the strategy's required coverage.

## Rework Required

| Issue | Which Agent | What to Fix |
|---|---|---|
| No Stage 3c tester agent report | uni-tester | File it with the stewardship block and consulted line |

## Knowledge Stewardship
- Queried: `context_briefing`; `context_get` 6113, 6115, 6105, 6101, 6094, 6086, 6112, 2758.
- Stored: nothing novel to store -- the missing-report-lines failure is this feature's only so far.
