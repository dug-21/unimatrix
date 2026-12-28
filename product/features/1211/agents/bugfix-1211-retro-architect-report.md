# bugfix-1211 retro: architect

## Patterns
- #6446 -> #6451 (corrected). Rewritten in What/Why/Scope form. The sweep list now covers bare `if grep ...; then fail` checks on files, for the rc-2 case; the security review found gate-credentials-lib.sh:67, which the pipe-only sweep had missed. Also added: what an empty pattern does in each form, the shipped reference fix and test, and how to stub grep rc 2.
- #5258 -> #6452 (corrected). Adds technique 1b, the seam-free variant used here: in a per-case `bash -c` child, set the parent's exact options and override commands with shell functions. This reconciles #5345 (harness never runs with `set -e`) with gates that depend on pipefail. Also adds: a separate TMP/SANDBOX per case (#5616), and a check that the planted secret is absent from output.

## Procedures
- #6436 (current version of #6350): accurate. Its "every merge repeats steps 1-6" and the docs-only shortened run both matched what happened (two re-gates). No change.

## ADRs
- None created. Followed by the fix: #5249 (new failures use exit-1 fail() with distinct messages), #6321 (no token output), #5183 (verify-by-name, untouched). None flagged.

## Lessons
- New: #6453. When deferring follow-ups, classify each item by its failure direction; a deferred false green is H4, not H2 (D-002/D-007).
- Sleep outlier and SM idle: already covered by #6253, which was tagged bugfix-1211 as a recurrence. Not duplicated.

## Edges
- None.

## Process findings
See the final return.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #5258, #5616, #5345, #6439, #5183 relevant; context_search bugfix-1211; #6436, #6253, #6179, #6321, #5249 read
- Stored: #6451 (corrects #6446), #6452 (corrects #5258), #6453 lesson; tag on #6253

Unimatrix entries consulted: #6446, #5258, #5616, #5345, #6350/#6436, #6253, #6147, #6179, #6321, #5249, #5183
