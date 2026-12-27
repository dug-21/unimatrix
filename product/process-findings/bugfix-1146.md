# Process findings — bugfix-1146

- [ ] `.claude/agents/uni/uni-scrum-master.md:102` — SM escalation payload did not reach the primary ("see escalation above") → escalation content must appear in full in the SM's final message, never by reference
- [ ] `.claude/protocols/uni/uni-primary-authority.md:34` (H9) — developer correctly refused a human-approved skill edit relayed via agents → after human approves an H9 edit, the primary applies it directly
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:~333` — SM stalled after verifier PASS (STALLS.md) → on tester PASS, post result and spawn the gate validator in the same turn
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:309,497` — verification ran on a branch 38 commits behind main → merge origin/main before verify; check mergeStateStatus before merge (#6350) — uncommitted edit already exists in main checkout
- [ ] `justfile:56` (py-deps) — `just ci-pr` infra-smoke errored: pytest deps missing → ci-pr depends on py-deps, or tester spawn runs `just py-deps` first
- [ ] `product/features/1146/DECISIONS.md` (D-010) — reversal did not list D-007, whose rationale cited the reversed D-005 → a reversal lists every entry whose Source cites the reversed one
- [ ] Unimatrix server — repeated "pool timed out" on context_get/briefing → file an issue if it recurs next retro
