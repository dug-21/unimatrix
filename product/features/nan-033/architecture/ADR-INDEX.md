# ADR Index — nan-033

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List every ADR for this feature:**
`context_lookup({"category": "decision", "topic": "nan-033", "agent_id": "<your agent type>"})`

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 | 6338 | The lookup step | A separate, time-limited step in the scope job either proves a source (`code=carried`) or ends in a full run; it can never make the check red | active |
| ADR-002 | 6342 | One source rule set | The lookup and both readers share one rule set; a failure on the same code disqualifies, per attempt, unless shown to be older than the source; runs created more than 7 days before are not searched; an incomplete run list proves nothing. Known gap: a hung gate reported as `cancelled` does not disqualify (D-044, #1177) | active |
| ADR-003 | 6339 | Re-runs | A shortened run is valid only in the attempt that chose its source; a run that once started gates stays full; its moment is the scope job's start | active |
| ADR-004 | 6340 | Negative-proof base | Readers use the base the shortened run recorded, after checking it; a base equal to the commit fails | active |
| ADR-005 | 6341 | Cache-key inputs | A `main` push that touches a path in `rust-cache-paths.txt` runs in full; compared with the previous push | active |

## Corrected during design

| ADR | Was | Now | Reason |
|-----|-----|-----|--------|
| ADR-001 | 6276 (then 6282) | 6303 | Wrong job count; alignment W-3: D-017 also changes the macOS scope decision for `product/process-findings/**` |
| ADR-002 | 6281 (then 6293, 6295, 6299, 6302) | 6308 | Risk strategy GAP-1, 2, 3, 5, 6: attempts, missing commits, conclusion classes, status list. GAP-7: a failure without listed gate jobs is placed in time by the attempt's last update. Alignment V-2, V-4, W-4: directions of the readings; a source with a missing commit is refused also with an equal tree id. Design review: D-025 to D-029 (readings accepted), D-030 (7 to 30 day run search dropped, residual recorded) |
| ADR-005 | 6280 (then 6294, 6296) | 6309 | Risk strategy GAP-4: evicted caches, accepted in D-031. Design review: `scripts/ci/model.lock` added (D-024); warning and pin test kept (D-033) |

## Corrected during delivery

| ADR | Was | Now | Reason |
|-----|-----|-----|--------|
| ADR-002 | 6308 | 6328 | D-044, security F-1: records the known gap that a hung gate is probably reported as `cancelled`, not `timed_out` (run 47467633388), and so does not disqualify a source, short of D-027. Rules unchanged; follow-up #1177 |

## Corrected after the merge (retrospective)

nan-033 merged on 2026-12-27 (PR #1172). The notice "takes effect when nan-033 merges" is removed from every ADR below; no decision changed.

| ADR | Was | Now | Also changed |
|-----|-----|-----|--------------|
| ADR-001 | 6303 | 6338 | Measured lookup time (5 to 9 s) instead of the estimate; what real runs showed |
| ADR-002 | 6328 | 6342 | Nothing else; known gap #1177 still open |
| ADR-003 | 6277 | 6339 | Re-run behaviour seen on a real run |
| ADR-004 | 6278 | 6340 | `size-ratchet` also depends on the merge-base (D-045, #1177) |
| ADR-005 | 6309 | 6341 | The merge of nan-033 was the first full run by this rule; saving of changed caches (AC-26) still open |

Other nan-033 documents and code comments cite the older IDs. `context_get` resolves them.

## Corrected ADRs of other features

These belong to nan-025 and nan-031. The lookup above does not list them. Their nan-033 parts are marked `[nan-033]` and are in force since the merge on 2026-12-27.

| ADR | Was | Now | Change |
|-----|-----|-----|--------|
| nan-031 ADR-002 | 6101 (then 6283) | 6343 | Already proven code skips every gate; the compared commit comes only from a proven source; second caller of `t1-range.sh`; allowlist line of D-017 |
| nan-025 ADR-003 | 6080 (then 6287, 6311) | 6346 | `actions: read` for the scope job only, granted by both callers; shortened `main` pushes, except for a Rust or model cache-key change (D-024) |
| nan-025 ADR-010 | 6078 (then 6285) | 6344 | Third green verdict row, marker `CARRIED`, `carry` and `run_attempt` in `t1-gates.json` |
| nan-031 ADR-006 | 6225 (then 6286, 6310) | 6345 | A shortened run on `main` is judged by its source; state `unproven-source`; a block is cleared by a dispatch or by re-running the failed run until it passes (D-029) |
| nan-025 ADR-014 | 6228 (then 6288) | 6347 | `t1-evidence` checks and cites the source of a shortened run; some background wording shortened for the entry size limit |

Checked, unchanged: nan-032 ADR-003 (#6234, cache saves), nan-031 ADR-010 (#6105, stand-in main), nan-031 ADR-003 (#6117, prune), nan-031 ADR-008 (#6229, cache state and time limit), nan-025 ADR-011 (#6081, negative proof), nan-025 ADR-012 (#6020, size limits), nan-031 ADR-001 (#6227, macOS).
