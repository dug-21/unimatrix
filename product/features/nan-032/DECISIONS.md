# nan-032 — Decision Register

Feature: T1 linux-arm64 test job + drop EOL Node 18/20 (GH #1133). Related: #1066, #1080 (nan-031).

**Definition of Done:** A codebase-touching PR cannot reach a green `t1 / t1-verdict` unless the linux-arm64 build and gating suites pass (D-011), and every T1 job tests only supported Node versions (22, 24). Docs-only PRs still skip T1. `just t1-evidence` cites the arm64 run.

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | design | Feature id | `nan-032` (Nanoprobes, next free id), tracks GH #1133 | human | — | CI is Nanoprobes phase |
| D-002 | design | Which T1 jobs run on arm64 | Arch-sensitive jobs: `build` (arm64 server binary), `rust-test`, `infra-smoke`, `init-temp-home`, `node-wiring-local`, `parity-layer2`, `contract`, `negative-proof`, and arm64 cells of `node-hook-client`, `node-package`, `node-wiring-e2e`, `latency`. Arch-independent jobs (fmt, clippy, deny, toolchain-guard, size-ratchet, ci-selftest, inference-sites, node-audit) stay x64-only | human | — | Accepted proposal |
| D-003 | design | Remote mode on arm64 | Only where T1 already runs remote suites; new remote suites stay in #1066 | human | — | Accepted proposal |
| D-004 | design | Machine-readable platform-support declaration file | Out of scope. Support model is fixed and small: Linux (x64 + arm64) supports the entire platform; macOS/Windows support the Node client (remote) only. Encode directly in workflow | human | — | Human: scope is small enough not to need a declaration |
| D-005 | design | arm64 verdict | arm64 failures fail `t1 / t1-verdict` (required, not advisory); `just t1-evidence` reports arm64 results distinctly | human | — | Accepted proposal |
| D-006 | design | Trigger | Reuse existing `scope` codebase-path gate unchanged; docs-only PRs skip T1 incl. arm64 | human | — | nan-031 rule |
| D-007 | design | Out of scope | `release.yml`, T2, new macOS/Windows test coverage | human | — | Accepted proposal |
| D-008 | design | Node 18 / 20 (EOL) | Drop both. `engines` → `>=22` in `packages/unimatrix` and `packages/unimatrix/opencode-plugin`; Node test matrices → `['22','24']`; single-version pins → `'24'`; applies to `t1-jobs.yml` and `t1-macos.yml` | human | — | Both EOL (18: 2025-04, 20: 2026-04) |
| D-009 | design | Fold Node drop into nan-032 or separate issue | Fold into nan-032 | human | — | Same files; new arm64 cells must not inherit dead versions |
| D-010 | design | Runner cost of arm64 on every codebase PR | Accepted | human | — | No objection raised to proposal |
| D-011 | design | OQ-1: D-005 scope vs report-only `latency` | D-005 applies to gating suites; DoD reads "gating suites". arm64 `latency` stays report-only | human | scope-review | Clarifies D-005 |
| D-012 | design | OQ-2: `latency` Node version | Keep single cell at `22`; recorded exception to D-008 single-pin rule | human | scope-review | Refines D-008 |
| D-013 | design | OQ-3: macOS wiring suite Node 20 → 22 | Replacement, not new coverage (D-007 unaffected); recheck leg-22 step limits | human | scope-review | — |
| D-014 | design | OQ-4: user docs Node floor | Update "Node.js >= 18" in `README.md` and `docs/client-setup.md` to >= 22; add release note for 18/20 drop | human | scope-review | Follows D-008 |
| D-015 | design | OQ-5: arm64 surfaces product defect | Separate bugfix, blocks nan-032 unless trivial; no quarantine to reach green | human | scope-review | — |
| D-016 | design | Target capability | Add SCOPE section: PL-SHIP (partial), open clauses → #1065, #1067 | human | scope-review | Reviewer rec 1 |
| D-017 | design | Cache capacity | Add risk: Actions cache 11.36 GB vs 10 GB default; arm64 may run cold | human | scope-review | Reviewer rec 3 |
| D-018 | design | Devcontainer Node | Pin devcontainer Node to 24 (currently 18.20.8) | human | scope-review | Reviewer rec 4 |
| D-019 | design | arm64 runner unavailable | SCOPE states the behavior when no arm64 runner is assigned | human | scope-review | Reviewer rec 5 |
| D-020 | design | arm64 dry run | First delivery step: run existing recipes once on arm64 from a throwaway branch | human | scope-review | Reviewer rec 2 |
| D-021 | design | PR #1136 (HNSW unquarantine) ordering | Merge before nan-032 delivery if ready | human | scope-review | arm64 should test real HNSW suite |
| D-022 | design | Housekeeping | Label #1133 `goal:platform`; comment on #1066 that T1 arm64 moved to nan-032 | human | scope-review | Done by uni-zero-design |
| D-023 | design | HD-1: "trivial" arm64 defect threshold | Accept design definition (one shipped file, ≤10 lines, plus stated conditions) | human | design-review | Refines D-015 |
| D-024 | design | HD-2: AC-20 closure + merge method | AC-20 closes after merge; merge by **rebase** (arm64 and Node changes separately revertible) | human | design-review | Reviewer rec |
| D-025 | design | HD-3: dry-run mechanics | Approve seven throwaway branches + one draft PR canary; after a fix, repeat only affected suites | human | design-review | Refines D-020 |
| D-026 | design | HD-4: devcontainer rebuild | Rebuild/verification of the devcontainer is NOT in nan-032; human takes it as a follow-up item. D-018 pin edit stays in scope; no AC requires a rebuilt devcontainer | human | design-review | Human declined mid-feature rebuild |
| D-027 | design | HD-5: arm64 Node suites shape | Separate `-arm64` job ids | human | design-review | — |
| D-028 | design | HD-6: evidence passes with unfinished arm64 `latency` | **Declined.** Wait or re-run; ADR #6215 withdrawn, #6211/#6212/#6214 corrected | human | design-review | Preserves Gate 3c evidence rule |
| D-029 | design | HD-7: warm-run definition | Warm only when both builds are warm | human | design-review | — |
| D-030 | design | HD-8: time budget (AC-12) | 15 min for ordinary warm runs; 20 min ceiling for runs executing full `negative-proof`; over ceiling fails AC-12 | human | design-review | Refines AC-12 |
| D-031 | design | HD-9: additions beyond scope | Accept runner-arch assertion, `openssl` check, no Rust cache saves on `canary/*`; `openssl` check exempt in `scope` and `t1-verdict` jobs | human | design-review | Docs-only PRs cannot go red |
| D-032 | design | HD-10: fork-PR path unprovable pre-merge | Accept gap | human | design-review | — |
| D-033 | design | `openssl` check in `macos-status` (Linux job in `t1-macos.yml`, runs on docs-only changes) | Exempt, same as `scope` and `t1-verdict` | uni-zero-design | D-031 | D-031's purpose: docs-only PRs cannot go red |
| D-034 | design | x64 `t1-dev` cache likely holds no compiled deps | File separate issue; out of nan-032 | uni-zero-design | D-007; design-review comment #1133-8083330921 rec 5 | Not in scope; no H2 expansion |
| D-035 | design | Actions cache capacity vs AC-12 (11.36 GB / 10 GB limit) | Add to nan-032: (1) one-time purge of every Actions cache whose ref is not `main` or an open PR's branch, before AC-12 is measured; (2) a workflow that deletes a PR's caches when the PR closes; (3) evidence records cache size and entry count before purge, after purge, and after merge. #1140 stays separate | human | post-sign-off | Raise AC-12 hit chance; stop `main` evictions |
| D-036 | design | Q-1: fork PRs save no Rust cache | Accept; fork PRs still restore from `main`'s cache | human | D-035 rework | Cleanup cannot delete fork caches; 0 fork PRs in last 300 |
| D-037 | design | Q-2: AC-26 exceptions | Accept: fork PRs (read-only token) and PRs closed with merge conflict (no run) excluded from AC-26; no `pull_request_target` | human | D-035 rework | Avoids H1 widening; one-time purge covers leftovers |
| D-038 | delivery | E-1: purge list includes `bugfix/1121-purge-safety` (in work, no PR; 3 entries, 0.95 GB) | Apply the purge as listed; do not hand-exempt any ref | uni-zero-delivery | D-035; brief Constraints ("a branch in work without an open PR runs cold once") | D-035 keeps only `main` and open-PR refs; cost is one cold run, already accepted |
| D-039 | delivery | E-2: `test_panic_in_rebuild_keeps_old_graph` fails on arm64 (forces panic via non-unit vectors, which only x86 `DistDot` rejects) | Class "test fault, same assertion strength": apply the agent-4 patch (panic via `max_elements: usize::MAX`; Outcome/flag assertions unchanged, adds old-graph-answers check) as its own commit before C | uni-zero-delivery | SPEC "Failure classes"; D-015; D-023 | No skip, quarantine or loosened assertion; panic still inside the rebuild `catch_unwind` |
| D-040 | delivery | E-3: arm64 `DistDot` returns 0 for non-unit-length vectors where x86 panics (Unimatrix #4277); D-015 blocker or gap? | Not a blocker. File a separate non-blocking issue; list as accepted gap in the merge recommendation | human | — | No product path shown to hit it; existing behaviour |
| D-041 | delivery | E-4: `test_import_slug_live_pid_hard_errors_no_vector_write` failed once in `rust-test-arm64` on commit D (#1143; `/proc/<pid>/cmdline` read right after fake-daemon spawn) | Option (a): fix in nan-032 as its own commit, class "test fault, same assertion strength" — `spawn_fake_daemon` waits (bounded) until `is_unimatrix_process(pid)`; assertions unchanged; closes #1143. Precondition: the failure is shown in the real test first; if the cause cannot be shown, return to primary (unexplained = not trivial; re-run-as-pre-existing is H8) | uni-zero-delivery | SPEC "Failure classes"; D-015; D-039 | Not a skip, quarantine or loosened assertion; same flake would redden canaries and warm runs |
