# Agent Report: nan-033-agent-2-testplan

Stage 3a. Output: `product/features/nan-033/test-plan/` (OVERVIEW.md and c1 to c12). Nothing executed on GitHub, nothing committed.

- All 24 risks and 28 ACs are mapped in OVERVIEW.md. AC-25, AC-26 and the fork PR start are post-merge only.
- Red proof: 32 rule-removal rows, recorded in `testing/red-proof.md` (method in c11-selftests.md).
- Integration: infra-001 smoke only; no new infra-001 test.
- Questions and readings (T-1 to T-4, OQ-P1 to OQ-P5) in OVERVIEW.md; none is open.
- Checked locally (git 2.55, `file://` remote): fetch by SHA of a commit on no branch works; `not our ref` and an unreachable host both exit 128 with different text.

## Rework 1 (gate 3a)

| Finding | Change |
|---|---|
| F-3 | CY-28 (lookup) and MK-10 added; EK-15 expects the same answer |
| F-4 | CY-13: a failing `t1-paths.sh` is a full run, also with `full_proof: true` |
| F-2, test side | EK-11 also with HEAD on the main branch (expectation later set by D-039, below) |
| F-5 | c12: 6 canary branches, named, human approval before the first push; fixture commit P-7 under the ordinary freshness rule. Deletion before checkout was already in S-4 |
| F-1, test side | SQ-12: `completed` with `null` counts; the hedge is removed |
| W-3, W-6, OQ-P3 to P5 | EK-08 unknown base exit 1; CY-12 without a run on `event.before`; CY-29, EK-19; PQ-06 |

## Update for D-038 to D-040

- D-038: T-1 closed; CY-28, EK-15 and MK-10 unchanged.
- D-039: EK-11, record of a `main` run on HEAD not downloadable: exit 1 `main-skip` with "record not downloadable; dispatch T1". The source's record gone stays exit 2.
- D-040: PQ-06 difference closed.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing, context_search -- #6105, #6128, #6249, #4876, #4202, #2758, #6031 and the ADRs applied
- Stored: nothing novel to store -- the proof method is in #6105 and #6128; the checkout trap of S-4 is not yet confirmed on a real run

Unimatrix entries consulted: #6303, #6308, #6277, #6278, #6309, #6283, #6285, #6288, #6310, #6311, #6105, #6128, #6249, #4876; from search snippets only: #4202, #2758, #6031, #5180
