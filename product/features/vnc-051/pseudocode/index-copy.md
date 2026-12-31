# C6 index-copy: `snapshot/index_copy.rs`

## Purpose

Copy the saved index so that the result loads, or leave `vector/` empty and say why (ADR-004). Same code in both modes. The source is written by a running server without a lock: three renames, metadata last.

## Types

```
pub(super) struct RetryPolicy { every, settled_after, give_up_after: Duration }     // Default: 500 ms, 1 s, 10 s
pub(super) enum IndexOutcome { Kept { verified: bool, searchable: usize, listed: usize }, Unusable(String), NoIndex }

// [internal]
pub(super) struct IndexCopy<'a> { source: &'a Path, target: &'a Path, retry: &'a RetryPolicy, spent: Duration, state: State }
enum State { Copied { saved: SavedIndex, from: SourceSet }, NoIndex, Unusable(String) }
#[derive(PartialEq)] struct SourceSet { metadata: Result<String, String>, files: Vec<(String, u64 len, mtime, ino)> }
enum CopyError { Damage(String), Fatal(Box<dyn Error>) }        // Fatal: unsafe source file, or a failed write
```

`spent` counts time in retry loops of both phases, not the `VACUUM INTO` between them. The first attempt always runs to its end; the limit decides only about another one.

## Source checks (also used by the plan)

```
pub(super) fn find_files(vector_dir: &Path) -> Result<Vec<String>, String>:       // Err only for unsafe files
    meta: lstat(vector_dir/unimatrix-vector.meta)
        NotFound -> Ok([])                                  // never saved
        Ok, not a regular file -> Err("vector file '<path>' is not a regular file")
        other error -> Ok([meta name])                      // damage, found again by the copy;
                                                            // also NotADirectory: `vector` is a plain file
    text = read_to_string(meta); Err -> Ok([meta name])
    names_other_directory(text) -> Err("the 'basename' in '<path>' names a file outside the index directory")
    basename = saved_basename(text); Err -> Ok([meta name])
    for "<basename>.hnsw.graph", "<basename>.hnsw.data": lstat
        regular file -> add; not regular -> Err(as above); NotFound -> skip; other error -> skip
    metadata name last
```

Keep the words "basename" and "not a regular file": existing tests assert them.

## Phase 1: `copy`, before the database

```
pub(super) fn copy(&mut self, created) -> Result<(), Box<dyn Error>>:
    if find_files(source)? is empty: state = NoIndex; return     // only NotFound gives an empty list
    state = self.copy_until_good(created)?

fn copy_until_good(&mut self, created) -> Result<State, Box<dyn Error>>:
    loop:
        from = read_source()?                               // unsafe -> Fatal
        match self.attempt(&from, created):
            Ok(saved)             -> return Copied { saved, from }
            Err(Fatal(e))         -> return Err(e)
            Err(Damage(reason))   -> remove_copy(created)?
                                     if !self.wait_for_change(&from, stop_when_settled = true)?:
                                         return Unusable(reason)

fn wait_for_change(&mut self, from, stop_when_settled) -> Result<bool, Box<dyn Error>>:
    quiet = 0
    loop:
        if spent >= give_up_after -> false
        if stop_when_settled and quiet >= settled_after -> false
        sleep(every, at most what is left); spent += slept; quiet += slept
        if read_source()? != *from -> true
```

Add the time of repeated attempts to `spent` as well, so that a source that changes on every attempt ends at the limit.

### One attempt

```
fn attempt(from, created) -> Result<SavedIndex, CopyError>:
    text = from.metadata or Damage("cannot read the index metadata: ..")
    basename = saved_basename(text) or Damage
    for name in graph, data that exist in `from`:
        copy_file(source/name, target/".<name>.snapshot.tmp", created)?
    saved = SavedIndex::check(text, tmp graph, tmp data, &VectorConfig::default()) or Damage(e)
    if !saved.verified() and read_source() != *from: Damage("the index files changed while they were copied")
                                                            // no checksum could show a mix of two saves
    if saved.points() == 0: created.remove(tmp graph, tmp data if made)     // stale files of an earlier save
    write text to target/".unimatrix-vector.meta.snapshot.tmp" (created.file)      -> failure is Fatal
    created.rename(tmp -> name) for graph, data, metadata last                       -> failure is Fatal
    Ok(saved)

fn copy_file(src, dst, created):
    f = open(src, read, O_NOFOLLOW | O_NONBLOCK)
        ELOOP -> Fatal("not a regular file"); other error -> Damage("cannot read '<src>': ..")
    f.metadata() not a regular file -> Fatal                // replaced after the check
    out = created.file(dst)                                 -> error is Fatal
    copy_stream(&mut f, &mut out)                           // both errors get the path here: src or dst

fn copy_stream(from: &mut impl Read, to: &mut impl Write) -> Result<(), CopyError>:      // [internal] test seam
    loop: n = from.read(buf): Interrupted -> again; Err(e) -> Damage(e); 0 -> return Ok
          to.write_all(buf[..n]): Err(e) -> Fatal(e)        // not std::io::copy: it hides which side failed
```

`remove_copy(created)`: `created.remove` for metadata first, then graph, data and temporary files. So `vector/` never holds two copies (D-051). A failed removal is fatal.

## Phase 2: `compare`, after the database

```
pub(super) fn has_copy(&self) -> bool                       // state is Copied

pub(super) fn compare(mut self, mappings: Option<Result<Vec<(u64, u64)>, sqlx::Error>>, created)
        -> Result<IndexOutcome, Box<dyn Error>>:
    NoIndex -> NoIndex;  Unusable(r) -> Unusable(r)
    mappings Err(e) -> remove_copy; Unusable("cannot read vector_map from the database copy: {e}")
    listed = mappings.len()
    loop:
        Copied { saved, from } = state
        searchable = saved.searchable(mappings.clone())
        if listed == 0 or searchable > 0:
            return Kept { verified: saved.verified(), searchable, listed }
        // Consistent, but nothing is searchable: the server may be about to save a compacted index.
        if !self.wait_for_change(&from, stop_when_settled = false)?:
            remove_copy; return Unusable("none of the {listed} entries can be found in the saved index")
        remove_copy
        state = copy_until_good(created)?;  Unusable(r) -> return Unusable(r)
```

The 1 s rule applies only to an *inconsistent* set (ADR-004). A consistent set without a searchable entry waits for the full limit, because a compaction commits its IDs before it saves the files.

A retry never repeats the database copy (FR-28).

## State table

| From | Event | To |
|---|---|---|
| start | no metadata | `NoIndex` |
| start | attempt good | `Copied` |
| start | damage, source changed in time | another attempt |
| start | damage, settled or limit | `Unusable` |
| `Copied` | map empty, or an entry is searchable | `Kept` |
| `Copied` | none searchable, source changed in time | another attempt |
| `Copied` | none searchable, limit; or `vector_map` unreadable | `Unusable` |
| any | unsafe file, or write failure | `Err` |

## Warnings

```
impl IndexOutcome { pub(super) fn warn(&self, err: &mut dyn Write) }        // [internal]; write errors ignored
```

| Outcome | Text on stderr |
|---|---|
| `Kept`, `searchable == listed`, verified | none |
| `Kept`, `!verified` | "WARNING: the saved index has no checksums (an older version saved it), so it could not be verified" |
| `Kept`, `searchable < listed` | "WARNING: vector search on this snapshot finds only {searchable} of {listed} entries. Restart the server, which saves its index, and take a new snapshot" |
| `Unusable(r)` | "WARNING: the snapshot has no vector index: {r}. Vector search on it will find nothing" |
| `NoIndex` | "WARNING: the project has no saved vector index. Vector search on this snapshot will find nothing" |

The two `Kept` warnings are independent. No text says that the index belongs to the database (FR-29).

## Error handling

Read side: `Damage`, exit 0. Write side and unsafe files: `Err`, the caller undoes. `vector` itself unreadable: refused by the plan in slug mode, damage in local mode.

## Key test scenarios

- Every row of the "Index check" table in ARCHITECTURE.md, with the message from the binary's stderr (R-03).
- Source replaced once, on every attempt, and between two of the three renames; with and without checksums (AC-12, R-10).
- One compaction saved within the limit but more than `settled_after` later: usable index. Permanent mismatch, index saved empty: `Unusable` (AC-27). Two compactions: defined end within the limit (D-049).
- `on_stage(IndexCopied)` runs a compaction; listing `vector/` during retries never shows two copies.
- A file that becomes a link or a pipe between attempts: refused, output removed.
- Read error at open; write error at create and rename (R-11). `copy_stream` with a reader that fails after n bytes: `Damage`; with a writer that fails after n bytes: `Fatal`; `Interrupted` once: complete copy.
- `vector` is a plain file, both modes: `Unusable`, never `NoIndex`; empty `vector/`, warning, exit 0 (D-087).
- Shipped limits: 500 ms, 1 s, 10 s.
- Extra files and server temporary files in the source: not copied.
- 0644 sources give 0600 copies.

Size: under 400 lines.
