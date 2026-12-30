# Decision Register — bugfix-1227 (Rust toolchain 1.89.0 → 1.101.0)

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Run a chore (toolchain bump) under the bugfix protocol? | Yes | human | — | Human invoked /uni-zero-bugfix 1227 |
| D-002 | diagnosis | Pin exact patch (1.101.0) at all sites vs major.minor? | Exact 1.101.0 at justfile, release.yml, both Dockerfiles; `rust-version = "1.101"` | uni-zero-bugfix | Issue #1227 scope; ADR #5983 | Issue names 1.101.0; guard checks major.minor, so behavior unchanged |
| D-003 | diagnosis | Edit protocol/agent/rules files (incl. ones outside issue scope) to say "pinned by `rust_pin`"? | Yes, on the fix branch only; this run's behavior unchanged | human | — | H9/H2 |
| D-004 | diagnosis | Sync packages/unimatrix/protocols mirrors now? | Yes | human | — | Needed for "no remaining 1.89 refs" |
| D-005 | diagnosis | ADR corrections #5983, #6235, #4285 | Correct via context_correct right after merge | human | — | Value change, not contradiction |
| D-006 | diagnosis | workflow_dispatch release.yml on PR branch pre-merge? | No. Dispatch publishes no version/npm/GH release, but pushes `latest-amd64`/`latest-arm64` to GHCR; human rejects any overwrite. arm64 compile/test covered by T1 (build-arm64, rust-test-arm64); arm64 Docker image first built at tag | human | — | No pre-merge publishing |
| D-007 | diagnosis | Close #688 with this PR? | Yes, once `just ci-pr` confirms observe/engine clippy-clean | human | — | 1.101.0 clippy shows no findings there |
| D-008 | diagnosis | toolchain-guard self-test gap + `just rust-test` exit 2 (junit.xml path with external target dir) | One follow-up issue, filed immediately (this session) covering both | human | — | Not investigated here; must not be lost |
