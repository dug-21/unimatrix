# Decision Register — bugfix #1209

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve root cause and fix (`flavor: latest=false` in both build-container metadata steps + parity test wired into `just ci-selftest`)? | Approved | uni-zero-bugfix | Issue #1209 Expected; architect review (Unimatrix #6445) | Evidenced on v0.13.0/v0.12.0 runs; restores stated expected behavior; no other contract change |
| D-002 | diagnosis | Switch create-container-manifest `:latest` sources from `latest-<arch>` to `${VERSION}-<arch>` in this PR, or separate issue? | In this PR | human | — | Same code under change; a separate session is wasted effort if it is the right fix |
| D-003 | diagnosis | Repoint registry `:latest` (currently v0.13.0 amd64-only)? | No outward-facing action; green v0.13.1 cures it | human | — | Let the patch release repair the registry |
