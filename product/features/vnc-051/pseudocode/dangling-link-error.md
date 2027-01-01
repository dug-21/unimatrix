# C10 dangling-link-error: `crates/unimatrix-engine/src/state_dirs.rs` (GH #1204)

## Purpose

Say which link is dangling. Only the error text of `create` changes. Whoever can write to the directory chooses the link's target, so the text must not pass on control characters from it (D-122).

## Functions

```
/// `path` as one shell word, safe to print. Also used by all slug-mode messages, see `store-protection.md`.
pub fn quote(path: &Path) -> String:
    UTF-8 without control characters -> '...' with each ' written as '\''
    else -> $'...' : \' and \\ escaped, printable ASCII as it is, every other byte as \ooo (octal)

/// The error for a link at `path` whose target does not exist; `None` for anything else.
pub fn missing_link_target(path: &Path) -> Option<io::Error>:
    lstat(path) is a symlink?                 else None      // also if lstat fails
    std::fs::metadata(path) is Err(NotFound)? else None      // loops and "permission denied" are other errors
    target = read_link(path)?; if relative: path.parent().join(target)
    Some(io::Error::new(AlreadyExists,
        "{quote(path)} is a link, but its target {quote(target)} is missing; restore the target or correct the link"))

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
- Target with a newline, an escape sequence, a `'` or bytes that are not UTF-8 (D-122): no raw control character in the text of `missing_link_target` and `create`, and the target on one line, in the form of `quote`. The same through `snapshot --slug`, real run and dry run. An ordinary path looks as before: `'<path>'`.
- CLI: `export` or `health`, `snapshot --out`, `snapshot --slug`: path and "missing" in the text, nothing written (AC-20).

Size: 434 lines as built, limit 500 (#6020).
