# Gate 3c Report: nan-025

> Gate: 3c (Risk Validation)
> Date: 2026-12-02
> HEAD: 799d74ec4c27644771040d5bbcf03190a2da36be
> Result: PASS

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Behavioral-outcome proof (UO-01..14) | PASS (WARN: 3 post-merge) | UO-01..03,05,06,08..12,14 proven by GH-RUN/canary; UO-04, UO-07, UO-13 are the sanctioned post-merge exceptions (spec C-3, brief WARN-2, retro item) |
| Risk mitigation proof (R-01..R-32) | PASS | Every risk mapped to evidence in RISK-COVERAGE-REPORT; R-30 eliminated, R-27 accepted residual |
| Coverage completeness | PASS | 16/16 canaries, selftests 153/153, rust-test 7240/7240, smoke 37/37, lifecycle/tools/protocol 354 pass + 7 pre-existing xfail |
| Specification compliance (AC-01..24) | PASS | ACs all evidenced; AC-22 `Closes #979` is a PR-body item |
| CI evidence (just ci-pr + t1-evidence) | PASS | `T1-GATE t1-evidence PASS run=46785089425 attempt=1 sha=799d74ec...` = HEAD; every gating cell success incl. macOS/Windows; ci-pr table recorded in RISK-COVERAGE-REPORT (exit 0, 16m37s) |
| Architecture compliance (incl. ADR-004 #6024 ext.) | PASS | Single build job, consumers skipped on build break (canary 8), native infra-001, trigger split per ADR-003 |
| Stewardship | PASS | Tester report has Queried + Stored (nothing novel, reason given) |

Unimatrix entries consulted: #6018, #6015, #5915, #5648, #5321, #2758 (briefing); DECISIONS.md D-001..D-034 read in full.

## Detailed Findings

### One-time checks (re-verified by validator on HEAD)
- `just t1-evidence`: PASS run=46785089425 attempt=1 sha equals `git rev-parse HEAD`. Cell listing shows node-hook-client 12, node-package 8, node-wiring-e2e 6 (ubuntu/macos/windows), latency x3 report-only, size-ratchet warn, t1-verdict success.
- `${{` inside `run:` bodies (YAML-parsed) of t1.yml, t1-jobs.yml, t1-pr.yml, t1-provision/action.yml: 0 each. `pull_request_target`, `secrets.`, `self-hosted`: 0 each. All third-party `uses:` are 40-hex SHAs.
- Byte identity vs origin/main: release.yml, scripts/*.sh, Cargo.toml/lock, .cargo/config.toml, infra-001 harness/suites/pytest.ini: empty diff. infra-001 Dockerfile differs by design (FR-60/D-016, removes `cargo test --lib`; spec states it is not release-shared). infra-001 USAGE-PROTOCOL.md changed (docs, AC-18).
- ci.yml and nan-024-e2e.yml deleted (only deletions vs origin/main); inventory rows 1-10 map to t1-jobs.yml cells (table in RISK-COVERAGE-REPORT, matches the live t1-evidence cell listing).
- `just one-method-guard`: PASS, 0 retired forms in 57 files.
- GH #1070 OPEN, linked in brief and report. FR-66/AC-24 handoff text at IMPLEMENTATION-BRIEF.md line 279.
- `git ls-remote --heads origin 'canary/*'`: empty. canary-evidence.md: 16 scenarios, all meet expectation (14 is a tag, deleted; 11 passed on attempt 2 after fix f9df2cee; 16 negative-proof run=true explained as new-branch base, post-merge class).
- AC-02/AC-03 proven once here (D-024): inventory + live cell listing.
- Integration: smoke via T1 infra-smoke gate on HEAD (success) and ci-pr table (37/37); no integration tests deleted; infra-001 suites/harness unchanged so xfail markers are pre-existing (GH#405, #406 and tick-dependent); integration counts present in the report.
- Budget (D-026/AC-16): warm 13.0 min (run 46783151084) under 15; cold 18.0 min. Met per D-026.

### Residual risk
Acceptable. Rework history: Gate 3a 1, Gate 3b 1, 3c-stage fixes (infra-suite docs, negative-proof TMPDIR, infra-smoke model check, t1-evidence pagination) each fixed and re-proven on real runs. Remaining: UO-04/07/13 post-merge (retro), cold run over 15 min (accepted D-026), macOS runner queue capacity flakiness (rerun --failed), R-27 accepted. Unrelated flaky tests noted (vector compact search, server eval corpus) are not feature defects.

## Rework Required
None.

## Notes (non-blocking)
- The RISK-COVERAGE-REPORT header cites runs on earlier SHAs; the HEAD citation (46785089425) is verified here, not in the report text. Recommend the report-only commit add it.
- Working tree has unrelated uncommitted edits (STALLS.md, PRFAQ.md); not part of the T1 evidence.

## Addendum D-049

The two flakes seen in canary runs (unimatrix-vector `index::tests::test_compact_search_consistency`; unimatrix-server `eval::corpus::fixtures_tests::test_ac14_scenario_search_returns_non_empty_ranked_list`) are classified as existing flakes, not nan-025 defects, per human decision D-049 (resolves D-048). Evidence: testing/flake-baseline-d048.md, each failed 1/5 isolated on origin/main f6901acc. Quarantined in PR #1075 with #1077 and #1078; quarantine count becomes 6 once those entries land (#757, #833, #1072, #1073, #1077, #1078). Related human decisions: D-045 (AC-10), D-046 (AC-14), D-047 (#833/#1072/#1073). The Gate 3c result is unchanged.
