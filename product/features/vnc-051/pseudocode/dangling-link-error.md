# C10 dangling-link-error: `crates/unimatrix-engine/src/state_dirs.rs` (GH #1204)

## Purpose

Say which link is dangling. Only the error text of `create` changes.

## Functions

```
/// The error for a link at `path` whose target does not exist; `None` for anything else.
pub fn missing_link_target(path: &Path) -> Option<io::Error>:
    lstat(path) is a symlink?                 else None      // also if lstat fails
    std::fs::metadata(path) is Err(NotFound)? else None      // loops and "permission denied" are other errors
    target = read_link(path)?; if relative: path.parent().join(target)
    Some(io::Error::new(AlreadyExists,
        "'{path}' is a link, but its target '{target}' is missing; restore the target or correct the link"))

pub fn create(dir: &Path) -> io::Result<()>:
    build as today
    builder.create(dir).map_err(|e| match missing_link_target(dir):
        Some(clear) -> io::Error::new(e.kind(), clear.to_string())       // the original kind stays
        None -> e)
```

`AlreadyExists` is what `mkdir` reports for a dangling link, so both users give the same kind.

## Users

- `create`: base, data directory and `vector` in `ensure_data_directory`, for the server and every command that calls it. Only the failing case takes the new path.
- C2, step "vector directory": `missing_link_target(&store.vector_dir)` before anything else looks at `vector`, so it is never read as "no index" (FR-35).

## Error handling

Never panics; `read_link` failing after the check gives `None`.

## Key test scenarios

- `ensure_data_directory` with `vector` real, linked, missing, dangling, relative dangling: only the dangling cases have a new text, the kind is the same as before (AC-40).
- A chain whose last link is dangling. A link loop: original error.
- CLI: `export` or `health`, `snapshot --out`, `snapshot --slug`: path and "missing" in the text, nothing written (AC-20).

Size: about 250 lines.
