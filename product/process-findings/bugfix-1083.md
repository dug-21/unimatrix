# Process findings — bugfix-1083

- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:149` — "input validation gaps" was read as "no change from the old code" → require listing every field/path the fix makes live; unchanged code is not clearance.
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:353` — Gate 3 has no check for newly live untrusted input → add one.
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:311,562` — no wait command given; the SM's T1 watch looped on `gh run list --commit` (unsupported in gh 2.23.0) with no timeout and could not finish → give the bounded command from #6253, or add `just t1-wait`.
- [ ] `.devcontainer/devcontainer.json:12` — declares the github-cli feature but the container runs Debian gh 2.23.0 → find out why and move to a current gh.
- [ ] `.claude/protocols/uni/uni-primary-authority.md:65` — stall backstop fired on a live child → check child state first; cover waiters outlasting normal T1 time.
- [ ] `.claude/skills/uni-zero-bugfix/SKILL.md:8`, `uni-bugfix-protocol.md:403` — decision register is untracked in the main checkout while the branch commits a copy; repeated manual sync → keep one copy, in the fix worktree once the branch exists.
- [ ] `.claude/skills/uni-retro/SKILL.md:395` — `git add` omits DECISIONS.md and STALLS.md → add them.
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:128-161` — no rule for when ADR corrections are stored; they went live ~16h before merge and two were corrected again → draft in issue comment, store at merge approval.
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:315` — "file issue and xfail" does not fit intermittent failures; none filed until D-011 → file an issue with pass/fail counts, no xfail.
- [ ] `scripts/ci/check-rust-file-size.js:140`, `scripts/ci/size-ratchet/findings.js:111` — `--tighten` rewrites every shrunken entry, lowering untouched files → accept paths or limit to files in the diff (CI change, via issue).
- [ ] `crates/unimatrix-server/src/mcp/tools.rs:5261` — a PASS outcome mentioning "failures" is reported as gate FAIL → read a leading PASS/FAIL verdict first. No existing issue.
