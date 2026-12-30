# bugfix-1226 retro — uni-architect

## Stewardship (corrected entries #6458–#6471)
- #6462 topic "hook-client-dogfooding" → "hook-client": corrected to #6473 (content unchanged).
- #6471 title "hook-client: pattern" (inherited from #5784) fails the pattern title rule → corrected to #6474 (content unchanged).
- Others conform. #6461 / #6469 / #6474 are multi-trap patterns, not What/Why/Scope; left as is.
- #6469 stale (predates, unchanged): "Both written by init today" (wiring now lib/wire.js + wire-plan.js); "init provisions the plugin only historically; retrieval entry must be wired"; claude-code hooks path cites lib/hook-client/ only.

## Stored
- #6475 lesson: unimatrix JS CLI has no --help handling; `wire --help` / `init --help` run the real write path.
- #6476 procedure: retiring a subsystem's Unimatrix entries (deprecate vs correct, verify by ID).

## ADR status
nan-016: zero active ADRs (#4924–#4928, #5824, #5825 all deprecated). Correct: every ADR decided dogfood install/switchover mechanics; the reusable verify-by-effect content survives as pattern #6464.

## Edges
None.

## Process findings
- `.claude/skills/uni-git/SKILL.md:10` vs `.claude/skills/uni-retro/SKILL.md:393-397` — uni-git says no workflow commits to main; uni-retro pushes retro artifacts to main; post-merge register rows (D-008, D-009) followed that precedent ad hoc → name the retro-artifacts commit as the single exception in uni-git, and in `uni-zero-delivery/SKILL.md:64` + `uni-zero-bugfix/SKILL.md:31` direct post-merge register rows into that retro commit rather than a separate push.
- `.claude/protocols/uni/uni-bugfix-protocol.md:316-317`, `.claude/agents/uni/uni-tester.md:258`, `.claude/protocols/uni/uni-delivery-protocol.md:375-378` — tester self-classifies failures as pre-existing; `uni-primary-authority.md:33` makes that H8 (human) → add "report to leader as H8; primary escalates to human" to each triage block.
- `.claude/agents/uni/uni-zero-reviewer.md:63` — no rule against executing product CLI/scripts on the host; reviewer ran `unimatrix wire --help` and wired the host → add: never run product CLI/scripts against the host repo; read usage from source or use `--dry-run --project-dir <scratch git repo>`.
- `.devcontainer/devcontainer.json:8-13` — `just` not provisioned though CLAUDE.md makes `just` the only CI entry point; tester bootstrapped tools (8 Bash failures) → add a just feature or install in Dockerfile.
- `packages/unimatrix/bin/unimatrix.js:175-226` (product, not process) — no --help/-h handling on any subcommand → file a bug.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- no prior retirement procedure; nan-016 ADRs all deprecated; context_search returns deprecated entries (#5788, #6038, #5194, nan-016 ADRs) without a status marker
- Stored: #6473, #6474 (corrections); #6475 lesson; #6476 procedure. No ADRs.
