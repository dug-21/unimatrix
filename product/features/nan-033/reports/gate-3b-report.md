# Gate 3b Report: nan-033

> Gate: 3b (Code Review)
> Date: 2026-12-27
> Result: PASS
> Checked: HEAD e2367b4f, diff `origin/main..HEAD`

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| 1 Pseudocode fidelity | PASS | Deviations declared and acceptable |
| 2 Architecture and ADR compliance | PASS | ADR-001 to 005 (#6303, #6308, #6277, #6278, #6309) |
| 3 Interfaces | PASS | `carry` shape, `parseCarry`, job output, permissions, manifest fields |
| 4 Test case alignment | PASS | All plan test IDs present (PQ-07, PQ-08 are one-off checks); 14 of 14 rule removals turn tests red |
| 5 Code quality, modularity | PASS (WARN) | No stubs; size gate passes; see WARN 1 |
| 6 Security | PASS (WARN) | See WARN 2 |
| 7 Knowledge stewardship | PASS | Every implementation report has Queried and Stored or Declined |

## Evidence

- `just ci-selftest`: 784 of 784 pass, on 16 cores and pinned to 4.
- `just one-method-guard`: PASS, 0 retired forms in 57 files.
- `just size-ratchet-gate`: exit 0.
- Modularity (#6020): new scripts are 35 to 234 lines (largest `t1-source-io.js`); new test files at most 437; `gh-stub.js` 440; `scope.test.js` changes one line (SC-19).
- C10: the `.claude/` diff is the two D-032 lines.
- `change-base.sh`: 28 lines added, none removed or changed.
- All 31 gate jobs keep `needs.scope.outputs.code == 'true'`, so `carried` skips each one.
- `cargo build --workspace` not run: the diff has no `.rs`, `Cargo.toml` or `Cargo.lock` change.

### Green on untested code (R-01, R-04)

No path found. Each of these was removed alone in a throwaway clone and at least one test turned red: disqualifying run; negative-proof need; earlier-attempt rule (lookup and reader, separately); future gate start; cache-key check; run-list completeness; base equals HEAD; fetch error read as missing; verdict attempt check; source re-run while read; process-group kill; code-differs; missing source commit.

By reading: `t1-carry.sh` is the only writer of `carry`, and writes only after exit 0, one line and a `parseCarry` shape check; the verdict is green for `carried` only with every gate skipped, a base, a push event and the deciding attempt; a `carry` beside another `code` is red.

## Declared deviations

| Deviation | Judgement |
|---|---|
| `git-fixture.js` `repo()` sets `gc.auto 0`, `maintenance.auto false` (C1) | Accept. Test support only, fixes a measured race (#6313, #6324) |
| `t1-paths.sh` uses `git cat-file blob`, not `git show` (C5) | Accept. A directory of that name would otherwise read as patterns |
| `scopeStart` added; `ageProblem` refuses NaN (C3); `runRows`/`attempts` fail on unusable input (C4) | Accept. All refuse more, not less |
| Tests split over three files (C3); EK-15, MK-10 build their own latency record (C2) | Accept |
| `path:` lines of quoted names differ (C5) | Covered by D-040 |

## WARN

1. `ci-selftest` time against its 5 minute job limit. 433 tests on main, 784 here. Pinned to 4 cores on this machine: 73 s at base, 150 s at HEAD. On GitHub, main's `just ci-selftest` step took 38 to 55 s (runs 52029294724, 52028799103, 52028246440), so the estimate is 80 to 125 s plus about 15 s setup. Low risk; read the job time on the first real run (3c).
2. `just deny` (warn-only): `advisories=WARN licenses=WARN`. No Rust or lockfile change here.

## Open for Gate 3c

Real-run proofs of `test-plan/c12-proof.md` (UA-1 to UA-5, AC items) and the post-merge checklist (D-035) do not exist yet. Nothing here proves behaviour on GitHub.

## Knowledge Stewardship

- Queried: context_briefing failed twice ("pool timed out"); ADRs #6303, #6308, #6277, #6278, #6309 and #6020 read with context_get.
- Stored: nothing novel to store -- the review found no recurring failure; the mutation method is already #6325.
