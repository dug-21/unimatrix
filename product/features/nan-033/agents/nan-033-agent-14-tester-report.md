# nan-033-agent-14-tester Report (Stage 3c, test execution)

## Result
All planned steps ran and match their expected markers. P-9 is left for the gate 3c validator. AC-25, AC-26 and the fork PR start stay open until after the merge.

## Files
- `testing/RISK-COVERAGE-REPORT.md`, `testing/canary-evidence.md`, `testing/red-proof.md`
- `scripts/ci/test/carry-rules.test.js`: CY-05 case, an allowlist that exempts its own change
- `scripts/ci/test/source-lookup.test.js`: SQ-41 (not in the plan)
- `scripts/ci/test/source.test.js`, `scripts/ci/test-support/gh-stub.js`, `scripts/ci/test/fixtures/carried-run.json`: the captured shortened run 52060855873
- `scripts/ci/test/evidence-carry.test.js`, `scripts/ci/test/workflow-carry.test.js`: main branch name from `T1_MAIN`

No production file was changed.

## Stops
- S-0, first build: EK-08 and PQ-06 named the literal `main`. The leader approved the test-only fix.
- CAN-1 and CAN-2 as planned would also fail `ci-selftest`. Decided in D-043.

## Notes
- The comment "the 22 valid ones" in `prune.test.js` is out of date; left unchanged.
- Canary PRs #1173, #1174 and #1175 were merged into the stand-in only. All six branches are deleted.
- GitHub issues filed: none.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- entries consulted: #6105, #6128, #6234, #6303, #6308, #6325; for AC-18 also #6283, #6285, #6288, #6310, #6311
- Stored: entry #6327 "Try a canary break or stand-in branch name against the CI scripts' own tests before pushing: they run as a gate in the same run" via context_store
