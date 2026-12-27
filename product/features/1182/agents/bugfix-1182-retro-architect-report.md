# Retro architect: bugfix-1182-retro-architect (#1182, #1183)

## Patterns
- New #6387 "A job that waits for a shared slot must read its inputs after taking the slot, not before" (finding 3; `REBUILD_GATE` already follows it).
- #6359 unchanged: still accurate; write-path `catch_unwind` guidance kept in lesson #6380 to avoid diluting it.
- #2676, #2673 unchanged: still accurate.

## Procedures
- #3549 -> #6386 (eval baseline recording): one directory per snapshot, `snapshot` has no `--db`, `--out` next to `unimatrix.db` is refused, `eval run --configs` (not `--profiles`), skip `profile-meta.json`.

## ADR status
- #6375 (ADR-002 bugfix-1119): validated. Tests fail on old behaviour; two-project start test serves both.
- #6376 (ADR-001 bugfix-1119): validated.
- #6377 -> #6388 (nan-007 ADR-001): known-gap sentence added (coordinator-approved, D-005 precedent); index row added to product/features/1119/architecture/ADR-INDEX.md.

## Lessons (corrected)
- #6371 -> #6380: exact-name cleanup (not glob), staged own file first to keep hnsw_rs `println!` off stdout under stdio MCP, status.
- #6374 -> #6381: path guard is partial (symlink bypass); full fix is DB identity in index metadata (#1190).
- #6361 -> #6382: current ADR IDs; 2^62 headroom instead of checked addition; the fallback must not be able to fail.
- #5272 -> #6384: marked fixed (bugfix-824); retitled; kept still-valid points.
- #6370, #6378: good, unchanged.

## Retrospective findings
- sleep_workarounds (50 vs 8.4): existing #6147/#6253 cover it; process finding below.
- tool_failure_hotspot: `gh issue view --comments` covered by #6183; cargo registry path guess one-off, not stored.
- coordinator_respawns (8): likely SendMessage resumes at checkpoints; not a defect if so.
- Post-gate: docs-only commits. Root cause of the deferred finding 1: the guard identifies an owner by a marker file next to a path; captured in #6381.

## Relationship edges
- Removed #6374 -Supports-> #6376 (lesson reports a checksum limit; it does not validate that ADR).
- Added #6381 -Supports-> #6377: the lesson directly caused the ADR's project-directory clause; anyone revising the guard must read the silent-wrong-results case.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6361, #6376, #6371, #5272, #6378, #6374, #6375, #2661, #2676, #6359; context_search, context_lookup tag bugfix-1182
- Stored: #6387 pattern; corrected #6380, #6381, #6382, #6384, #6386; ADR #6377 corrected -> #6388

Unimatrix entries consulted: #6361, #6371, #6374, #6375, #6376, #6377, #6378, #6370, #5272, #5274, #6359, #2661, #2676, #3549, #6147, #6253, #6183, #5781, #5787
