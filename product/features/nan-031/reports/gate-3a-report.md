# Gate 3a Report: nan-031

> Gate: 3a (Design Review)
> Date: 2026-12-24
> Iteration: 2 (rework 1)
> Result: PASS

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Architecture alignment | PASS | F-2 fixed |
| Specification coverage | PASS | Unchanged from iteration 1 |
| Risk coverage | WARN | W-1 to W-3 addressed; one edge case still unnamed (W-5) |
| Interface consistency | PASS | F-1, F-3, F-4 fixed |
| Knowledge stewardship | PASS | Unchanged from iteration 1 |

## Re-check of iteration 1 findings

| ID | Status | Evidence |
|----|--------|----------|
| F-1 | Fixed | `esc_path` rewritten to mirror `escName`; SC-32 states the same rules. Ran the pseudocode function under C, C.UTF-8 and default locale against a JS implementation of the `escName` rule: 0 mismatches in 51 cases (bash on this machine, not 3.2) |
| F-2 | Fixed | `macos-status` keeps default `prune-noncode`; only the macOS `scope` job sets `'false'` |
| F-3 | Fixed | `loss_rate_*` names match PE-06..08; `missing_model_action` is in the pseudocode and PE-11 |
| F-4 | Fixed | SC-22 now names the three reasons the pseudocode yields |
| W-1 | Fixed | `test-plan/macos-workflow.md` adds MW-27 and lists the three unproven step-timeout behaviours as a limit |
| W-2 | Partly | RR-15, RR-16, RR-48 cover pagination and the 100-run window |
| W-3 | Fixed | SM-04a: fixtures built by concatenation |
| W-4 | Fixed | UDS clock cases stay in `transport-uds.test.js` |

## Remaining (non-blocking)

- **W-5:** RISK-TEST-STRATEGY Edge Cases, "two macOS jobs competing on `main`: one unassigned must not affect the other's record", has no named case in any test plan. Concurrency groups `main` by SHA, so risk is low. uni-tester may add it or record it as unproven in Stage 3c.

## Not verified
No tests were run. nan-025 ADRs were checked through ARCHITECTURE and ADR-INDEX, not read in Unimatrix.

## Knowledge Stewardship
- Queried: `context_briefing`; `context_get` on the nan-031 ADRs (iteration 1).
- Stored: nothing novel to store -- the pseudocode/test-plan contradiction pattern is already #1204.

## Iteration 1 findings (REWORKABLE FAIL, superseded)

### Summary

| Check | Status | Notes |
|-------|--------|-------|
| Architecture alignment | FAIL | One departure from ADR-003 (#6099) / ARCH 11: `macos-status` not pruned (F-2) |
| Specification coverage | PASS | FR-01..38 and NFRs have pseudocode or a named process owner; no scope additions found |
| Risk coverage | WARN | R-01..R-25 all map to cases; R-18 s5 and two listed edge cases are incomplete (W-1, W-2) |
| Interface consistency | FAIL | Pseudocode and test plans disagree: F-1, F-3, F-4 |
| Knowledge stewardship | PASS | Pseudocode, test-plan, architect, docfix, synthesizer, vision reports carry the consulted line; required Queried/Stored entries present where checked (synthesizer report has no stewardship block; it is a Session 1 agent) |

### Detailed Findings

### Architecture alignment
**Status**: FAIL (F-2 only)
**Evidence**: C1-C11 match ARCH 3 files and build order; ARCH 11 signatures match; D-044 (no `c14-opencode` exception), D-045 (no macOS latency upload), D-046 (AC-18 one-time commands) and D-047 (fork SHA exception) are applied in both pseudocode and test plans.
**Issue F-2**: `pseudocode/macos-workflow.md`, job `macos-status`: `steps: checkout; provision (node, prune 'false')`. ADR-003 (#6099) says the prune runs in every job using `t1-provision` "except `scope` and `t1-verdict`"; ARCH 11 says the same. `test-plan/provisioning.md` PR-13 also expects `'false'` only in `scope` and `t1-verdict`.
**Fix**: drop `prune 'false'` from `macos-status` (the reporter reads only `scripts/ci` and needs no allowlisted file). The alternative is an architect change to ADR-003 and ARCH 11.

### Interface consistency
**Status**: FAIL
**F-1 (escaping).** `pseudocode/scope-classifier.md`: `esc_path` is `gh_escape "$(printf '%q' "$1")"`. `pseudocode/verdict-contract.md`: `escName` replaces control characters with `\xNN`/`\uNNNN`. `test-plan/scope-classifier.md` SC-32 requires both to "give the same single line" and "plain names are unchanged". This cannot pass. Checked: `printf %q` turns `a b.md` into `a\ b.md` and a name with a newline into `$'n\nT1-GATE x'`; `escName` leaves the first unchanged and renders the second as `n\x0aT1-GATE x`.
**Fix**: either `esc_path` replaces only control characters exactly as `escName` does (matches ARCH 4 and SC-32), or SC-32 drops parity and asserts only "one line, no control characters, no forged marker".
**F-3 (C10).** Test names differ: pseudocode `seed_rate_four_points`, `seed_rate_terminal_active_head`, `seed_rate_superseded_but_active`; test plan PE-06..08 `loss_rate_retains_terminal_active_head`, `loss_rate_superseded_but_active`, `loss_rate_four_point_fixture`. PE-11 requires the missing-model decision as "a pure function of the two inputs"; the pseudocode inlines it and names no such function.
**Fix**: one set of names in both files; add the pure function to `pipeline_common` or the rate file.
**F-4 (C1 reasons).** SC-22 requires empty, comment-only, missing and unreadable allowlists to give "distinct reasons". `read_noncode_patterns` yields only `unreadable` (missing and unreadable) and `no patterns` (empty and comment-only).
**Fix**: align one side.

### Risk coverage
**Status**: WARN
**W-1, R-18 scenario 5 (still marked (L)).** MW-24 is a feasible local proof for part of it: a killed leg keeps finished suite outcomes and leaves the rest empty, read as not run. MW-26 proves the limit arithmetic. Unproven, and not stated in any test plan: that GitHub's step limit actually ends a hung `e2e-cert`, `latency-report` or leg step, that outputs already written by a timed-out step reach the job outputs, and that the job then continues to the next version. No local fixture can show this.
**Fix** (`test-plan/macos-workflow.md`): state that those three behaviours stay unproven unless an arm64 runner is assigned and a step actually times out, and that RISK-COVERAGE-REPORT reports this as a limit. Note also that `latency-report` and `e2e-cert` are separate steps, so their failures arrive as `steps.lat22.outcome` (`failure` or `skipped`), not as empty.
**W-2.** RISK-TEST-STRATEGY Edge Cases "more than 30 jobs, or outside the newest 100 listed runs" and "two macOS jobs competing on `main`" have no named case. The pseudocode paginates jobs; add one stub-`gh` case for pagination in `test-plan/run-readers.md`.
**W-3.** `test/suite-modes.test.js` (SM-04) needs fixture text containing every primitive. The audit is text-based, so literal strings would flag the test file itself, and SM-06 fixes the exception list. Say that fixtures are built by concatenation.
**W-4.** `test-plan/uds-test-clock.md` allows "a small `local` file"; SM-06 and ARCH 7 fix exactly 11 `local` files. Keep the cases in `transport-uds.test.js`.

### Specification coverage
**Status**: PASS
**Evidence**: FR-01..10 (C1), FR-11 (C6), FR-12..17 (C2, C3), FR-18..23 and FR-37..38 (C4 plus process files), FR-24..26 (C7, C8), FR-27..32 (C5, ARCH 10), FR-33..36 (C6, C11, C9, C10, C8, C2). The #1068 post is in the brief's Delivery Instructions.

### Rework Required

| Issue | Which Agent | What to Fix |
|-------|-------------|-------------|
| F-1 | uni-pseudocode (C1), or uni-tester for SC-32 | Make `esc_path` match `escName`, or drop the parity assertion |
| F-2 | uni-pseudocode | Remove `prune 'false'` from `macos-status` |
| F-3 | uni-pseudocode and uni-tester | Same rate-test names; add the missing-model pure function |
| F-4 | uni-pseudocode or uni-tester | Allowlist reasons versus SC-22 |
| W-1..W-4 (same pass, not blocking) | uni-tester | As above |
