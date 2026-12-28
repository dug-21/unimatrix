# Retro architect report: bugfix-1196-retro-architect

PR #1203, squash `000e84ee`. Zero gate failures, zero rework loops.

## ADRs
| ADR | ID | Result |
|---|---|---|
| ADR-002 vnc-009 (limiter structure and bound) | #6401 | Validated: matches `services/rate_limiter.rs` |
| ADR-001 bugfix-1146 (`context_edge` audit row) | #6402 | Validated |
| ADR-009 vnc-015 (`context_edge` design) | #6404 → #6419 | Validated; limit-0 wording corrected per D-008, decision unchanged |

None flagged for supersession. The #6404 row in `product/features/1146/architecture/ADR-INDEX.md` needs the new ID and wording; the edit was returned to the leader.

## Knowledge changes
| Entry | Change |
|---|---|
| #314 → #6420 (pattern) | Limiter key and file location were out of date |
| #6362 → #6421 (procedure) | Named rate-limit variables that do not exist; Python check extended |
| #6350 → #6422 (procedure) | README and CHANGELOG commits run T1 in full |
| #6126 → #6423 (lesson) | Public-repo wording rule now covers the diagnosis phase and committed files |
| #6134 → #6424 (lesson) | Moving inline tests out gives a baselined file headroom |
| #6393 → #6425 (lesson) | Window split recorded; limit-0 wording added as a second instance |
| #6394 → #6426 (lesson) | Removed "until #1196" text |

#6391 reviewed and kept. No new entries.

## Knowledge Stewardship
- Queried: `context_briefing`, plus searches on rate limiting, eviction, file splitting, gateway, disclosure and Python deps. Used #6391, #6393, #6394, #6401, #6402, #6404, #314, #315, #252, #4680, #6126, #6134, #6350, #6362.
- Stored: no new entries; corrections #6419 to #6426 as listed above.
