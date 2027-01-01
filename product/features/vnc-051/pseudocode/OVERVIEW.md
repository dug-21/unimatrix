# vnc-051 Pseudocode Overview

`crates/unimatrix-server/src/` is the root of relative paths. "ADR-nnn" is a vnc-051 ADR, see `../architecture/ADR-INDEX.md` (ADR-002 is #6542, ADR-006 #6536). Items marked **[internal]** are private helpers that the architecture's Integration Surface does not list; everything else uses its names.

## Components

| File | Component | Used by |
|---|---|---|
| `cli-dispatch.md` | C1 `snapshot.rs`, `main.rs`: args, dispatch, local mode, `copy_store` shared by both modes | operator |
| `slug-mode.md` | C2 `snapshot/slug.rs`: `execute`; `plan.rs`: `plan`, free space; `plan_output.rs` (D-107) | C1, which also uses the free-space functions (D-110) |
| `store-protection.md` | C3 `snapshot/guards.rs`: `check`; `resolve.rs`: resolver; `refusals.rs`: refusal texts (D-097) | C2 |
| `files.md` | C4 `snapshot/files.rs`: `Created`, sync, rename | C1, C2, C6 |
| `database-copy.md` | C5 `snapshot/database.rs` | C1 (`copy_store`) |
| `index-copy.md` | C6 `snapshot/index_copy.rs` | C1 (`copy_store`), C2 (plan) |
| `saved-index-check.md` | C7 `unimatrix-vector` | C6, `VectorIndex::load` |
| `server-user.md` | C8 `http/state_owner.rs` | C2, C3 |
| `slug-resolution.md` | C9 `projects/slug_store.rs` | C2, `export`, `import` |
| `dangling-link-error.md` | C10 `state_dirs.rs` | `ensure_data_directory`, C2 |
| `docs.md` | C11 | operator |
| `container-proof.md` | C12 | Gate 3c |

## Data flow

```
main -> snapshot::run(project_dir, &SnapshotArgs)
  --out : run_snapshot -----------> guards for --out, free space (C2) ----+
  --slug: slug::run_slug(.., &Env)                                        |
            plan(): find_slug_store (C9) -> check_caller/assume (C8)      |
                    -> missing_link_target (C10), index files (C6)        |
                    -> guards::check (C3) -> free space                   |
            --dry-run: print Plan, stop                                   |
            execute(Plan): reserve .partial -> check #2 -----------------+
                                                                          v
                 copy_store: IndexCopy::copy (C6, C7) -> write_copy (C5)
                             -> vector_mappings (C5) -> IndexCopy::compare (C6)
            sync -> check #3 -> rename_no_replace -> sync -> print path
  any failure before the rename: Created::undo(cause) (C4); slug mode then adds what became of .partial (C3, D-096)
```

What crosses boundaries:

| From -> to | Data |
|---|---|
| C9 -> C2 | `SlugStorePaths { db_path, vector_dir, base, slug }` or `SlugStoreError` |
| C8 -> C2, C3 | `StateOwner` (uid, gid) |
| C2 -> C3 | `ArchivePaths`, base, owner, `caller_refused`; back: `Vec<Guard>` with "store protection" and "archive permissions" (D-090) |
| C6 -> C7 | metadata text, paths of the copied files; back: `SavedIndex` |
| C5 -> C6 | `Vec<(entry_id, hnsw_data_id)>` or the reason it could not be read |
| C6 -> C1/C2 | `IndexOutcome` |

## Shared types

| Type | Defined in | Notes |
|---|---|---|
| `SnapshotArgs { out, slug, dry_run }` | `snapshot.rs` | clap |
| `Env`, `Stage`, `Plan` | `snapshot/slug.rs` | `Stage` is also passed to `copy_store` |
| `ArchivePaths`, `Guard` | `snapshot/guards.rs` | |
| `Unreadable` | `snapshot/resolve.rs` | re-exported by `guards` |
| `Created` | `snapshot/files.rs` | list of paths this run created; no cleanup on drop |
| `OpenMode` | `snapshot/database.rs` | slug mode passes `ReadOnly` only |
| `RetryPolicy`, `IndexOutcome` | `snapshot/index_copy.rs` | 500 ms / 1 s / 10 s |
| `SavedIndex` | `unimatrix-vector/src/saved_index.rs` | |
| `StateOwner`, `CallerRefusal` | `http/state_owner.rs` | `CallerRefusal` new |
| `SlugStorePaths`, `SlugStoreError` | `projects/slug_store.rs` | two new fields; error new |

Visibility inside `snapshot`: `pub(super)`. New items of C8 and C9: `pub(crate)`.

## Build order

1. C7, C9, C10, C8 (independent). C7's move out of `persistence.rs` is its own first commit, existing tests unchanged.
2. C4, C5, C3, C6. The move of index and database functions out of `snapshot.rs` is a pure move first (`find_vector_files`, `copy_vector_files`, `remove_if_exists` to `index_copy.rs`; `do_snapshot` to `database.rs`), existing tests unchanged.
3. C1: local mode on the shared parts, existing tests pass (four change, see `cli-dispatch.md`). Then C2.
4. C11, C12.

`base` and `slug` of `SlugStorePaths`, `check_caller`, `SavedIndex` and similar have no reader until step 3. Under `-D warnings` a commit in between does not lint clean for the crate-private ones; do not add `#[allow(dead_code)]` that stays.

## Error rules

- Usage errors: clap, exit 2. Everything else: `Err` from `run`, exit 1.
- `main` returns `Result<(), Box<dyn Error>>`, so Rust prints the **`Debug`** form of the error. For a plain `String` error that escapes newlines, `"` and `\`, which would break the multi-line refusals and their repair commands. `run` therefore wraps slug-mode errors, see `Failure` in `cli-dispatch.md`.
- Warnings: `writeln!` to stderr with the result ignored. A closed stderr never fails a snapshot.
- Paths in slug-mode messages and commands go through `guards::quote`, also in `Created::undo`.
- "nothing was written" and the outcome of the cleanup are added by C2, never by a guard (D-096).

## Limits

Production files at most 500 lines, test files 1,000 (#6020). `main.rs` and `main_tests.rs` must not grow. `export.rs` is not modified. No `approved_raises` entry.

## Test and CI files outside the brief's list

- `crates/unimatrix-server/tests/snapshot_slug_cli.rs`, `snapshot_slug_refusals.rs`, `snapshot_common/mod.rs` (D-085).
- `.github/actions/t1-provision/action.yml`, `.devcontainer/Dockerfile`, `scripts/ci/rust-test.sh` (D-088), `scripts/ci/test/quarantine.test.js` (D-093), and the hand-run negative control (D-086): `container-proof.md`.
