# bugfix-1105-retro-architect report (retrospective)

## Stewardship
- #6129 (flush seam): checked. Kept unchanged. Accurate and specific.
- #4340 -> #6136 (corrected): added a precedence rule. Use a completion seam first (#6129 flush, #6131 Arc baseline), and deadline-poll only otherwise, for positive assertions.
- #5933 -> #6137 (corrected): the negative-assertion bullet now prefers a seam over a settle-sleep. The stress recipe adds the forced-delay step.
- #4884: unchanged. It defers to #4340, which now carries the precedence rule.

## Lessons
- #6134 (new): an inline #[cfg(test)] module counts toward its host prod file's size ratchet. Quote the ratchet output; never self-report "clean".
- #6132 -> #6135 (corrected): adds the false-red case, where a missing binary was counted as 100% failures. Also the ARG_MAX glob trap and the `cargo test --no-run` path.
- 2b (stress plus forced delay): already covered by #5933/#6137(d), #4992, #6131. No new entry.
- 2d (SM handoff stalls): already covered by #6125, stored 18:31 the same day, while this session was still running. No new entry.

## ADR status
- #101 (ADR-004, fire-and-forget usage, gaps accepted): still valid. The fix was test-only; diagnosis showed the writes were late, not lost.
- No ADRs created, superseded, or deprecated.

## Findings for the human (protocol/agent-definition; not edited, H9)
1. The bugfix gate check set has no enforcing size rule. Only Gate 3b runs `size-ratchet-gate`, and the ci-pr `size-ratchet` is warn-only. Growth of a baselined file slips through unless the validator reads the warnings.
2. SM stalls are recurrences of #6125. Child notifications go to the primary, and the SM ended its turn on a bare wait for T1 or the tester. uni-scrum-master.md and the bugfix protocol need the durable-artifact background-wait rule.
3. The bugfix tester ran once with no stress or forced-delay run. The bugfix protocol's tester step for flaky-test bugs should require forced-delay and stress evidence.

## Edges
None added. Corrections carried or redirected existing edges.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6129, #6131, #6132, #4340, #4884, #5933, #6125, #6020, #101, #4992
- Stored: entry #6134 "Test-only edits in an inline #[cfg(test)] module grow the prod file's size-ratchet count" via /uni-store-lesson; corrected #6132->#6135, #4340->#6136, #5933->#6137
