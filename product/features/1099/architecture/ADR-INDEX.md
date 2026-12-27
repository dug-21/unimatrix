# ADR Index — bugfix-1099

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List every ADR for this feature:**
`context_lookup({"category": "decision", "topic": "bugfix-1099", "agent_id": "<your agent type>"})`

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 | 6274 (was 6159) | Upgrade hnsw_rs to 0.3.5 and rebuild older graphs in the background | Require 0.3.5; `graph_revision` in `.meta`; `load` serves the old graph and a background thread rebuilds and swaps it; one rebuild at a time per process | active |
| ADR-002 | 6169 | Compile anndists with opt-level 3 in the dev profile | Only `anndists`; sampling checks drop from 182 s to 67 s under the 300 s nextest limit; release profile unchanged | active |

## Cross-feature corrections made in this pass

| Entry | Action | Reason |
|-------|--------|--------|
| #63 → #6160 → #6275 (nxs-002 ADR-001) | corrected | Requires `hnsw_rs` 0.3.5 or later; persistence consequences updated (D-001) |
| #180 → #6161 → #6271 (crt-005 ADR-004) | corrected | The crash window after compaction is not harmless (D-001, D-002). Fixed by bugfix-1119: data IDs are never reused |
| #6115 → #6162 → #6170 (nan-031 ADR-009) | corrected | Fixed level seed in 0.3.5: fixtures built once, sampling check varies filler points and fails at 0.5% (D-006). Proof run on the real fixtures: filler noise set to 0.2, limit unchanged |
