# nan-032-agent-11-tester Report (Stage 3c)

Not committed. HEAD de4210a7.

- `just t1-evidence`: exit 0, run 51978687960, 45 of 45 cells, 13.0 min warm. `just t1-macos-status`: PASS, run 51978687751.
- `just ci-pr`: exit 0 on the second run. The first ended with exit 2, because pytest was not installed in the container; `just py-deps` into a scratch virtual environment fixed it. No test failure was re-run.
- Link smoke (infra-002): PASS. `packages/test-package-structure.js`: the same 5 failures as `origin/main`; the Node floor assertion passes.
- Tripwire tests passed everywhere they ran.
- ACs: 25 PASS, 3 PENDING (AC-12, AC-20, AC-28), 0 FAIL.
- Issues filed: none. No xfail, skip or quarantine added.

## Files
- `testing/RISK-COVERAGE-REPORT.md` (new)
- `testing/delivery-evidence.md` (cache records, macOS leg times, branch runs)
- `ACCEPTANCE-MAP.md` (Status column)

## For the leader
- AC-25: purge ids were missing at Stage 3c; the `apply` output is now in delivery-evidence.md.
- #1143 is still open; e58c5d4a on this branch fixes it.
- Committing these files moves HEAD, so T1 must be cited again.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6221, #6227, #6228, #6229, #6233 and #6234 applied
- Stored: nothing novel to store -- the missing pytest dependency is named by the gate's own message

Unimatrix entries consulted: #6221, #6227, #6228, #6229, #6233, #6234
