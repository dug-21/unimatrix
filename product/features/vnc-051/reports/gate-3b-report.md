# Gate 3b Report: vnc-051

> Gate: 3b (Code Review)
> Date: 2026-12-31
> Result: PASS (with warnings)
> Code: HEAD 4cf494cb, diff base ac711b71

## Summary

| Check | Status | Notes |
|---|---|---|
| Pseudocode fidelity | PASS | Algorithms and order match; departures listed below |
| Architecture and ADR compliance | WARN | Behaviour follows ADR-001..006 and nan-007 ADR-001; ARCHITECTURE.md component table is stale |
| Interfaces | PASS | Integration Surface signatures present; `Stage`/`bytes_needed` live in split files |
| Test cases vs test plans | WARN | All plan subjects covered, some under other names; two harness tests are Stage 3c |
| Risk coverage | WARN | R-01..R-21 have tests or an image case; AC-19 sidecar gap (W1) |
| Compile, lint | PASS | `cargo build --workspace`, `just rust-fmt`, `just rust-clippy` pass |
| Stubs, unwrap | PASS | No `todo!`, `unimplemented!`, TODO, FIXME; no unwrap/expect in non-test code of the changed modules |
| Security | PASS | Links refused or resolved, exclusive private creation, paths quoted, repair commands limited (D-089, D-098); `just deny` WARN (6 license findings on workspace crates, advisories) |
| Modularity (#6020, PL-10) | PASS | `just size-ratchet-gate` rc=0; largest new production file 406 lines, test file 930; `main.rs` 2420 -> 2403 |
| Stewardship | WARN | All 12 component reports exist with blocks; docs report says "Exempt" with no Queried/Stored |

## Tests run for this gate

| Command | Result |
|---|---|
| `cargo test -p unimatrix-server --lib -- snapshot slug_store state_owner` | 241 passed |
| `cargo test -p unimatrix-server --test 'snapshot_slug_*'` | 25, 6, 3, 8, 5 passed (five binaries) |
| `cargo test -p unimatrix-vector` | 171 passed |
| `cargo test -p unimatrix-engine state_dirs` | 8 passed |

Not run here: `just rust-test`, `just ci-pr`, `just docker-smoke` (Stage 3c).

## Findings

### W1. SQLite deletes existing `<out>-journal` / `<out>-wal` in local mode (no decision covers it)
Reported by cli-dispatch (entry #6545). AC-19 says everything the run created is removed "and nothing else"; `test-plan/cli-dispatch.md` says an existing `<out>-journal`, `-wal` or `-shm` survives. `test_failed_database_copy_is_cleaned_up` proves survival only for a failure before SQLite writes. On success, or a failure during the write, SQLite removes them. The behaviour predates this feature and our cleanup is correct.
Needed before Gate 3c: a DECISIONS.md entry (accept and narrow the AC-19 reading), or refuse an `--out` with existing sidecars (a local-mode change).

### W2. Departures not covered by DECISIONS.md
| Departure | Source | Assessment |
|---|---|---|
| Existing sidecars deleted (W1) | cli-dispatch | Needs a decision |
| New files `snapshot/plan.rs`, `snapshot/plan_output.rs`, not in the brief | slug-mode | Same kind as D-097/D-105; record it |
| New test files `snapshot_slug_{dry_run,index,root}.rs`, `snapshot/slug_server_tests.rs`, beyond D-085 | slug-mode | Test only; record it |
| `--dry-run` also `conflicts_with = "out"` | slug-mode | Needed to meet the spec; no action |
| Free-space lookup follows a link at `HOME` | slug-mode | Follows the archive design; no action |
| Shared-code texts print `'path'`, not `quote` (pseudocode OVERVIEW says `quote`) | slug-mode | Hostile names are unescaped in the dangling-link and "no store found" texts; low |
| Failed user switch keeps the "configuration error:" prefix; `plan.rs` strips the duplicate "nothing was written" from C8 | slug-mode | Text only |
| `reserve` fails if the final name cannot be examined | slug-mode | Stricter; no action |
| Index check errors name the source paths in place of temporary ones | index-copy | Text only |
| `renameat2` without `cfg` (no musl/macOS build) | files | Covered for macOS by D-091; no musl target found in workflows |

Departures covered: D-093, D-095..D-098, D-099, D-102..D-105, D-085.

### W3. Test alignment
- `test_snapshot_slug_round_trip_eval_run` and `test_snapshot_slug_eval_run_after_index_warning` (`suites/test_lifecycle.py`) not written: Stage 3c.
- `test_local_mode_falls_back` replaced by `test_only_local_mode_opens_twice` (D-102).
- R-12.6 (full disk, local mode) is simulated with a file size limit.
- `HOME` unset/empty is tested only as a dry run with an unknown slug; R-03.8 only as absence of the claim.

### W4. Documents
- ARCHITECTURE.md component table and Modularity table omit `plan.rs`, `plan_output.rs`, `index_source.rs`.
- ARCHITECTURE.md "Container proof" still says `release.yml` needs no change (amended by D-099).

### W5. Stewardship
`agents/vnc-051-agent-12-docs-report.md`: block present, "Exempt", no `Queried:`/`Stored:` lines. Not treated as a missing block (documentation agent, consulted entries listed).

## Carried to Gate 3c
- D-106: cause of the sweep-test failure and the `bridge::tests` hang. slug-mode reports the sweep test also failing on ac711b71 (77/200 base, 64/200 branch); not verified here, not classified (H8).
- `just docker-smoke` must be rerun on a clean committed tree (the container-proof evidence is from a dirty tree).
- CI machinery to call out at merge: `t1-provision`, `release.yml` (D-099), `rust-test.sh`, `quarantine.test.js`, Dockerfile.

## Rework Required
None.

## Knowledge Stewardship
- Queried: `context_briefing`; `context_get` #6020, #6521, #6542, #6543, #6526, #6527, #6536, #6529
- Stored: nothing novel to store -- the findings are specific to this feature; the sidecar behaviour is already #6545

---

## Delta review: commit 11cf017d (D-110 free-space check for `--out`, D-113)

> Date: 2027-01-01
> Result: PASS

| Check | Status | Notes |
|-------|--------|-------|
| Pseudocode fidelity | PASS | `run_snapshot_inner` order, D-113 filter, shared `space_refusal`, `bytes_needed(db, vector_dir, names)` match `cli-dispatch.md` and `slug-mode.md` |
| Decisions, ADR-005 #6552, ARCHITECTURE.md | PASS | Same function in both modes; exact amount accepted; both amounts in the error; measured at resolved `--out` directory; after read-only refusals, before `vector/`; D-103 text; no dry run (D-108) |
| AC-42, AC-22 | PASS | Refusal leaves nothing at `--out`, retry succeeds; only `bytes_needed` call sites changed in existing tests |
| Test plan | WARN | All six rows implemented. Bare `--out` name is tested by CLI, not in-process (reported by agent) |
| No stubs / unsafe / unwrap in production | PASS | None added |
| Size ratchet | PASS | `just size-ratchet-gate` on committed HEAD; `snapshot.rs` 478/500 |
| Docs | PASS | CHANGELOG, `--out` help, README, client-setup, eval-harness |
| Stewardship | PASS | agent-14 report: Queried, Stored #6553 |

Tests run: `cargo test -p unimatrix-server --lib -- snapshot::` 164 passed; `--test snapshot_slug_cli --test snapshot_slug_refusals` rc=0. `just rust-test`, `rust-clippy`, `deny` not run here (parallel agent).

Warnings (none blocking):
1. The "cannot determine the space needed" branch (`plan.rs:233`, ADR-005 "either amount", D-061) has no test in either mode.
2. `IMPLEMENTATION-BRIEF.md:66` cites superseded ADR-005 #6527; current is #6552 (D-112).
3. `test-plan/cli-dispatch.md:39` says R-12.6 "still says no pre-check"; it has since been updated.
4. A mode-0000 index file in a searchable `vector/` is still counted, so the estimate can be too high. Matches pseudocode and D-113.

Rework required: none.
