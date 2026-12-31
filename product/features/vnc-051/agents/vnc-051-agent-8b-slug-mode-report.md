# vnc-051-agent-8b-slug-mode Report: C2 slug-mode

`snapshot --slug` and `--dry-run` work end to end. Nothing is committed.

## Files (uncommitted)
Under `crates/unimatrix-server/`:
- `src/snapshot.rs` (458 lines): `slug`, `dry_run`, option group, help, three-way `run`, `Failure`, D-104 texts
- `src/snapshot/slug.rs` (273, new): `Stage`, `Env`, `Env::for_process`, `run_slug`, execution
- `src/snapshot/plan.rs` (277, new): `plan()` and its checks
- `src/snapshot/plan_output.rs` (97, new): text of the dry run
- `src/snapshot/files.rs`: `undo` quotes with `guards::quote`; a shared directory is recorded once
- `src/snapshot/refusals.rs`, `src/snapshot/index_copy.rs`, `src/client_bundle/{mod,tokens_cli}.rs`: visibility only
- `src/snapshot/slug_tests.rs` (887, new), `src/snapshot/slug_server_tests.rs` (248, new)
- `src/snapshot_tests.rs` (854), `src/snapshot/index_copy_tests.rs` (930), `src/snapshot/files_tests.rs` (one type alias for clippy)
- `tests/snapshot_common/mod.rs` (539), `tests/snapshot_slug_cli.rs` (770)
- `tests/snapshot_slug_refusals.rs` (796), `tests/snapshot_slug_dry_run.rs` (192), `tests/snapshot_slug_index.rs` (352), `tests/snapshot_slug_root.rs` (240), all new

`main.rs` and `main_tests.rs` are unchanged. `DECISIONS.md` is modified in the tree, but not by me.

## Tests
- `cargo test -p unimatrix-server --no-fail-fast`: **5387 passed, 1 failed, 3 ignored**. The failure is the D-106 sweep test, see Issues.
- New and changed snapshot tests: library `snapshot::` 159, CLI 47. Under load, 5 rounds of the CLI files and 40 of the library tests passed.
- `just rust-fmt` and `just rust-clippy` pass. `just size-ratchet-gate` passes, but covers commits only; line counts checked by hand.
- Not run: `just rust-test`, `just ci-pr`, any arm64 run, the image tests.

## Deferred tests, now written
| Item | Where |
|---|---|
| AC-33 case table, both forms on one tree, with success twins | `snapshot_slug_refusals.rs` |
| AC-31, AC-32, AC-35, AC-11, D-087 plain file as `vector` | `snapshot_slug_dry_run.rs` |
| AC-49, D-065, D-070, D-090, D-093 (strace, `sudo -n` on the child only) | `snapshot_slug_root.rs` |
| AC-41 and AC-28 (strace), AC-29 (SIGKILL by strace), AC-15, AC-37, AC-47 | `snapshot_slug_cli.rs` |
| AC-20 for `snapshot --out`, `export`, `health`, `serve`; slug form in the case table | `snapshot_slug_cli.rs` |
| AC-48, 14 cells. The same test run against a binary built at ac711b71 gave the same exit code in every cell | `snapshot_slug_cli.rs` |
| AC-36 `import` -> `snapshot --slug` -> `eval run`; AC-12 to AC-14 outcome table in both modes | `snapshot_slug_index.rs` |
| R-12.7, AC-27, D-049, D-061, AC-02, AC-42 | `slug_server_tests.rs` |

## Issues
1. **D-106, sweep test:** `test_ac14_correlated_sweep_non_vacuous` failed again, in the full run. Evidence for that investigation: test binary run alone, 200 times each, both loops at the same time: merge base ac711b71 **77 failures**, this branch **64**. Same assertion each time I looked: `sweep_tests.rs:318`, "cond.4 ... bit-for-bit". In 25 runs one after another on this branch it failed once. So the merge base has the failure too, and load seems to raise the rate. Cause not investigated, and I did not classify it (H8). The `bridge::tests` hang did not occur.
2. **Harness tests of OVERVIEW.md** (`test_snapshot_slug_round_trip_eval_run`, `test_snapshot_slug_eval_run_after_index_warning` in `suites/test_lifecycle.py`) are not written. The Rust test covers the round trip without a server or MCP.
3. arm64: calls that it lacks have a `?` in the strace filters. Not run there.

## Departures
1. `plan.rs` and `plan_output.rs` are not in the brief: `slug.rs` would exceed 500 lines.
2. Three CLI test files and `slug_server_tests.rs` beyond the plan, for the 1,000-line limit and by subject. The plan allows it for the root tests only.
3. `dry_run` also has `conflicts_with = "out"`. With `requires = "slug"` alone, clap accepted `--out x --dry-run`.
4. D-104: the two older local-mode refusals now report the created directory, or say "nothing was copied".
5. `assume` (C8) ends its error with "nothing was written", as its pseudocode says. The command adds the same line, so `plan.rs` removes the first one. C8 is unchanged.
6. If the owner's switch fails, the text keeps the prefix "configuration error:" of `ServerError`.
7. The free-space lookup follows links at `HOME`; only the archive levels are examined as links.
8. Texts from shared code (dangling link, missing store) print paths as `'path'`, not through `quote`.
9. `reserve` fails if the final name cannot be examined.
10. `Stage` moved to `slug.rs`.

## Tests not written, or different from the plan
- `HOME` unset and empty: only a dry run with a slug that does not exist, because the real home directory is then used.
- Index of another project (R-03.8): only the absence of such a claim is asserted, in every row of the outcome table.
- Exact timestamp targets of AC-10 (c), (e) are tested in-process, with a fixed clock.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries; read in full: #6521, #6542, #6543, #6526, #6527, #6536, #6529, #6020, #6539, #6538
- Stored: entry #6546 "clap: `requires` is skipped when an exclusive ArgGroup already excludes the required argument"
- Stored: entry #6547 "Test fixtures that list a store directory must wait until SQLite removed -wal and -shm"

Unimatrix entries consulted: #6521, #6542, #6543, #6526, #6527, #6536, #6529, #6020, #6539, #6538
