# C9 slug-resolution: `projects/slug_store.rs`

## Purpose

One slug lookup for `snapshot`, `export` and `import`, which tells "missing" from "cannot look" (D-048, D-057).

## Types

```
pub(crate) struct SlugStorePaths { pub db_path: PathBuf, pub vector_dir: PathBuf, pub base: PathBuf, pub slug: ProjectSlug }

pub(crate) enum SlugStoreError {
    Refused(ServerError),                                       // invalid slug, or no store
    CannotExamine { store: SlugStorePaths, error: io::Error },
}
impl From<SlugStoreError> for ServerError:
    Refused(e) -> e
    CannotExamine -> Config("cannot examine {db_path}: {error}")     // no repair, no "no store found", no `project register`
```

## Functions

```
pub(crate) fn find_slug_store(paths, raw_slug) -> Result<SlugStorePaths, SlugStoreError>:
    steps 1 to 4 of today's resolve_slug_store, unchanged and in the same order
        (validate_slug; base from data_dir.parent() with the fallback; per_slug_data_dir; name constants)
    store = SlugStorePaths { .., base, slug }
    match store.db_path.try_exists():
        Ok(true)                          -> Ok(store)
        Ok(false)                         -> Refused(no_store(&store))     // missing, or a dangling link, as today
        Err(e) if e.kind() == NotADirectory -> Refused(no_store(&store))   // plain file in place of a directory
        Err(e)                            -> CannotExamine { store, error: e }

pub(crate) fn resolve_slug_store(paths, raw_slug) -> Result<SlugStorePaths, ServerError>:   // signature unchanged
    Ok(find_slug_store(paths, raw_slug)?)

fn no_store(store) -> ServerError::Config(                                 // [internal]
    "no store found for slug '{slug}' at {db_path}: expected the runtime's per-slug store. \
     Run `project register {slug}` and restart. The store base comes from HOME; --project-dir does not select it.")
```

- The funnel still opens no database and creates nothing. Move the module and function docs to `find_slug_store`.
- `ensure_routed_slug` is not touched: its `--project-dir` advice is right, it reads that directory's config.
- `export` and `import` ignore the new fields. They succeed and fail in the same cases: `exists()` was false for every error that is now `CannotExamine`.

## Error handling

`snapshot` turns `CannotExamine` into its own refusal (C2, C3). `export` and `import` print the `From` text.

## Key test scenarios

- Existing inline tests pass; only assertions on the old `--project-dir` advice may change (none asserts it today).
- `find_slug_store` per state: present, missing, directory without a database, dangling link, unreadable (non-root), plain file, link loop.
- `export` and `import` through the binary for the same states: same exit code as before, no file created by the failed lookup, texts of AC-48.
- `base` equals `data_dir.parent()`, `slug` the validated value.

Size: about 440 lines. If the new tests push the file over 500, move the inline tests to `slug_store_tests.rs` first, as a pure move.
