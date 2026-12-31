# C7 saved-index-check: `unimatrix-vector`

## Purpose

One rule for "this saved index loads", used by `VectorIndex::load` and by snapshots (ADR-004). `load` must not change behaviour.

## Commit 1: pure move

New `src/saved_index.rs`, `mod saved_index;` in `lib.rs`. The block of `load` from the dimension check to the checksum comparison moves there.

```
/// The points per data ID, if hnsw_rs can load the files. Not for a metadata with point_count 0.
pub(crate) fn verify(metadata: &Metadata, graph: &Path, data: &Path, config: &VectorConfig) -> Result<HashMap<u64, usize>>:
    if metadata.dimension is Some(d) and d != config.dimension -> Err("dimension mismatch: ...")       // text unchanged
    (found, points) = dump_check::check_files_with_points(graph, data, Expected {
        config, point_count: metadata.point_count, recompute: metadata.checksums.is_none() })?
    if metadata.checksums is Some(saved) and saved != found
        -> Err("index files in {graph.parent()} do not match their checksums")                         // text unchanged
    Ok(points)
```

`load`: parse, empty case, `verify(&metadata, &dir.join(graph), &dir.join(data), &config)?` with the result ignored, then the rest as today. It keeps counting `points_by_id` from the loaded graph.

## `dump_check.rs`

```
pub(crate) fn check_files_with_points(graph, data, expected) -> Result<(Checksums, HashMap<u64, usize>)>
    // body of check_files; at the end count the origin IDs in contents.layers (all layers)
pub(crate) fn check_files(graph, data, expected) -> Result<Checksums>      // signature unchanged, calls the above
```

`dump` keeps calling `check_files`. No new allocation by an unchecked value: the map is built from points already read.

## Commit 2: `SavedIndex`

```
#[derive(Debug)]
pub struct SavedIndex { points: usize, points_by_id: HashMap<u64, usize>, verified: bool }

pub fn check(metadata: &str, graph: &Path, data: &Path, config: &VectorConfig) -> Result<SavedIndex>:
    m = Metadata::parse(metadata)?
    if m.point_count == Some(0): return { points: 0, empty map, verified: true }     // files are not looked at, like load
    by_id = verify(&m, graph, data, config)?
    { points: sum of counts, points_by_id: by_id, verified: m.checksums.is_some() }

pub fn points(&self) -> usize
pub fn verified(&self) -> bool                                                       // false only for points without checksums
pub fn searchable(&self, mappings: Vec<(u64, u64)>) -> usize:
    data_ids::unambiguous(mappings, &self.points_by_id).len()
```

`unambiguous` also logs with `tracing::warn!`. `snapshot` has no subscriber, so nothing appears twice; C6 prints its own warning.

`metadata.rs`:

```
/// Whether a `basename` value in the metadata has a path separator, so that it names a file elsewhere (GH #1183).
pub fn names_other_directory(metadata: &str) -> bool:
    any line `key=value` with key.trim() == "basename" and value contains '/' or '\\'
```

`lib.rs`: `pub use saved_index::SavedIndex;` and `names_other_directory` beside `saved_basename`.

## Not covered by `check`

`load` can also fail on data IDs above the accepted range in `vector_map` (`next_free`) and inside `hnsw_rs`. Both need edited data or an upstream fault. `check` does not claim to find them.

## Error handling

`VectorError::Persistence` with today's texts. Callers treat every `Err` as damage.

## Key test scenarios

- After commit 1 the existing `persistence`, `dump_check` and `vector_index_damage` tests pass unchanged.
- One table of file sets drives both `check` and `load`, same verdict: good, truncated graph, truncated data, wrong checksum, corrupt metadata, metadata without files, wrong dimension, no checksums good and bad (R-03).
- `searchable`: all, some, none; two entries with one ID; one ID with two points; empty mappings. Equal to the entries `load` keeps.
- Points on upper layers are counted.
- `names_other_directory`: `../x`, `/x`, `a\b` true; `unimatrix-12`, missing, corrupt without separator false.

Size: `dump_check.rs` about 435, `persistence.rs` shorter, `saved_index.rs` under 100 plus tests in `saved_index_tests.rs`.
