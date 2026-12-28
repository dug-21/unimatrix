# Process findings — bugfix-1207

- [ ] `.claude/protocols/uni/uni-primary-authority.md:65` — the stall backstop fired while the SM was waiting on purpose for a live tester running `just ci-pr`/T1 (false positive, STALLS.md) → when the SM ends a turn to wait, it states "WAITING: {child} alive, running {command}; no resume needed", with a matching rule near `.claude/agents/uni/uni-scrum-master.md:230`. The backstop fires only when the SM's last return names no live child.
- [ ] `context_cycle_review` `coordinator_respawns` detector — counts primary `SendMessage` resumes as respawns (10 flagged) → exclude resumes, count only fresh spawns.
- [ ] Agent shell tooling — `grep` in agent Bash is a ugrep wrapper, not GNU grep, so shell-gate reproductions can mislead → call `/usr/bin/grep` in reproductions (recorded in #6444).
