# nan-025-agent-18-tester (Stage 3c)

Report: product/features/nan-025/testing/RISK-COVERAGE-REPORT.md

- `just ci-pr`: exit 0 on run 2 (venv for PEP 668; stale node_modules/@dug-21/unimatrix-linux-x64 removed). Run 1 failures environmental.
- infra-suite protocol/tools/lifecycle: 354 pass, 7 xfail (pre-existing), 1 xpass.
- scripts/ci/test: 153/153.
- Evidence checks all pass; inventory rows 1-10 match statically.
- Defect: `just infra-suite SUITES=x` documented form fails (uni-tester.md, delivery/bugfix protocols, USAGE-PROTOCOL.md).
- Pending: all GH-RUN (T1 46713309520 queued) and CANARY items.

Unimatrix entries consulted: #6018, #6015, #5915.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADR-014 #6018, ADR-010 #6015, lesson #5915 (GH-RUN not config inspection)
- Stored: nothing novel to store -- findings are feature-specific; doc defect is a rework item.

## Finalization (2026-12-02)
- `just t1-evidence` on HEAD f9df2cee: PASS run=46780347155 attempt=1.
- Canaries 16/16 meet expectation (canary-evidence.md). All ACs PASS except AC-16 OPEN (measured 18.0 min, model cache cold) and AC-09 PARTIAL (cache-hit path not cited). UO-04/07/13 post-merge.
- Update: AC-09, AC-16 closed by warm run 46783151084 (413c2541, 13.0 min, model cache hit). All 25 ACs PASS; R-12 Full. t1-evidence citation for the report-only commit to be added after push.
