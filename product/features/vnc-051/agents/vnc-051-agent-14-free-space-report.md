# vnc-051-agent-14-free-space: free-space check for `snapshot --out` (D-110, D-113)

## Files

- `crates/unimatrix-server/src/snapshot.rs` (478 lines): check in `run_snapshot_inner`, `free_space` parameter, `--out` help, docs
- `crates/unimatrix-server/src/snapshot/plan.rs` (289): `space_refusal` shared by both modes; `bytes_needed(db, vector_dir, index_files)`
- `crates/unimatrix-server/src/snapshot/out_space_tests.rs` (new, 193)
- `crates/unimatrix-server/src/snapshot/slug_tests.rs`: new signature of `bytes_needed` only
- `crates/unimatrix-server/tests/snapshot_slug_refusals.rs`, `tests/snapshot_slug_cli.rs`: one test each
- `CHANGELOG.md`, `README.md` (`snapshot` row), `docs/client-setup.md`, `docs/testing/eval-harness.md`

`main.rs` and `main_tests.rs` are unchanged.

## Tests

`cargo test -p unimatrix-server`: 5395 passed, 0 failed, 3 ignored. `rust-fmt`, `rust-clippy`, `size-ratchet-gate`: PASS.

| New test | Covers |
|---|---|
| `test_out_free_space_limit` | `needed - 1` refused, `needed` accepted, WAL counted, resolved directory asked, also through a linked parent |
| `test_out_space_unknown` | Refused, nothing created |
| `test_out_space_refusal_says_what_was_written` | D-103 text |
| `test_out_that_exists_is_reported_before_the_space` | Order |
| `test_out_disk_that_fills_up` | Real small tmpfs, index and database copy, cleanup, retry |
| `test_out_too_little_space` (CLI) | 64 KiB tmpfs, bare name for `--out`, nothing changed, retry after remount |
| `test_out_with_unsearchable_vector` (CLI) | `vector` mode 0000: exit 0, empty `vector/`, warning. Fails without the D-113 filter (checked) |

## Issues

1. `size-ratchet-gate` compares commits (`<base> HEAD`), so its PASS does not cover these uncommitted changes. Line counts checked by hand: all within 500/1000. Run it again after the commit.
2. D-113 is implemented as in the pseudocode: a file is left out only if it cannot be stat'ed. An index file with mode 0000 in a searchable `vector` can be stat'ed, so its size still counts, although it is not copied. The estimate is then too high, never too low.
3. Departure from the test plan: the bare name for `--out` is tested through the CLI, because changing the working directory in-process would affect other tests.
4. `README.md` was not in the assignment. Its `snapshot` row named the space refusal for `--slug` only.

Nothing was committed.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 11 entries, #6498 relevant; context_search for a similar pattern: none
- Unimatrix entries consulted: #6552, #6020
- Stored: entry #6553 "A size estimate before a copy must skip sources the copy tolerates as unreadable" via /uni-store-pattern

## Update for D-114 ("cannot determine the space needed")

Tests only; no seam or product change.

| New test | Mode | How the size becomes undeterminable |
|---|---|---|
| `test_out_needed_space_unknown` (`src/snapshot/out_space_tests.rs`, in-process) | `--out` | `unimatrix.db-wal` is a link to itself |
| `test_needed_space_unknown` (`tests/snapshot_slug_refusals.rs`, CLI, dry run and real run) | `--slug` | `unimatrix.db` is a link to a file with a 253-character name, so the name of its `-wal` is too long |

Both check the exact system error, that nothing was created, and that the command works once the cause is gone. A looping `-wal` cannot be used for `--slug`: an earlier guard refuses it ("cannot examine ...unimatrix.db-wal"). The first version of the slug test failed for that reason.

`rust-fmt`, `rust-clippy`, `size-ratchet-gate`: PASS (the ratchet compares commits, so not these changes; the files have 214 and 856 lines). `cargo test -p unimatrix-server snapshot`: 216 passed, 0 failed. `--test 'snapshot_slug_*'`: 50 passed, 0 failed (the two runs overlap). The full suite was not rerun, as instructed. Nothing was committed.

Unimatrix: nothing novel to store -- the technique is specific to this test.
