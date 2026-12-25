# bugfix-1084 retro architect report

Agent: bugfix-1084-retro-architect (uni-architect), retrospective mode.

## 1 Patterns
- None new. #6050 already states the store-layer rule (awaited INSERT ... ON CONFLICT on write_pool; never mix drained full-row upserts with direct writes on one row).

## 2 Procedures
- #3561 -> #6147: scope broadened to every agent; CI waits point at #6122 step 6; TaskOutput wording replaced.
- #5406 -> #6148: retired workspace-wide cargo forms replaced by `just`; flake handling deferred to #6122 step 10 and #6145.
- #6122: not drifted (created before this cycle's docs-after-green commit; steps 5 and 10 already cover it). No change.

## 3 ADR status
- #865 -> #6144 (ADR-002 col-020): single awaited `upsert_topic_delivery_counters` on write_pool; Abandoned drift noted as #1086.
- No ADRs created this cycle (bugfix). col-020 has no ADR-INDEX.md; legacy file `product/features/col-020/architecture/ADR-002-idempotent-counter-updates.md` still carries the stale two-step wording.

## 4 Lessons
- #6061 -> #6145: #1099 class extends past pipeline_* (unimatrix-vector persistence self-search failure); ADR-009 #6115 covers only named pipeline fixtures; quarantined #1072/#1077 likely same class.
- #5922 -> #6146: `gh pr view --comments` also fails; `--json comments` works; protocol/agent docs prescribe the failing form.

## 5 Findings
- Protocol docs prescribe the failing `gh ... --comments` (uni-bugfix-protocol.md:370,636; uni-validator.md:188,195,357; uni-zero-reviewer.md:64; `gh pr view --comments` in uni-review-pr, delivery and bugfix protocols). Root cause of the 10 Bash failures.
- Docs-after-green-T1 violated existing #6122 step 5 (procedure created 2026-12-24T18:30Z; register commit 1503075e at 2026-12-25T03:26Z). uni-zero-bugfix skill has no instruction to commit register entries before the final T1.
- T1 not skipping the product/-only commit is expected: scope is the cumulative diff from merge-base (#6122 step 5); "CI tests codebase only" applies to changes that touch no code.

## 6 Edges
- None. Prose citations suffice; no traversal-necessary link.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6050, #6061, #6122, #3561, #5406, #5922, #865, #6115, #6143 relevant
- Stored: #6144 (ADR-002 col-020 correction) via context_correct; #6145, #6146 (lesson corrections); #6147, #6148 (procedure corrections)

Unimatrix entries consulted: #865, #6050, #6061, #6115, #6122, #6143, #3561, #5406, #5922
