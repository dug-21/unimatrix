# DECISIONS — bugfix-1119 (bundles #1118, #1134)

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Scope of session | Fix #1119 with #1118 and #1134 in one branch/PR, worktree `.claude/worktrees/bugfix-1119` | human | — | Human request at kickoff |
| D-002 | discovery | #1119 approach | Check the files before loading them instead of patching hnsw_rs: validate graph and data files up front (e.g. size/structure check) so bad input returns Err before reaching hnsw_rs | human | — | Human guidance, relayed by coordinator |
| D-003 | discovery | #1119 acceptance bar | Capability N7 done_when: a damage test over graph and data files; every damage variant reaches the boot fallback (empty index + heal), with zero panics, zero process exits, zero aborts | human | capability N7 | Human guidance, relayed by coordinator |
| D-004 | diagnosis | Approve diagnosis + design (architect B1–B7, reviewer N1 + correction) | Approved | human | — | Human approved diagnosis checkpoint as recommended |
| D-005 | diagnosis | Add SHA-256 of both index files to unimatrix-vector.meta | Yes | human | D-003 | Size/structure check alone cannot meet D-003 |
| D-006 | diagnosis | D-003 gap for pre-checksum index files (small value-changing flips accepted) | Accepted (H4/H7); gap closes when one-time re-embed saves checksummed files | human | D-003 | Rejecting them would empty every index on upgrade |
| D-007 | diagnosis | Check-to-read race (file change / read error) can still exit process | Accepted (H4) | human | — | Narrow window |
| D-008 | diagnosis | Save after compaction + one-time per-project re-embed after upgrade (persisted flag) | Yes | human | — | Also repairs already-damaged indexes |
| D-009 | diagnosis | Re-embed a rejected index on first tick instead of ~34h heal | Yes (H2; overlaps #827 — note on #827) | human | — | Faster recovery |
| D-010 | diagnosis | Repair duplicate data IDs in this PR | Yes | human | — | Host index already affected (288/2,858) |
| D-011 | diagnosis | #828 (crash between renames) | Out of scope; note on PR. Crash now yields empty index, not bad load | human | — | Safe failure mode |
| D-012 | diagnosis | Correct ADR #6161; update #6159, #6160, #66, #5695; two new ADRs | Architect-owned; proceed | uni-zero-bugfix | memory: ADR corrections architect-owned | Stale ADR fixes need no human approval |
| D-013 | test | parity-layer2 intermittent failure (test_frozen_rust_hook_precompact_byte_identical_to_ts_client) | Accepted as pre-existing (H8); tracked in #1170 | human | #1170 | Reproduced on pre-fix binary under load (1/25) |
| D-014 | test | Integration coverage for the uncovered areas (#1134 fields incl. graph_rebuild_error, damaged-index boot, first-tick re-embed) | Required; mark the tests `smoke` so they run in T1 and ci-pr (infra-smoke), accepting the longer T1 run | human | — | Human requested T1 coverage |
| D-015 | test | graph_rebuild_error coverage (amends D-014) | Option A: in-process Rust test (forced rebuild failure → compute_report reports error), runs in T1 via rust-test; no real-binary smoke test for this field; no failure hook in the release binary | human | D-014 | Load check removed the only real-binary route; B adds attack surface; D likely non-deterministic |
| D-016 | pre-merge | Correct D-012 Source (independence check) | D-012 stands; for #6161→#6271 the change is a substantive reversal, sourced from human decisions D-004, D-008–D-010, not the stale-ADR memory note | uni-zero-bugfix | D-004, D-008, D-009, D-010 | Reviewer CONCUR with source correction |
| D-017 | pre-merge | Security findings 1–3 (next_data_id at max, orphan temp files on failed save, queued compactions hold entry texts) | Follow-up issue, fix before the release that ships this | human | PR #1181 security review | Low severity; finding 1 is outside the D-003 damage corpus |
| D-018 | pre-merge | Security finding 4 (snapshot uses metadata basename unchecked) | Separate issue | human | PR #1181 security review | Pre-existing, outside diff |
| D-019 | pre-merge | One-time re-embed cost (~71 s/project, sequential; UDS injection paused; timeouts possible at rayon_pool_size=1) | Accepted (H4); state in release note | human | ADR #6301 | Once per project after upgrade |
| D-020 | pre-merge | Merge PR #1181 | Approved (H6) | human | — | All gates and T1 pass |
