# Process findings — bugfix-1185

- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:568-579` — SM spawns the tester with `run_in_background: true`; as a subagent, the SM's background child completion routed to the primary, so the SM idled (STALLS.md, 1 firing) → SM spawns child agents in the foreground (protocol edit, needs human approval)
- [ ] `scripts/ci/tools-check.js` — checks only just/nextest/deny; first local `just ci-pr` ran without `just py-deps` packages, infra gates failed before testing and forced a full rerun → fail fast with "run `just py-deps`" (CI script change — via issue)
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:140-150` — design-review prompt doesn't require enumerating every path that records into a shared budget or re-deriving the investigator's headroom figure; 39/60 estimate was really 58/60 (lesson #6393) → add both to the reviewer checklist (protocol edit, needs human approval)
