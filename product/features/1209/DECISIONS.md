# Decision Register — bugfix #1209

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve root cause and fix (`flavor: latest=false` in both build-container metadata steps + parity test wired into `just ci-selftest`)? | Approved | uni-zero-bugfix | Issue #1209 Expected; architect review (Unimatrix #6445) | Evidenced on v0.13.0/v0.12.0 runs; restores stated expected behavior; no other contract change |
| D-002 | diagnosis | Switch create-container-manifest `:latest` sources from `latest-<arch>` to `${VERSION}-<arch>` in this PR, or separate issue? | In this PR | human | — | Same code under change; a separate session is wasted effort if it is the right fix |
| D-003 | diagnosis | Repoint registry `:latest` (currently v0.13.0 amd64-only)? | No outward-facing action; green v0.13.1 cures it | human | — | Let the patch release repair the registry |
| D-004 | merge | Accept security items as-is: (a) parity test does not catch every way to reintroduce un-gated `:latest` (e.g. raw `latest` tag) and its heading overclaims; (b) pre-release and old-tag re-runs can still move `:latest`? | Accepted | human | — | H4; do not delay v0.13.1 |
| D-005 | merge | Merge PR #1214? | Squash-merged af0266d9 | human | — | H6 |
| D-006 | retro | Correct D-001 Source | Source is the design review, issue #1209 comment 8158740027, not Unimatrix #6445 (pattern entry) | uni-zero-bugfix | Independence check (uni-zero-reviewer) | Reviewer concurred with D-001; citation fix only |
