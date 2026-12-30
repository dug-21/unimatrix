# Process findings — bugfix-1226

- [ ] `.claude/skills/uni-git/SKILL.md:10` vs `.claude/skills/uni-retro/SKILL.md:393-397` — "no direct commits to main" contradicted by retro push; primary pushed D-008/D-009 register rows straight to main → name retro-artifacts commit as sole exception; route post-merge register rows into it (`uni-zero-delivery/SKILL.md:64`, `uni-zero-bugfix/SKILL.md:31`)
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:316-317`, `.claude/agents/uni/uni-tester.md:258`, `.claude/protocols/uni/uni-delivery-protocol.md:375-378` — tester self-classifies failures "pre-existing" (H8 per `uni-primary-authority.md:33`) → require report to leader as H8; primary escalates to human
- [ ] `.claude/agents/uni/uni-zero-reviewer.md:63` — reviewer ran `unimatrix wire --help`, which executed real wiring on host → forbid running product CLI/scripts against host repo; read source or use `--dry-run --project-dir <scratch repo>`
- [ ] `.devcontainer/devcontainer.json:8-13` — `just` not provisioned though it is the sole CI entry point; tester bootstrapped tools in scratchpad (8 Bash failures) → add `just` devcontainer feature
