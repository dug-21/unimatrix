# Process findings — bugfix-1227

- [ ] `.claude/protocols/uni/uni-primary-authority.md:65` — backstop fires as soon as the SM stops, without checking the child (both STALLS.md rows were such cases per transcripts) → check the child's artifact, last commit and processes first; never tell the SM "do not end your turn" (#6488 rule 2)
- [ ] `.claude/agents/uni/uni-scrum-master.md:230`, `.claude/protocols/uni/uni-bugfix-protocol.md:566-579` — neither covers interim child notifications or waiters; protocol names `TaskOutput`, not available to the SM → cite #6488 rule 1
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:312` — "Wait for T1" gives no command (repeat finding) → cite #6488 rule 3 or add `just t1-wait`
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:124` — Phase 1b requires no compiler check for toolchain bumps → point to #6487 for any `rust_pin` change
- [ ] `.devcontainer/devcontainer.json` — `just`, cargo-nextest, ONNX Runtime not installed; agents built scratch copies (repeat of bugfix-1226) → run `just tools` and `just ort-install` on container creation
- [ ] `packages/unimatrix/test/wire.test.js:157` — `node-package` failed with a `codex` CLI on PATH (tester report, not reproduced) → isolate PATH in the test
- [ ] `.claude/skills/uni-release/SKILL.md:98-140` — step 5 ignores `[Unreleased]` in CHANGELOG.md, so the Rust 1.101 build requirement would miss the release notes → merge that section into the new version; needed before next tag
- [ ] `product/features/nan-025/architecture/ADR-INDEX.md:17,21` — ADR-002 still shows 5983 / "1.89.0", ADR-006 shows 6005 → correction rows for 6479 and 6480
