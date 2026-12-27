# Decision Register — bugfix-1182 (covers #1182 + #1183)

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Fix #1182 and #1183 separately or together? | One bugfix cycle (bugfix-1182), one branch/PR, covering both | human | — | #1183 says "fix with #1182"; same vector persistence surface |
| D-002 | diagnosis | H1: approve fixes for findings 1–4 as diagnosed (incl. architect amendments)? | Approved | human | #1182 diagnosis comment 8128781181 | Root causes reproduced; #1/#4 narrow accepted input, #2/#3 trust boundary unchanged |
| D-003 | diagnosis | H2: add `snapshot --out` directory guard (refuse active project dirs and any dir holding `unimatrix.db`)? | In scope, same PR | human | #1182 design review 8128879676 | Same function as #4; reproduced live-index truncation and cross-project index replacement |
| D-004 | diagnosis | H4: gaps not fixed here (other `open_vector_index` Err halts all projects; multi-project snapshots share `vector/`; post-read store drops from vector search until heal tick) | File each as a separate GH issue | human | — | Tracked, not shipped silently |
| D-005 | diagnosis | H3: amend ADRs #6301 (pts 1, 5, Consequences), #6329 (pt 6), optional note on #2602? | uni-architect applies narrow amendments as worded in design review | uni-zero-bugfix | memory: ADR corrections architect-owned; #1182 design review 8128879676 | Decisions unchanged; corrects sentences the fix makes false |
| D-006 | pr-review | H1/H4: security finding 1 (`--out` guard misses symlinked other-project `vector/`) — fix now or follow-up? | Follow-up; must fix before release | human | PR #1192 review 6523897094 | Unusual layout; re-gate cost; both reviewers favour follow-up |
| D-007 | pr-review | H4: findings 2–5 and same-project `vector/` sharing gap | Widen #1190 to cover finding 1, finding 4 and same-project gap; one new issue for findings 2, 3, 5; correct `docs/testing/eval-harness.md` (one dir per snapshot) before release; note on #1180 that its 4 eval test failures are fixed here | human | PR #1192 comment 8131099129 | Product reviewer plan |
| D-008 | pr-review | H6: merge PR #1192? | Approved, squash merge, after gate report + register committed, branch current, re-gate note for a6e171e9 | human | — | T1 PASS, gate PASS, security low risk |
