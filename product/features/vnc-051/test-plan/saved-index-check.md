# Test Plan: C7 saved-index-check

Files: `unimatrix-vector/src/{persistence,dump_check,metadata,data_ids}_tests.rs`, tests of `saved_index.rs`. Risks: R-03, R-15. ACs: 12, 14, 27 (rules).

## The move changes nothing (R-15.2)

The extraction from `load` is its own commit. `persistence_tests.rs`, `dump_check_tests.rs` and `tests/vector_index_damage.rs` (server crate) pass in that commit without a changed line.

## `check` and `load` agree (R-03.5)

`test_check_agrees_with_load`: one table, extending the corpus of `dump_check_tests.rs`. For each file set, `SavedIndex::check(..).is_ok() == VectorIndex::load(..).is_ok()`, with the expected value written in the table, so two wrong answers do not pass.

| File set | Accepted |
|---|---|
| Good dump; empty dump; numbered basename; file written by hnsw 0.3.3 (fixture) | yes |
| Shared point IDs | yes |
| Without checksum lines, good | yes, `verified()` false |
| Without checksum lines, wrong vector length or link distance | no |
| Truncated graph, truncated data, one changed byte, wrong checksum | no |
| Unparsable metadata, huge counts, wrong dimension, missing file, directory in place of a file | no |

Huge counts: returns `Err` quickly and without a large allocation.

If `load` accepts a damaged set by falling back to an empty index, compare with that result, and note it in the table.

## Methods

| Method | Cases |
|---|---|
| `points()` | 0, 1, 4; equals `point_count()` after `load` |
| `verified()` | True with checksums; false for points without; for an empty index as the architecture defines it: "false for points without checksums", so true |
| `searchable(mappings)` | All present; some missing; none; empty mappings; two entries with one data ID (both not counted); two points with one ID (not counted); mapping to an ID that is not in the index |

`searchable` equals the number of entries `load` maps from the same `vector_map` (`data_ids::unambiguous`) in every case.

## `names_other_directory`

True: `/abs/x`, `../x`, `a/b`, `a\b`. `\` counts as a separator on every platform. False: `unimatrix`, `unimatrix-12`, a damaged name without a separator, missing key, empty text. `saved_basename` behaviour is unchanged.

## Integration

`just infra-suite "lifecycle edge_cases volume"`: real server restarts load the index through the moved code.
