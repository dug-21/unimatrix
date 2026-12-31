# Decision Register — bugfix-1228

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Run #1228 under bugfix protocol? | Yes | human | — | Human invoked /uni-zero-bugfix 1228 |
| D-002 | diagnosis | Approve diagnosis + fix plan (sqlx default-features off, rustls/rand bumps, research lockfiles, rsa lockfile check, setup-python pin, close #1052)? | Approved | human | — | H1 |
| D-003 | diagnosis | rustls target? | 0.23.49 with `#[expect(deprecated)]` on the one call; rerun TLS tests | human | — | Avoids shipping rustls#3520 regression (H4) |
| D-004 | diagnosis | Meaning of "`just deny` passes" | Exit 0 with no rustls/rsa/rand findings; remaining advisories appended to #1076 | human | — | H7 |
| D-005 | diagnosis | ring → aws-lc-rs migration | Separate issue, own H1 decision + ADR | human | — | H2 |
| D-006 | diagnosis | Local Docker image build before merge? | Yes | human | — | Reviewer request; T1 lacks image build |
| D-007 | diagnosis | Workspace | Do the work in a dedicated git worktree for bugfix-1228 | human | — | Human direction |
| D-008 | merge | Security finding 1: rustls 0.23.49 + ring prefers P-384 → HelloRetryRequest, extra RTT per handshake | Accept for this PR; root-cause fix in #1237 (aws-lc-rs); hook latency test before next release #1244 | human | — | H1/H4 |
| D-009 | merge | Security finding 2: aws-lc-sys may link system AWS-LC | Tracked in #1237 | human | — | H1 |
| D-010 | merge | Security finding 3: other release.yml actions on mutable tags | Separate issue #1243 | human | — | H1/H2 |
| D-011 | merge | xfail markers for flakes #1239, #1241 (both reproduce on main) | Leave unmarked; tracked by their issues | human | — | H8 |
| D-012 | merge | Enable Dependabot security updates? | Decide outside this PR | human | — | H2 |
| D-013 | merge | Merge PR #1242? | Approved; squash-merged as 02e9d1c4 | human | — | H6 |
