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
