# bugfix-1185 retro — uni-architect (bugfix-1185-retro-architect)

Unimatrix entries consulted: #6369, #6372, #6389, #6364, #6241, #291, #6279, #4301, #3847, #1372

## 0. Stewardship review (entries from this cycle)
| Entry | Verdict | Action |
|---|---|---|
| #6372 ADR-001 bugfix-1146 (audit row per change) | Matches merged code (`mutate_edge` early return on `change.is_empty()`, no row for rejected/no-op/SQL error) | none |
| #6389 ADR-009 vnc-015 (rate limit, audit, SQL errors) | Matches merged code and `services/gateway.rs` shared window (D-007 wording) | none |
| #6369 lesson (new mutating tools need audit + rate limit) | Limiter bullet said "all write tools share one budget": incomplete, searches/briefings record into the same window | corrected → #6392 → #6394 (second correction fixed a cross-reference) |
| #6364 pattern (audit from RETURNING rows) | Missing the no-op rule; cited deprecated ADR #6304 | corrected → #6395 |
| `product/features/1146/architecture/ADR-INDEX.md` | Rows for 6372 / 6389 / 6368 current | none |

## 1. Patterns
- #6395 (corrects #6364): added rule 7, skip the audit row when every RETURNING list is empty, and test partial changes. No new pattern: #6394's takeaway already is the generic "new mutating MCP tool must call check_write_rate + emit audit" checklist; a separate pattern would duplicate it.

## 2. Procedures
- None. No technique changed.

## 3. ADR validation (flags, nothing superseded)
- **#291 (vnc-009 ADR-002, rate limiter)** drifts from code: says "max tracked callers capped at 1000" (no cap exists; `RateLimiter.windows` grows per `CallerId`, which matters for `agent_id` rotation, #1187), says `HashMap<String, …>` (keyed by `CallerId`), and does not record that search and write share one window. The cap is an unimplemented decision, not wording drift, so I did not correct it. Recommend resolving in #1196 / #1187 design and correcting #291 then.
- **#6389 / #6394** must be corrected when #1196 splits the windows (both describe the shared window as current behaviour).
- **Edge hygiene:** bidirectional `Informs` edges #6389 ↔ #6372 exist (provenance not visible, likely inferred). `Informs` is outside the three-type convention; left untouched. Flag only.

## 4. Lessons
- #6393 (new): size a shared rate limit from its storage key, not from the callers of one check method. Investigator enumerated `check_write_rate` call sites; `check_search_rate` writes the same per-caller map; headroom 39/60 was really 58/60; design review, product review and D-001 reused the figure unchecked.
- #6394 (corrects #6369): states the shared window, default thresholds, cross-agent exhaustion, and to count searches in headroom until #1196.
- Hotspots (context_load 101 KB, Bash 11 failures, 5 sleeps): covered by existing #1372, #3810, #3847; nothing new stored.

## 5. Edges
- None asserted. #6393 → #6389 fails the traversal-necessity test (#6389 already states the consequence). Carried edges on #6394 (Supports → #6372, #6389, #6307, #6289) unchanged.

## 7. Process findings (not stored)
1. **Stall: tester completion routed to the primary.** `.claude/protocols/uni/uni-bugfix-protocol.md:568-579` tells the SM to launch `uni-tester` with `run_in_background: true` and wait for the notification. The SM is itself a subagent: when it ends its turn to wait, control returns to the primary, and the child's completion was delivered there (STALLS.md 2026-12-27T21:54:57Z); the SM idled until the backstop resumed it. Proposed fix: SM spawns child agents in the foreground (blocking), keeping `run_in_background` for Bash only; or state that the SM must not end its turn while a child is pending. Needs human approval (protocol edit).
2. **Missing pytest deps not caught up front.** First local `just ci-pr` ran without `scripts/ci/requirements-infra.txt` installed; `infra-smoke`, `negative-proof` and the suites stopped before testing, costing a full rerun (negative-proof alone 716 s). `scripts/ci/tools-check.js` checks only just/nextest/deny. Proposed fix: tools-check (or `scripts/ci/ci-pr.sh` preflight) fails fast with "run `just py-deps`" when the infra requirements are not importable. CI machinery: file as an issue.
3. **Design-review prompt does not ask for capacity re-derivation.** `.claude/protocols/uni/uni-bugfix-protocol.md:140-150` item 4 ("Missing constraints") covers caps but not budgets the fix joins. Proposed addition: "If the fix adds a caller to a shared limit, quota or budget, list every path that records into it (read the counting structure) and re-derive any headroom figure from the investigator." Needs human approval.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- returned #6369, #6372, #6389 from this cycle plus prior hotspot lessons (#3810, #1372, #3847); lookup by tag bugfix-1185 found no other entries
- Stored: #6393 "Size a shared rate limit from its storage key, not from the callers of one check method" (lesson); corrected #6369 → #6394 (lesson) and #6364 → #6395 (pattern). No ADRs created or superseded.
