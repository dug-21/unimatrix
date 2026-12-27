# Process findings — bugfix-1081

- [x] `.claude/protocols/uni/uni-bugfix-protocol.md:309` — nothing requires the branch to contain `origin/main` before `ci-pr`, T1 and Gate 3 (size gate failed only on the merged tree) → merge `origin/main` first; repeat if main moves before merge. — fixed: uni-bugfix-protocol.md Phase 3 tester step 2, uni-delivery-protocol.md Stage 3c
- [x] `.claude/skills/uni-review-pr/SKILL.md:86` — merge readiness checks only for conflicts → also require the PR head to contain `origin/main`. — fixed: uni-review-pr/SKILL.md Step 3
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:562` and `.claude/agents/uni/uni-scrum-master.md:230` — a subagent coordinator that ends its turn to await a child reads as a stall (13 respawns, 54 sleep loops) → define a background waiter (Unimatrix #6185).
- [ ] `.claude/protocols/uni/uni-primary-authority.md:65` — the stall message does not say how to wait → add "start a background waiter, then end the turn".
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:128` — design review does not ask what an accepted gap triggers → require trigger, duration and next action; any re-send goes to the human.
- [ ] `packages/unimatrix/test/init-integration.test.js:528` — `claude mcp get` inherits the real `UNIMATRIX_BINARY` and its health check leaks a daemon (related #1054) → pass `fakeBin()` or stop the daemon in teardown.
- [ ] `product/test/infra-001/harness/conftest.py:481` and `scripts/ci/smoke-classify.js:36` — multi-slug server start failure skips tests and the gate passes without showing it (38 passed, 4 skipped) → report skips and warn or fail; file an issue.
