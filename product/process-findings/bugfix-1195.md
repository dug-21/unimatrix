# Process findings — bugfix-1195

- [ ] `.claude/agents/uni/uni-scrum-master.md:230` — SM stopped twice "waiting for tester" with no live background child; primary stall backstop fired → before ending a turn to wait, confirm a spawned background child is still running; if none, start the step now.
- [ ] `.claude/agents/uni/uni-architect.md:20-32` (Step 0) — nothing limits the architect to this project's store; it scanned all stores under `~/.unimatrix/` read-only (D-015) → add "Query only this project's store via MCP tools; never read other stores under `~/.unimatrix/`."
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:312` — "Wait for T1 on HEAD" gives no method; 13 `sleep` polls in bug-review; polling rule at `:566-579` covers agents only and names `TaskOutput` (possibly stale) → specify `gh run watch <id>` with `run_in_background` or a Monitor until-loop; extend `:566` to CI runs.
- [ ] `.claude/agents/uni/uni-docs.md:30` (and same Step 0 line in other agents) — `context_briefing` DB pool timeout hit two agents; uni-docs proceeded without retry → retry once after a short pause, then record `Unimatrix unavailable: <error>`.
- [ ] Tester environment — first `just ci-pr` exited 2 (infra-smoke pytest deps missing), passed in scratch venv → tester pre-flight checks infra-smoke Python deps, or `just ci-pr` fails fast with a clear message.
