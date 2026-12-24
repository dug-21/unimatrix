# nan-031-agent-13-macos-abandoned

Unimatrix entries consulted: #6094, #6112, #5789

## Defect
In run 51500059621 no runner took `macos-remote`. `needs` reported `{"result":"abandoned","outputs":{}}`; the jobs API reported the same job as `cancelled`. `t1-macos.js` matched only `cancelled` and `skipped`, so the reason was `unexpected state`. Outcome and colour were already right (missing, red).

## Changed
- `scripts/ci/t1-macos.js`: `abandoned` is handled by row 5, like `cancelled` and `skipped`.
- `scripts/ci/test/fixtures/macos-abandoned-run.json`: `T1_NEEDS` and head SHA, extracted from the job log of that run.
- `scripts/ci/test/macos.test.js`: replays the fixture through `report`; `abandoned` added to the MW-03/04/05/11, MW-09 and property cases.

## Tests
- Against the old script: 2 tests fail (the table case and the real-run case).
- `just ci-selftest`: 360 pass, 0 fail.
- Hook-client size gate: not run, no `lib/hook-client` change. No dependency change.

## Other readers
None needs a fix; none can read `abandoned` as green.
- `t1-verdict` reads `needs`. I set each scope, gating and warn job to `abandoned` in turn, for code and non-code: always exit 1. On a non-code change the text says `ran on a non-code change`, which is wrong for a job that never ran; `cancelled` gives the same text.
- `t1-evidence` and `t1-main-status` read the API, which said `cancelled` here. By reading the code: any conclusion other than `success` blocks (evidence), or reads as `failed` or `incomplete` (main-status).

## Issues
- ARCHITECTURE section 2 (R-22 limit) says `needs` reports unassigned and superseded jobs both as `cancelled`. This run contradicts that for the unassigned case. The record still does not separate them, because the reason text is the designed one. For the architect: correct the sentence, and decide whether the #1068 post should change.
- Evidence is one run. Whether every unassigned job ends as `abandoned` is not known.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADR #6094 read and applied; #5789 gave the per-job log endpoint
- Stored: entry #6114 "GitHub Actions needs.<job>.result can be abandoned when no runner takes the job, while the jobs API says cancelled" via context_store
