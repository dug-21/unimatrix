# Alignment Report: nan-025

> Reviewed: 2026-12-01 (revision 3, after D-022..D-028 and the D-024 simplification pass)
> Artifacts reviewed:
>   - product/features/nan-025/architecture/ARCHITECTURE.md (+ ADR-INDEX.md: ADR-003 #6012, ADR-004 #6013, ADR-007 #6014, ADR-010 #6015, ADR-011 #6021, ADR-012 #6020, ADR-014 #6018)
>   - product/features/nan-025/specification/SPECIFICATION.md
>   - product/features/nan-025/RISK-TEST-STRATEGY.md (revision 4)
> Also read: SCOPE.md, SCOPE-RISK-ASSESSMENT.md, DECISIONS.md (D-001..D-030)
> Vision source: product/PRODUCT-VISION.md, product/v2/plans/cicd.md, product/v2/plans/stage-0.md
> Unimatrix: goal #5689, PL-SHIP #5980, ADR-003 #5984 → #6012, patterns #6000, #5180, lesson #5915

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Vision Alignment | PASS | Advances PL-SHIP (#5980) → Extensible platform (#5689). No prod fault hook, no secrets |
| Milestone Fit | PASS | Stage 0 first feature. Slots for nan-026..030 only |
| Scope Gaps | PASS | All 15 goals and AC-01..AC-23 traced. "Cannot merge" and PL-SHIP deferred by SCOPE and D-026. Post-merge evidence accepted (C-3) |
| Scope Additions | WARN | Extra proof globs (fail-safe superset, accepted). AC-11b / AC-24 / FR-65 are decision-driven |
| Architecture Consistency | PASS | D-023 size gate as written: rename = same file, no conservation exemption (D-028) |
| Risk Completeness | PASS | R-32 added. D-024 residuals (R-07, R-24, R-27, R-28) recorded as Accepted, with where they close |

Counts: PASS 5, WARN 1, VARIANCE 0, FAIL 0.

## Resolution of revision-1 findings

| Finding | Decision | Verified in source docs | Status |
|---|---|---|---|
| V-1 one-method scope (OQ-A) | D-022 | ARCH §8 guard scope and row 17 (`CLAUDE.md` line); spec FR-65, §10; AC-23 requires a follow-up issue filed and linked | Resolved |
| V-2 Gate 3b 500-line rule | D-023 | ARCH §3.9 `size-ratchet-gate`, §8 row 8; spec FR-63, AC-11b; ADR-012 #6020. T1 ratchet stays warn-only | Resolved. The V-3 follow-up is resolved by D-028 |
| WARN-1 "cannot merge" / PL-SHIP | D-026 | Spec UO-01 row ("PL-SHIP is not marked proven"), §8 | Resolved |
| WARN-2 post-merge evidence | — | Spec C-3 unchanged | Open (retro item) |
| WARN-3 head ref vs merge ref | D-025 | ADR-003 #6012; ARCH §5 branch-protection row; spec FR-66, AC-24, C-2 | Resolved |
| WARN-4 `D-NNN` commit rule | D-024 | FR-13a withdrawn | Resolved |
| WARN-5 self-checking layer | D-024 | Floor, parser, path self-audit, allow markers and exit probe removed. Shim and override selftests dropped. Sizing about 3,100 lines (was about 4,100). The escalation-only cut list is unchanged, so D-012 holds | Resolved |

## Scope Alignment

| Type | Item | Details |
|------|------|---------|
| Addition (accepted) | Proof globs `packages/unimatrix/bin/**`, `packages/unimatrix/test/helpers/**`, `packages/unimatrix/package.json` beyond the D-024 list (ARCH §3.8, §13.1; FR-48) | These globs only add runs, so they fail safe. `init-temp-home` executes `bin/unimatrix.js` and reuses `e2e-harness.js` and `wire-fixture.js`, and without the globs a change there could break layout detection with no proof run. That matches D-024's intent ("negative proof triggers on broad globs"). The cost is more proof runs on Node-client PRs, about 2× smoke on the critical path (R-31), within the warm budget or the FR-32 split. SM accepted. No variance |
| Removal (accepted) | `scripts/check-inference-sites.sh`, `run-hook-client.js` and `.github/scripts/*` as named entries | `.github/scripts/*` is covered by `.github/**`. The other two are not on the MCP or layout detection path. No gap |
| Withdrawn FRs | FR-07a (exit probe), FR-13a (inventory floor and commit rule), FR-26a (override validator) | Each was withdrawn under D-024 and replaced by FR-07 (canary on the macOS and Windows cells, R-06), FR-64 (one-time Gate 3c inventory comparison) and a fail-closed red `rust-test` (R-28). AC-02, AC-03 and AC-07 keep their evidence. The post-merge residual is accepted in C-4. No SCOPE AC loses coverage |
| Addition (decision) | AC-11b / FR-63 Gate 3b size gate | D-023 |
| Addition (decision) | AC-24 / FR-66 required-check handoff | D-025. Handoff text only. Branch protection is unchanged, as the non-goal requires |
| Addition (decision) | FR-65 single-method line in `CLAUDE.md` | D-022 |
| Simplification | ADR-003 trigger set for AC-01 (spec C-2) | D-017. Merge-result coverage is restored by D-025 once T1 is required |

## Variances Requiring Approval

None open.

- **D-029** (extra proof globs accepted) formalises the addition this report already accepted. No variance.
- **D-030** (two more canaries: a #1060 install-layout regression and a broken MCP tool response in Rust source) strengthens the UO-01 evidence with breaks in real source, not only the shim. The canary count in the brief rises from about 9 under D-027 to 16 rows. That is process cost on free public runners, and the canaries are short-lived and never merged. No variance.

- **V-3 resolved by D-028 (human).** The per-crate line-conservation rule is dropped, and a rename still counts as the same file. Any other created or grown file over its limit, including the products of a split, now FAILs at Gate 3b unless an issue-linked `approved_raises` entry covers it. Verified in:
  - ADR-012 #6020
  - ARCH §3.9 rule 2
  - FR-63 item 2
  - AC-11b (the split fixture now expects exit 1 without an entry and exit 0 with one)
  - RTS R-32 (the loophole residual is removed)

## Warnings

- **WARN-2 (carried over) — post-merge-only evidence (C-3).** UO-04 (dispatch), UO-07 (live no-op run) and UO-13 (fork run) are shown only after merge. The retro must record them. C-4 (cell drift after merge) and R-24 (no `${{` regression check after merge) are new post-merge residuals and belong in the nan-027 handoff.
- **WARN-6 — resolved.** FR-63 now lists network access and git auth as Gate 3b preconditions, and AC-11b checks that `uni-validator.md` states them.

## Detailed Findings

### Vision Alignment

No change from revision 1. D-024 removes CI-checking-CI machinery that every later tier would have inherited. That supports the platform goal's DevX-first intent: nan-026..030 extend a smaller and simpler frame.

### Milestone Fit

- **Plan unchanged.** `t1-gates.json` remains only the P4 seed, and the `contract` slot is unchanged.
- **Handoffs stay deferred.** D-025's branch-protection settings and D-026's PL-SHIP status are handoff and retro items, not delivered capability.

### Architecture Review

- **D-010.** `release.yml` and the release-shared files are byte-identical. The deviation rule now says "confirm the file is covered by the negative-proof globs" (ARCH §5), and `.github/**` and `product/test/infra-001/**` cover every release-shared file except the Cargo and Docker roots. Those are guarded by `toolchain-guard` and the byte-identity diff. Consistent.
- **D-011.** The Node grid is verbatim. Rust is Linux-only. With the exit probe gone, every cell has the same steps as today. AC-03 now relies on the Gate 3c comparison plus a canary that must cite the macOS and Windows cell conclusions (RTS R-06). Consistent.
- **D-019 / D-022.**
  - The guard is strict and has no allow marker. Matching prose is reworded.
  - Its scope is the `uni` workflow plus `CLAUDE.md`.
  - The `ndp` family and the legacy protocols are excluded, and a follow-up issue is required by AC-23.
  - I re-checked `.github/workflows/*.yml`: there are no retired forms, so the guard cannot block `release.yml`.
- **D-023 / D-028.** The size gate matches D-023 as written. The merge-base freshness rule (fetch first, exit 2 on a stale or missing base) is sound.
- **D-024.**
  - *Keep list honoured.* `t1-verdict` with the registry↔needs check, and the negative-proof positive control.
  - *Drop list honoured.* The floor and commit rule, the parser (registry↔needs only), the path self-audit, the allow markers and the exit probe are all removed.
  - *One proof-glob deviation.* The extra globs above, which only add runs.
- **D-025.** ADR-003 #6012 and FR-66 put only `t1 / t1-verdict` in the handoff, together with "require branches up to date".
- **D-026 / D-027.** These are reflected in NFR-01, the UO-01 row and ARCH §10.

### Specification Review

- **FR numbering.** Numbers are stable, and the withdrawn FRs are marked as such.
- **AC coverage.**
  - AC-11b and AC-24 are new and trace to D-023 and D-025.
  - AC-23 now requires the follow-up issue and the `CLAUDE.md` line.
  - C-4 records the residual from D-024.
- **No SCOPE AC is weakened** except as D-024 explicitly authorizes: AC-02 and AC-03 are proven once at Gate 3c instead of continuously.

### Risk Strategy Review

- **Revision 4 matches the simplified design.**
  - Removed artifacts are struck through.
  - R-30 is eliminated.
  - R-32 is added.
  - Accepted residuals name where they close (Gate 3c one-time checks, review, nan-027).
- **No accepted residual narrows a human decision.** After D-028, R-32 keeps only the format-only check of the `approved_raises` issue number, which D-020 allows.
