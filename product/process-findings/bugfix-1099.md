# Process findings — bugfix-1099

- [ ] `.claude/agents/uni/uni-scrum-master.md:230`, `.claude/protocols/uni/uni-bugfix-protocol.md:560` — SM stalled twice (STALLS.md); "wait for the completion notification" alone does not cover a child that stops with background work (contradicts #6185) → SM keeps one tracked background wait on the child's issue comment; drop `TaskOutput` references
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md` (tester, Gate 3 prompts) — subagents ended turns "waiting on own background work" → add "do not return until your results comment is posted"
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md` (human checkpoint), `.claude/skills/uni-zero-bugfix/SKILL.md` — reviewer's arm64 pre-merge condition never reached DECISIONS.md and resurfaced after Gate 3 (D-010, D-011) → record each reviewer pre-merge condition as accepted/deferred/rejected at the checkpoint
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:396` — PR opens automatically on Gate 3 PASS, so a later "do not open yet" hold arrived too late → return gate warnings to the primary before opening the PR
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md` (Phase 2 dev prompt) — a moved quarantined test turned T1 red (#6174) → require `just rust-test` before handoff when tests move or are renamed
- [ ] `scripts/ci/infra-smoke.sh:32` — missing pytest deps surface only deep into `just ci-pr` → check prerequisites at the start of `ci-pr`
- [ ] `.claude/skills/uni-git/SKILL.md` — `git push` hung on the VS Code credential helper; `gh pr edit` fails on the Projects-classic GraphQL deprecation → document `gh auth git-credential` and `gh api -X PATCH` workarounds
- [ ] `.claude/skills/uni-review-pr/SKILL.md` — steps assume feature gate reports, `main...HEAD` and a committed reviewer report → state the bugfix variants
- [ ] arm64 (no recipe) — an improvised `docker pull --platform linux/arm64` re-pointed the shared `rust:1.89.0` tag → handle in #1133; pull by digest or use a separate tag
- [ ] T1 duration — 13.5–14.3 min of the 15 min limit; the three sampling checks take about 90 s each → track the margin
