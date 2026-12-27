# Process findings — bugfix-1119

- [ ] `.claude/protocols/uni/uni-primary-authority.md:65` — stall backstop fired falsely: primary can't tell an SM waiting on a live child (tester ci-pr/T1) from a stall → before firing, confirm the child's final report/GH comment exists or no background task is live
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:560-573`, `.claude/agents/uni/uni-scrum-master.md:230` — SM told to wait for completion notifications that route to the primary (#6253); SM ends turn "waiting" → one bounded background wait on the child's report/GH comment, name that task before ending the turn
- [ ] `.claude/agents/uni/uni-scrum-master.md:102` — SM referenced an escalation (options A–D) that never reached the primary → escalation must carry every option and trade-off inline; primary returns any escalation citing options it doesn't contain
- [ ] `.claude/protocols/uni/uni-primary-authority.md:28,38,56` — D-012 cited "ADR corrections architect-owned" for a substantive reversal (#6161→#6271, H3); corrected in D-016 → state the rule covers stale text only; decision-changing corrections cite human D-ids or an ADR
- [ ] `.claude/skills/uni-git/SKILL.md` — commit trailers named the wrong model (branch mixes three trailers) → take Co-Authored-By from your own system reminder, never from git log, spawn prompt or another agent
- [ ] `justfile:56-57` (`py-deps`) — plain pip install fails under PEP 668; first ci-pr exited 2 (≥3 cycles, #6362) → recipe creates/uses a venv; ci-pr checks `import pytest` up front
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:491-493` — merge step ignores branch-up-to-date requirement; merge blocked after a main commit → check `mergeStateStatus`; if BEHIND, re-gate per #6350 (rebase, push, `just t1-evidence` on new SHA), then merge
