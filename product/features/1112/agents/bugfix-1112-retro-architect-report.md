# bugfix-1112-retro-architect report

Retrospective, PR #1176 (#1112, #1117, #1154).

## Stored / corrected
- #6331 pattern (new): a lock shared by root and the service user: flock the directory itself, not a lock file.
- #6332 pattern (corrects #6261): tokens.lock removed, stderr reporting of corrections, ADR refs updated.
- #6333 lesson (corrects #6291): resolve, check, then ensure; NotFound vs other stat errors (security finding 2).
- #6334 procedure (corrects #6156): readiness polling instead of sleep; named volume + bind mount; planted state; symlink check for documented root commands.
- #6335 lesson (corrects #6157): docs repair commands are privileged code (bugfix-1088 bind mount + bugfix-1112 root chown).
- #6336 lesson (new): question whether privileged-op state must exist before guarding it (design rework #1117).

## ADR status
#6322, #6323, #6320, #6321: valid, match code (LOCK_WAIT 30 s, LOCK_RETRY 50 ms, no tokens.lock in production code). #4581: valid; text predates the stderr WARNING on a successful `health` (documented in #6320); no supersession needed.

## Edges
None asserted.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6322, #6323, #6320, #6321, #4581, #6315, #6316, #6261, #6262, #6263, #6291, #6298, #6156, #6157, #6330
- Stored: #6331 "A lock shared by root and the service user: flock the directory itself" via context_store (pattern); #6336 lesson; corrections #6332, #6333, #6334, #6335
