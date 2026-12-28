# Process findings — bugfix-1196

- [ ] `.claude/agents/uni/uni-bug-investigator.md:70`, `.claude/protocols/uni/uni-bugfix-protocol.md:152` and `:507-519` — agents post to a public repo with no disclosure rule → post only what concerns the reported bug, return other security observations to the coordinator, cite #6423.
- [ ] `.claude/agents/uni/uni-security-reviewer.md:129` — posts with `gh pr review`, and a submitted review cannot be deleted → use `gh pr comment` for non-blocking findings.
- [ ] `justfile:56-57`, `scripts/ci/ci-pr.sh:19`, `scripts/ci/infra-smoke.sh:31` — `py-deps` fails on the externally managed system Python, and missing packages show up late in `ci-pr` → use a venv and check at the start; file an issue.
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:566-583`, `.claude/agents/uni/uni-scrum-master.md:230` — the coordinator stopped while a child was still running → triage with the same findings from bugfix-1099, 1119, 1185 and 1195.
- [ ] `.claude/skills/uni-zero-bugfix/SKILL.md` — no rule for a non-blocking macOS check at merge → copy `.claude/skills/uni-zero-delivery/SKILL.md:40`.
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:354-368` — the gate does not compare README/CHANGELOG claims with the code → add the check so wording is settled before T1.
- [ ] `.claude/skills/uni-retro/SKILL.md:395` — `git add` leaves out `DECISIONS.md` and `STALLS.md` (also reported in bugfix-1083) → add both.
