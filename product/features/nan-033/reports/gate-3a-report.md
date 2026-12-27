# Gate 3a Report: nan-033

> Gate: 3a (Component Design Review), re-run after rework 1
> Date: 2026-12-27
> Result: PASS (1 warning needs a primary decision)

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Architecture alignment | PASS | Unchanged from first run |
| Specification coverage | WARN | F-1 and F-2 fixed; W-A below |
| Risk coverage | PASS | F-3 and F-4 fixed |
| Interface consistency | PASS | F-1 and F-5 fixed |
| Knowledge stewardship | PASS | Both rework reports keep their blocks |

Only the previously failed items and warnings were re-checked.

## Previous failures

| Item | State | Evidence |
|------|-------|----------|
| F-1 completed attempt without conclusion | Fixed | c3 `finished` is `status === 'completed'`; SQ-12 expects it to count, hedge removed |
| F-2 record of the run on HEAD not downloadable | Fixed | c7 exits 2 naming the dispatch, on `main` too; EK-11 has all four variants; c8 adds the dispatch text. See W-A |
| F-3 R-15 s2 lookup test | Fixed | CY-28, MK-10; EK-15 expects the same answer |
| F-4 `t1-paths.sh` failure | Fixed | CY-13 expects `full` also with `full_proof: true`; c2 lists it; RP-22 covers it |
| F-5 two C12 plans | Fixed | Pseudocode c12 defers to the test plan: deletion before checkout, CAN-2, S-6, S-7, captured fixture, six branches |

Previous warnings W-1 to W-4 and W-6 are fixed. W-5 (`fetchCommits(shas, gh)`) stays, declared in OVERVIEW.

## W-A: scope-skip on `main` with an unreadable record (exit 2, today exit 1 `main-skip`)

- AC-14 (SCOPE) and FR-25: scope-skip results are unchanged. This is a change in one sub-case, so it departs from them as written.
- FR-19 does not require it. Its exit 2 list names the **source** record. The first report's F-2 overstated this for the run on HEAD.
- EK-11 now expects it, but a test plan cannot override AC-14.
- Effect: none on any gate. Never exit 0; 1 and 2 are both blockers. Existing tests are unaffected (RR-05 has a record; RR-07's missing record is off `main`).
- Without the record, `t1-evidence` cannot tell a scope-skip from a shortened run.

Needs a register line. Either:
1. Accept exit 2 (recommended: the run kind is unknown, and `main-skip` would assert it is a skip). Design stays as is.
2. Keep exit 1 `main-skip` and add "record not downloadable; dispatch T1" to the message. No AC-14 departure. Change c7 and the two `main` variants of EK-11.

## Items needing a primary decision

| Item | Default in design | Needed by |
|------|-------------------|-----------|
| W-A | Exit 2 | C7 implementation |
| OQ-P1 / T-1: latency-only re-run | Accept (CY-28, EK-15, MK-10) | C3 implementation. No register or ADR text either way |
| OQ-P5: `path:` lines of quoted names | Differ from today (PQ-06) | C5 implementation. ARCHITECTURE section 7 and the brief say "same output" |
| Canary branch count: 6 | Both plans agree | Human approval before the first canary push (#6128) |
| OQ-P3: slow local clock in a reader | Local clock (ADR-002); CY-29, EK-19 | Optional: record the limit as a residual; it is not in the register |

No decision needed: OQ-P2 (ADR-002, ARCHITECTURE section 6), OQ-P4 (consistent with ADR-005; CY-12), T-2 (ADR-001, FR-07), T-3 (#6105, #6128), T-4.

## Knowledge Stewardship
- Stored: nothing novel to store -- the findings are feature-specific; plan divergence is already #3644
