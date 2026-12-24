# Gate 3c Report: nan-031

> Gate: 3c (Final Risk-Based Validation)
> Date: 2026-12-24
> HEAD: 6221204d8f4be92f8e56b3369341fe45b8e60070 (re-check 3, the extra pass allowed by D-064)
> Result: PASS. One action stays with the human (review 6497534084 edit history).

## Re-check 3 (D-064)

| Check | Status | Notes |
|---|---|---|
| S-1 public text | PASS (WARN) | PR #1101 body, review 6497534084, issue comment 8039457410 and all #1080 comments name S-1 only as "log output escaping of untrusted strings". No inline review comments. Earlier body revisions have no S-1 mention. D-065 accepts ARCHITECTURE.md:139 and #1102 |
| Register | PASS | D-064, D-065, D-066 are in DECISIONS.md and recorded here. D-066 note is on #1104 (comment 8039461572) |
| Changes since 4b598bce | PASS | Documents only: DECISIONS.md, this report, the re-check 2 agent report |
| T1 on HEAD | PASS | run 51624760978 attempt 1, 30 jobs success, 12.8 min (limit 15), cache warm |
| `just ci-pr` | PASS (cited) | From 4b598bce, not re-run: no code changed since |

**Human action (web UI):** delete the edit history of review 6497534084 on PR #1101. GitHub refused deletion (422 for a submitted review), so it was edited in place and the earlier text is still readable through "edited". Until then the D-064 removal is incomplete. The reposted comment 8039457410 has no edit history.

```
CI machinery changed (47 files): .github/actions/t1-provision/action.yml, .github/workflows/t1-jobs.yml, .github/workflows/t1-macos.yml, .github/workflows/t1-pr.yml, .github/workflows/t1.yml, justfile, scripts/ci/change-base.sh, scripts/ci/ci-machinery.sh, scripts/ci/ci-pr.sh, scripts/ci/gate-lib.js, scripts/ci/gate-lib.sh, scripts/ci/negative-proof-scope.sh, scripts/ci/nextest.toml, scripts/ci/noncode-paths.txt, scripts/ci/noncode-prune.sh, scripts/ci/one-method-guard.js, scripts/ci/rust-size-baseline.json, scripts/ci/t1-evidence.js, scripts/ci/t1-gh.js, scripts/ci/t1-macos-leg.sh, ...
T1-GATE t1-evidence PASS run=51624760978 attempt=1 sha=6221204d8f4be92f8e56b3369341fe45b8e60070 ci_machinery=changed
T1-GATE t1-macos-status FAIL pending run=51624761020 sha=6221204d8f4be92f8e56b3369341fe45b8e60070
```

macOS is not part of T1; `pending` is not a pass and was not waited for.

Citing this run holds for 6221204d. Committing this report moves HEAD; cite a run on the final HEAD before merge.

## Knowledge Stewardship (re-check 3)
- Queried: `context_briefing`; `context_get` 6113.
- Stored: nothing novel to store -- the edit-history point is specific to this one disclosure.

---

# Re-check 2 on 4b598bce (superseded: its one FAIL is closed above)

## Re-check (rework 2)

| Check | Status | Notes |
|---|---|---|
| D-057 prune guard | PASS | Needs `CI=true` and `GITHUB_ACTIONS=true`. With the old guard restored in a scratch copy, PR-02 `GITHUB_ACTIONS` fails |
| D-060 rate guard | PASS | Call commented out: both guards fail. Whole test deleted: `every_rebuilt_fixture_has_a_rate_check` fails. Call not at line start under the same name: passes, as it should. File restored |
| DD-9 stand-in repeat | PASS | Steps 0, 1, 2, 3, 3a, 3b, 6, 7 repeated; 3c, 4, 5, CAN-1 to CAN-6 not, with sound reasons. 11 run IDs match branch, SHA and conclusion. No `canary/*` branch on the remote |
| D-053 in brief | PASS | #2, #9, #10, #18 under Follow-up Validation |
| D-052 to D-055 human-accepted | PASS | `Decided-by = human`; listed in RISK-COVERAGE-REPORT and below |
| ADR, ARCHITECTURE, pseudocode match code | PASS (WARN) | ADR-003 #6117 and ADR-INDEX match. SPECIFICATION, brief, strategy and two pseudocode files still cite #6099, which resolves to #6117 |
| S-1 public text | **FAIL** | Committed files and #1080 comments add no finding detail. PR #1101 does, beyond the permitted wording (D-056). Locations are given in the gate's return, not here |
| `just ci-pr` on HEAD | PASS | exit 0, 28 gates, 25 PASS, 3 WARN (`size-ratchet`, `deny-advisories`, `deny-licenses`); `infra-smoke` 37/37; `rust-test` 7,251 passed, 37 skipped, losses 36, 87, 35 of 10,000; `negative-proof` a b1 b2 detected. `dirty=true` from untracked `product/features/1079/` |
| T1 on HEAD | PASS | run 51620502397, 13.8 min (limit 15), cache warm |

### Evidence

```
T1-GATE t1-evidence PASS run=51620502397 attempt=1 sha=4b598bce1785c1934a6dc59479bdedd0e9a175b4 ci_machinery=changed
CI machinery changed (47 files): .github/actions/t1-provision/action.yml, .github/workflows/t1-jobs.yml, .github/workflows/t1-macos.yml, .github/workflows/t1-pr.yml, .github/workflows/t1.yml, justfile, scripts/ci/change-base.sh, scripts/ci/ci-machinery.sh, scripts/ci/ci-pr.sh, scripts/ci/gate-lib.js, scripts/ci/gate-lib.sh, scripts/ci/negative-proof-scope.sh, scripts/ci/nextest.toml, scripts/ci/noncode-paths.txt, scripts/ci/noncode-prune.sh, scripts/ci/one-method-guard.js, scripts/ci/rust-size-baseline.json, scripts/ci/t1-evidence.js, scripts/ci/t1-gh.js, scripts/ci/t1-macos-leg.sh, ...
T1-GATE t1-macos-status FAIL missing run=51620502346 attempt=1 sha=4b598bce1785c1934a6dc59479bdedd0e9a175b4 cancelled before provisioning (unassigned or superseded)
```

macOS is not part of T1; `missing` is not a pass.

### Accepted by the human (not passes)

| Items | Entry |
|---|---|
| #6, #7, #8, #11: fixture only | D-052 |
| #2, #9, #10, #18 | D-053 |
| #12, #13, #15: detection limits | D-054 (#12, #13 on #1099) |
| #14: warm run over 15 min under contention | D-055 (D-062 applies it to the 15.6 min run) |

### Mapping
All items 1-21 are now mapped: 1 D-047; 2 D-053; 3-5 D-040, D-041; 6-8 D-052; 9, 10 D-053; 11 D-052; 12, 13 D-054; 14 D-055; 15 D-054; 16, 17 closed (D-051); 18 D-053; 19 D-046; 20 D-033; 21 D-015. S-4 D-058, gap E D-059, gap F D-060.

Unmapped (WARN, non-blocking): the D-060 guard's scan limits (`#[ignore]`d rate test; a call that never runs; `reach_loop` or an aliased `build_reachable`) are recorded only in `agents/nan-031-agent-17-rate-guard-report.md`, with no register entry.

## Rework Required (rework 2)

| Issue | Who | What to Fix |
|---|---|---|
| PR #1101 text exceeds D-056 on S-1 | coordinator / primary | Reduce it to "log output escaping of untrusted strings"; the human removes prior revisions. No code change or commit |

This was the last rework iteration. The item is new in this pass, not a repeat failure.

## Knowledge Stewardship (rework 2)
- Queried: `context_briefing`; `context_get` 6117, 6105.
- Stored: nothing novel to store -- one occurrence of the public-text issue.

---

# Earlier passes (superseded where rework 2 differs)

> HEAD: f01247b2be9854d156ca692bb41348eaf1357664 (re-check, rework 1; first pass was on 8453fc05)
> Result then: PASS except open unmapped items (2, 6-15, 18)

## Re-check (rework 1)

| Check | Status | Notes |
|---|---|---|
| FAIL item: tester agent report | PASS | `agents/nan-031-agent-12-tester-final-report.md` has the stewardship block (`Queried:`, `Stored:` with reason) and consulted line (#6115, #6113, #6105, #2758). Agent-15 report has both too |
| D-051 W-3 guard | PASS | Passes on HEAD; fails on 5 mutations (below) |
| D-051 W-4 counts | PASS | `node-test-count` 67 suites, 1,470 tests; fails when one case is disabled in each added file |
| Regression since 8453fc05 | PASS | Code diff is one added test and three JSON entries; `ci-pr` and T1 pass |
| Statements in report and canary evidence | PASS | Checked below |
| DD-9 | PASS | Nothing under `scripts/ci`, `.github`, `justfile` changed since 8453fc05; since `ef8b15f3` only `scope-skip-run.json` |
| CI evidence on HEAD | PASS | `ci-pr` exit 0; `t1-evidence` exit 0 |

### Mutations (each reverted; tree clean afterwards)
- W-3: renamed `loss_rate_four_point_fixture`; new check with another name; override prefix changed; override binary changed; `success-output` removed. The guard failed (rc=101) each time.
- W-4: one case disabled in `suite-modes.test.js` (10 -> 9), `run-hook-client.test.js` (19 -> 18), `platform-modes.test.js` (11 -> 10). `just node-test-count` exit 1 each time.

### CI on f01247b2
`just ci-pr`: exit 0, 28 gates, 25 PASS, 3 WARN (`size-ratchet` 2 findings in files this rework did not touch, `deny-advisories`, `deny-licenses`). `rust-test` 7,249 passed, losses 82, 35, 46 of 10,000, printed. `infra-smoke` 37/37. `negative-proof PASS a b1 b2 detected`. `dirty=true` is from untracked `product/features/1079/`. Linux, Node 18.

`just t1-evidence`: exit 0, run 51605584932 attempt 1, every gating cell success (Linux and Windows), 14.4 min (limit 15), cache warm. T1 `rust-test`: 7,249 passed, losses 77, 36, 38, printed.

```
CI machinery changed (47 files): .github/actions/t1-provision/action.yml, .github/workflows/t1-jobs.yml, .github/workflows/t1-macos.yml, .github/workflows/t1-pr.yml, .github/workflows/t1.yml, justfile, scripts/ci/change-base.sh, scripts/ci/ci-machinery.sh, scripts/ci/ci-pr.sh, scripts/ci/gate-lib.js, scripts/ci/gate-lib.sh, scripts/ci/negative-proof-scope.sh, scripts/ci/nextest.toml, scripts/ci/noncode-paths.txt, scripts/ci/noncode-prune.sh, scripts/ci/one-method-guard.js, scripts/ci/rust-size-baseline.json, scripts/ci/t1-evidence.js, scripts/ci/t1-gh.js, scripts/ci/t1-macos-leg.sh, ...
T1-GATE t1-evidence PASS run=51605584932 attempt=1 sha=f01247b2be9854d156ca692bb41348eaf1357664 ci_machinery=changed
T1-GATE t1-macos-status FAIL pending run=51605584862 sha=f01247b2be9854d156ca692bb41348eaf1357664
```

macOS is not part of T1; `pending` is not a pass and was not waited for.

### Statements verified
- `aff5cffb` changes only files under `product/features/nan-031/`.
- R-16: 5,017 names on HEAD (re-listed). The 5,006 merge-base side was not rebuilt.
- Unlisted suites 33 of 100; 13 listed suites exceed baseline by 171 cases: both reproduced.
- The report's note that `ci-pr` was not repeated after D-051 was true when written; this re-check ran it.

### Observations (WARN, non-blocking)
- The W-3 guard finds callers only where `check_loss_rate(` starts a line, and does not detect a deleted check.
- Residual of W-4, older than nan-031: the 33 unlisted suites and 171 cases of headroom can be dropped unnoticed, and the guard does not report an unlisted suite. No human register entry; not recorded as accepted (lesson #6116).

### Open unmapped items (H4, not accepted)
2 (fork PR, E4); 6 (git errors, no `origin/main`, no merge-base, non-ancestor `before`, bad allowlist: fixtures only); 7 (untested code then docs: fixture only); 8 (code HEAD citing a skip: fixture only); 9 (macOS step-limit kill); 10 (superseded-while-queued); 11 (MW-13: fixture only); 12 (seed loss under about 2%); 13 (loss outside vector index); 14 (17.7 min warm run under contention); 15 (unlisted local primitive, SM-07); 18 (CAN-1 to CAN-5 not repeated after `86f67446`).

Items 16 and 17 are closed by the D-051 fix.

## First pass (8453fc05, REWORKABLE FAIL)

Kept as written; the knowledge-stewardship FAIL and the Rework Required row are now closed.

### Summary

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

### CI evidence (run by this gate)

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

### One-time checks

- Cell listing: nan-031 SCOPE has no rows 1-10 table; compared with the nan-025 SCOPE inventory and `t1-registry.json`. Rows 1, 4, 5, 7, 8, 10 present and gating; rows 2, 3, 6 keep all Linux and Windows cells; row 9 report-only. macOS cells moved to `t1-macos.yml`, non-gating (D-004, D-015, D-016).
- `${{` in `run:`: 0 in `t1*.yml` and `t1-provision/action.yml` (the report's script did not scan the action; scanned here).
- `release.yml` identical to `origin/main`; no `.github/scripts` or infra-001 script changed.
- AC-18 output (WG-10, MW-26) is pasted in RISK-COVERAGE-REPORT.

### Verification of claims

- 29 cited run IDs checked with `gh run view`: branch, SHA and conclusion match the evidence.
- PR #1100 draft, closed, unmerged; no `canary/*` branch on the remote; all four name sites say `main`; #1051 closed.
- DD-9: only `scope-skip-run.json` differs under `scripts/ci`, `.github`, `justfile` since `ef8b15f3`.
- R-16: 16 `pipeline_e2e` tests before; none lost, 10 added.
- AC-14: Windows job log shows image `20261213.340.1`.
- AC-17: repetition table present in agent-6 report (7,000 runs, 0 failures; developer-run, not repeated).
- Process files: the shared rule and CI machinery lines are present. AC-23 call-out not judged here (brief, Delivery Instructions 4).
- Gate 3b W-1 open item is recorded as D-049.

### Detailed findings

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

### Accepted residuals (brief), cited by ID
#1098/D-025; D-027/#1068; #1099/D-009; D-033; D-035/#1065; ADR-009; D-015, D-019; SR-07; #6049; ADR-003.

### Limits against human-decided register entries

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

### Rework Required

| Issue | Which Agent | What to Fix |
|---|---|---|
| No Stage 3c tester agent report | uni-tester | File it with the stewardship block and consulted line |

## Knowledge Stewardship
- Re-check queried: `context_briefing`; `context_get` 6113, 4202. Stored: nothing novel to store -- the rework produced no new failure pattern.
- Queried: `context_briefing`; `context_get` 6113, 6115, 6105, 6101, 6094, 6086, 6112, 2758.
- Stored: nothing novel to store -- the missing-report-lines failure is this feature's only so far.
