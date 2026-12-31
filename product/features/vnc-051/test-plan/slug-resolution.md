# Test Plan: C9 slug-resolution

Files: `projects/slug_store.rs` tests, `tests/export_integration.rs` and `tests/import_integration.rs` stay as they are, CLI rows in `tests/snapshot_slug_cli.rs`. Risks: R-13, R-15, R-16. ACs: 04, 05, 30, 39, 48.

## `find_slug_store` (unit)

| State | Result |
|---|---|
| Store with `unimatrix.db` | `Ok`; `base` and `slug` filled; `db_path` and `vector_dir` as before |
| Missing store; directory without a database; dangling link at the store or at `unimatrix.db` | `Refused`, "no store found" |
| Plain file as store | `Refused`, "no store found" (D-057) |
| Directory 0000 | `CannotExamine`, `PermissionDenied`, `store` filled |
| Link loop at `unimatrix.db` | `CannotExamine`, system error |
| Invalid, reserved, `../x` | `Refused`, same text as before |

- The existing 12 tests pass; only assertions on the changed texts differ.
- `resolve_slug_store` returns the same `Ok`/`Err` as before for every row; `From<SlugStoreError>` gives "cannot examine <path>" and the system error.
- Nothing is created: compare the base before and after (`children` helper).

## `--project-dir` in slug mode (CLI: AC-30, R-16.2, D-080)

| Call | Expected |
|---|---|
| No `--project-dir`; one that points to another project | Same source, same archive |
| One that does not exist | Exit 1 in both forms; tree equal; the path is named |

The hash store is missing before and after each run.

## Unknown slug of `snapshot` (AC-04, AC-39)

Exit 1; full resolved path; says that the base comes from `HOME`; does not contain advice to check `--project-dir`. An unregistered slug with a store works.

## `export --slug` and `import --slug` (CLI: AC-48, R-15.3 to .6)

Matrix: 2 commands by 7 states (present, missing, directory without a database, dangling link, unreadable, plain file, link loop).

- **Baseline first:** record exit codes of all 14 cells with the binary before the change (v0.13.2 or the merge base), and write them into the table as constants. Same codes afterwards.
- After each failure: no store, database or output file exists that was not there before. The hash directory may be created (known, #5693).
- Missing: "no store found", full path, `project register`, base from `HOME`, no advice about `--project-dir`.
- Unreadable, link loop: "cannot examine <path>" and the system error. Not present: "no store found", `project register`, `chown`, `chmod`.
- No text says "links into the archive" or "nothing was written".
- Present: `export` gives the marker rows; `import` writes to the named store only.
