# Agent Report: nan-031-agent-arch-rulings (uni-architect, Stage 3a)

Rulings on the 11 questions raised in Stage 3a. Only `architecture/ARCHITECTURE.md` changed. The rulings changed no ADR. The Gate 3b follow-up below corrected ADR-006 and nan-025 ADR-014.

| # | Ruling | Class | ARCH section |
|---|---|---|---|
| 1 | Prune lands after C1; `t1-runs.js` is created at the start of step 2; the four-place pin test lands in step 3; no push between steps 2 and 3 | A | 3 |
| 2 | `c14-opencode` removed from the exception table: it uses no local-only primitive | B, decided in D-044 | 7 |
| 3 | No `latency.json` upload on macOS; the step limits stay at 28 min | A, accepted in D-045 | 2 |
| 4 | macOS registry cells are `{os, node, modes, suites}` | A | 11 |
| 5 | Record uses the head SHA. On a `pull_request` run, evidence skips the manifest SHA comparison and checks `event` and a 40-hex `sha` instead | A, accepted by the human in D-047 | 2, 5 |
| 6 | The record cannot tell unassigned from superseded; limit and rule for nan-029 documented | A | 2 |
| 7 | C8 guards the UDS `before` hooks in `c14-claude` and `c14-codex`; no case lost | A | 7 |
| 8 | The runner fails a file with no static test | A | 8 |
| 9 | Unknown platforms keep `remote` | A | 7 |
| 10 | Names are printed through `esc_path` or `escName`; `gh_escape` is unchanged | A | 4, 5, 11 |
| 11 | AC-18 timeout and step-limit checks are one-time Stage 3c commands | B, decided by the human in D-046 | none |

## Checked

- Scan of the 97 Node test files for the listed primitives: `c14-opencode` matches none.
- `node --test` on an empty file exits 0 (Node 18.20.8). Every one of the 97 files has at least one static test.
- Test repository: equal bases gave equal trees for the merge commit and HEAD. With the branch behind `main`, both differed.
- `gh_escape` and `ghEscape` pass newlines and ANSI codes through.
- macOS `latency-report` took 29 s on arm64 and 67 s on Intel, one run each.

Not proven: behaviour on a real fork PR (E4).

## Open for other owners

- `IMPLEMENTATION-BRIEF.md`: Build Order copy (item 1).
- `pseudocode/`: OVERVIEW waves; settled open points, including the `c14-opencode` one in `suite-modes-runner.md`; fork rule in `run-readers.md`; `escName` for guard hits in `verdict-contract.md`; workflow text checks in `workflow-graph.md` and `macos-workflow.md` (D-046).
- `test-plan/run-readers.md`: RR-07 "other SHA" applies to non-fork runs; add a fork case.
- SPECIFICATION, ACCEPTANCE-MAP, RISK-TEST-STRATEGY: AC-18 proof wording (D-046).
- #1068 post: limit and rule from item 6.

## Gate 3b warnings

- **W-1, `t1-main-status`: A.** ARCH 6 already said "proven scope-skip". ARCH 6 and ADR-006 (#6088 -> #6112) now state that the manifest is part of the proof.
- **W-1, `t1-evidence` on a full run: B, decided by the human in D-049 (accept as built).** ARCH 5 and ADR-014 (#6103 -> #6113) now require an agreeing `t1-gates.json` on full runs. ADR-014 also records the fork-PR exception (D-047). Both ADR indexes updated.
- **W-2: fixed.** `transport-uds` has 42 cases: 33 from before and 9 added by C9. The permitted macOS loss by case name stays 33.

## Correction after the first real macOS runs

- **R-22 limit (class A).** ARCH 2 said `needs` reports unassigned and superseded jobs both as `cancelled`. Job logs show `abandoned` for the unassigned job (run 51500059621) and `cancelled` for three jobs in cancelled runs (51574596223, 51574595595, 51574594779). Sentence corrected; the limit itself stands. ADR-001 (#6094) makes no claim about `needs`, so it and the index are unchanged.

## Two-point fixtures (Stage 3c finding, class A)

- **Policy unchanged:** 2-point fixtures get one build and no loss-rate check. It holds because their only expected seed is inserted first.
- **Claim corrected** in ADR-009 (#6098 -> #6115), ARCH 8 and the ADR index: only the first of two points is always found. New rule: insert the entries a test must find first.
- **Measured** in a scratch program through `VectorIndex::search_filtered`, 100,000 builds per query. Query nearest the first point: first lost 0, second lost 5,926 (5.9%). Query nearest the second: 0 and 0.
- **Fixtures checked:** `all_seeds_deprecated_no_panic`, `proposed_seed_excluded`, `count_losses_detects_five_percent` and `reachability_requires_every_seed` (after e3f264df). None needs its second point. `pipeline_e2e.rs` indexes no vectors.
- **Posted** on #1099, with loss by insertion order for 2 to 50 random points.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing and context_search -- the relevant ADRs; nothing prior on escaping file names.
- Unimatrix entries consulted: #6103, #6078, #6094, #6072, #6086, #6071, #6101, #6088, #6114, #6098, #6061
- Stored: entry #6112 "ADR-006: just t1-main-status is the one answer to 'is main green?'" via context_correct of #6088; entry #6113 "ADR-014: Gate 3c runs just ci-pr and cites a SHA-matched T1 run" via context_correct of #6103; entry #6115 "ADR-009: Timing- and RNG-dependent tests are controlled in test setup" via context_correct of #6098
