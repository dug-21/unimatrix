# Decision Register — bugfix-1146 (with #1115)

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Fix #1115 alongside #1146? | Yes — one bugfix session, one worktree/branch, cycle `bugfix-1146`, PR closes both | human | — | user request |
| D-002 | kickoff | Diagnosis checkpoint authority | Escalate to human | uni-zero-bugfix | uni-primary-authority H1 | both issues labeled `security` (audit trail, capability check) |
| D-003 | diagnosis | Approve #1146 and #1115 diagnoses + fix approach | Approved | human | — | H1 |
| D-004 | diagnosis | Audit metadata shape for context_edge | `mode`, `edge_type`, `source_id`, `target_id`, `new_target_id`, `removed[]`, `inserted[]`; additive-only | human | — | — |
| D-005 | diagnosis | Capability for context_cycle_review | `Read` (not Write) | human | — | no caller-supplied content; writes are machine-derived from hook-captured observations; exposure is the read of transcript candidates |
| D-006 | diagnosis | Edit /uni-retro to pass agent_id (H9) | Not needed — dropped | human | D-005 | anonymous already holds Read; SM to verify |
| D-007 | diagnosis | Audit the two unaudited context_cycle_review returns | Out of scope — dropped | human | D-005 | derived machine writes, not knowledge mutations under KI-AUDIT |
| D-008 | diagnosis | Follow-up issue for remaining unaudited/inconsistent paths (H4) | File: context_store/context_correct edges, tick edge mutations, context_edge created_at ms vs s, context_edge skips write rate limit, whether context_cycle should require Write | human | — | — |
| D-009 | delivery | ADR #6057 ("read token can never write") vs D-005 | Accept exception: context_cycle_review's writes (review record incl. precomputed lesson candidates, metrics, auto_close cycle_stop) are machine-derived/integrity defaults; no gating for read tokens. Architect corrects #6057 | human | ADR #6057, #6305 | cycle_review writes no knowledge entries; auto_close maintains DB cleanliness |
| D-010 | delivery | Reversal of D-005: capability for context_cycle_review | `Write`. Supersedes D-005, D-006, D-009; Q1 (#5826 step 8b) moot — read tokens cannot call the tool | human | D-005, ADR #5826, #6057 | tool writes a lesson-learned knowledge entry (write_lesson_learned, tools.rs:4839) and can write cycle_stop |
| D-011 | delivery | /uni-retro calls context_cycle_review as anonymous (lacks Write) — H9 skill edit | Approved: add `"agent_id": "uni-scrum-master"` to the context_cycle_review call in all three uni-retro copies | human | D-010 | do not grant anonymous Write |
| D-012 | delivery | auto_close behavior under Write gate | Accepted as-is; no change | human | D-010 | context_cycle already requires Write; auto_close only closes the same gap |
| D-013 | merge | Security findings 1–3 (unaudited cycle_review returns; context_edge no rate limit + permanent audit row; redirect unchecked old target / inferred source overwrite) | Accepted as-is for this PR; tracked in #1160 (1, 2) and #1013 (3) | human | security reviewer report | H1/H4 |
| D-014 | merge | Merge PR #1184 | Squash-merged as 86cf3f9b | human | — | H6 |
