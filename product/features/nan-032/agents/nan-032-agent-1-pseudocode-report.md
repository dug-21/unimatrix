# nan-032-agent-1-pseudocode Report

Stage 3a pseudocode, GH #1133. No source files changed, nothing committed.

## Output

`product/features/nan-032/pseudocode/`: `OVERVIEW.md`, `t1-job-graph.md` (C1), `provisioning.md` (C2), `evidence-output.md` (C3), `verdict.md` (C4), `macos-workflow.md` (C5), `node-floor.md` (C6), `local-entry-points.md` (C7), `selftests-fixtures.md` (C8), `runner-proof.md` (C9), `cache-cleanup.md` (C10).

## Main compared with 0cf24de4

No file that C1 to C8 or C10 edits has changed. `quarantine.json` lost #1072, #1077 and #1078, so AC-19 diffs against the delivery base. The #1130 graph fixture and the rewritten seed-rate test have no arm64 history. Selftests: 362 pass, 0 skipped, Node 18.20.8.

## Open questions and gaps

1. Architect: ARCH 5's fallback (job-level `env` setting `GITHUB_JOB`) is doubtful, because default `GITHUB_*` variables are, as far as known, not overridable (not verified here). Pseudocode stops and escalates before commit C if the dry run shows the caller's id.
2. README states the Node floor at lines 31, 162, 174 and 265; SCOPE lists only 31. All four included (AC-17).
3. If GitHub's open-PR list lags after a close, `ci-cache-pr-close` deletes nothing and exits 0 with a note. The AC-26 list comparison would show it.
4. Chosen here, not in ARCH: `expected=arm64,x64` for `latency`; `unknown-job none` for a missing id; exit 2 on an unreadable registry; PASS texts of `ci-cache-usage` and `ci-cache-purge`; internal helper names.
5. `git-fixture.js` must also scrub `GITHUB_JOB` (specified in C8).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nan-032 ADR-001 and related nan-025 and nan-031 decisions; two context_search calls added #6111
- Deviations from established patterns: none

Unimatrix entries consulted: #6221, #6234, #6233, #6020, #6105, #6111, #6128, #6203, #6209, #6227, #6228, #6229, #6232, #6235. #6215 is withdrawn; not fetched, not implemented.
