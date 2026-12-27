# Agent Report: nan-033-agent-1-pseudocode

Stage 3a, GH #1156. No blockers. Nothing committed.

## Files

In `product/features/nan-033/pseudocode/`: `OVERVIEW.md`, `c1-workflows.md`, `c2-lookup-entry.md`, `c3-rule-set.md`, `c4-run-access.md`, `c5-path-questions.md`, `c6-verdict.md`, `c7-evidence.md`, `c8-main-status.md`, `c9-allowlist.md`, `c10-process-text.md`, `c11-selftests.md`, `c12-proof.md`. Components covered: C1 to C12.

## Wave order

| Wave | Components |
|---|---|
| 1 | C4, C5, C9 with its SC-19 line; start the C11 `gh` stub |
| 2 | C3 |
| 3 | C2, C6, C7, C8 |
| 4 | C1, which switches the feature on |
| 5 | C10 and the rest of C11 (each test file is written with the component it covers) |
| 6 | C12 |

Must land together: C1 to C8, with C1 never pushed before the others. All scripts are planned under 300 lines.

## Open questions

| # | Question | Default used |
|---|---|---|
| OQ-P1 | Only `latency` was re-run: the source's record says attempt 1, the live attempt is 2. No source says whether that counts | Accept, in the lookup and both readers |
| OQ-P3 | Readers list runs "until now" by the local clock; a slow clock can hide the newest failures | Local clock, as ADR-002 says |
| OQ-P4 | Cold-cache warning when no run exists on `event.before` | No warning |
| OQ-P5 | `negative-proof-scope.sh` would print unusual file names raw and escaped, not in git's quoted form. Is that unchanged output? | Yes; only those `path:` lines differ |

OQ-P2 is closed: a `t1-paths.sh` error in the lookup is a full run (ADR-002, ARCHITECTURE section 6). OQ-P1 agrees with test plan T-1.

## Notes for implementers

- C2: in a local test, `timeout --kill-after` alone left TERM-ignoring grandchildren running. The wrapper also kills the process group.
- C4: `spawnSync` timeouts need `killSignal: 'SIGKILL'`; with the default signal a 0.5 s limit took 4 s.
- C3: `fetchCommits` also takes `gh`, for the error policy. A run's status is checked before its content; only the printed reason can change.
- C10: both current lines match the brief.
- C9: a text search of the code and CI directories found no reader of `process-findings`.

## Gate 3a rework 1

| Item | Change |
|---|---|
| F-1 | c3: `finished` is `status === 'completed'`; a completed attempt without a conclusion counts unless every gate is `skipped` |
| F-2 | c7: record of the run on HEAD not downloadable is exit 2 naming the dispatch, off and on the main branch. On the main branch this replaces exit 1 `main-skip` for a scope-skip whose record is gone; no existing test covers that. c8: same exit 2, dispatch added to the message |
| F-5 | c12 follows the test plan's step ids: branch deleted before checkout, CAN-2, S-6, S-7, captured fixture, six branches; P-2 to P-6 listed as not repeated, with reason, under the existing #6105 rule |
| W-1, W-2 | c11: 500 line cap, `testing/red-proof.md` |
| W-3 | c7 states it: unknown recorded base is exit 1, unreachable remote is exit 2 |
| W-4 | c4: `manifest()` reads only a regular file of at most 1 MiB |
| W-5 | Kept and declared: `fetchCommits(shas, gh)`; the architecture's signature has no place for the error policy |
| W-6 | c2 lists the scenario; the test case is the tester's |

F-3 and F-4 are the tester's. c2 lists the F-4 scenario too.

## Knowledge Stewardship

- Queried: mcp__unimatrix__context_briefing, plus pattern and lesson searches -- the nan-033 and amended ADRs, and #6128 (canary method)
- Deviations from established patterns: none

Unimatrix entries consulted: #6020, #6105, #6117, #6128, #6234, #6277, #6278, #6283, #6285, #6288, #6303, #6308, #6309, #6310, #6311
