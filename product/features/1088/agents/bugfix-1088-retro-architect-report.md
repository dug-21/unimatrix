# bugfix-1088-retro-architect report

Retrospective for bugfix-1088 (GH #1088, PR #1094, merged bbe62b50).

## Stewardship review (entries stored this cycle)
- #6051 lesson (credential issued per project must be bound to it): sound, kept.
- #6059 lesson (infra-001 HTTPS fixture skips hide missing coverage): sound, kept.
- #6060 lesson (negative mcp-bridge tests vacuous without UNIMATRIX_PROJECT_ROOT): sound, kept. Its `Supports -> #5869` edge was kept: #5869 defines the silent exit 0 that makes those tests vacuous.
- #6067 pattern (venv on PATH before `just ci-pr`): sound, kept. It recurred in the r2 gate, which points to a tooling fix (process finding 4).
- None was made obsolete by D-006..D-015.

## Stored / updated
- #6155 pattern: CLI writers into the daemon data dir set owner and mode on every file, including pre-existing ones (tokens.lock, config.toml under docker exec umask 0000, model .cache).
- #5132 -> #6156 procedure: find the /data mount with `docker inspect` before sidecar steps; docker exec traps (umask 0000, `-u 0` ownership and config resolution).
- #6157 lesson: repair commands in docs were checked only on the harness's named volume and silently did nothing on a bind-mount host.
- #6158 lesson: check that an issue is open with a fix coming before naming it as the cause of red CI (#1092 had been closed unmerged).

## ADR status
- Validated: #6053, #6056, #6057.
- Flagged, not changed: #6054 (its ownership rule covers only files a writer creates, so the pre-existing root-owned tokens.lock breaks it; correct when #1117 lands); #6058 (says rotation runs by `docker exec` but does not say that a root-owned lock needs `-u 0`, or that `-u 0` may resolve the wrong global config (D-013); correct with #1117).
- ADR-INDEX.md unchanged.

## Edges
None asserted; bar not met.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADRs #6053/#6054/#6056/#6057/#6058, lessons #6051/#6059/#6060, pattern #6067, procedure #5132, #4573, #4682, #5869
- Stored: #6155 pattern; #6156 procedure (corrects #5132); #6157, #6158 lessons
