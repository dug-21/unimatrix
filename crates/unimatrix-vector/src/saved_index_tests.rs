//! Tests of `saved_index.rs`, declared there via `#[path]`.

use super::*;
use crate::index::VectorIndex;
use crate::metadata::METADATA_FILENAME;
use crate::test_helpers::{TestVectorIndex, remove_checksums, seeded_unit_vectors};

const DIM: usize = 16;
const GRAPH: &str = "unimatrix.hnsw.graph";
const DATA: &str = "unimatrix.hnsw.data";
/// Offset of the point count in the graph file.
const POINT_COUNT: usize = 23;
/// Offset of the first vector in the data file.
const FIRST_VECTOR: usize = 32;

fn config() -> VectorConfig {
    VectorConfig {
        dimension: DIM,
        ..VectorConfig::default()
    }
}

/// An index with the entries `1..=count`, which have the data IDs `0..count`.
async fn index_with(count: usize) -> TestVectorIndex {
    let tvi = TestVectorIndex::with_config(config()).await;
    for (id, vector) in (1..).zip(seeded_unit_vectors(1, count, DIM)) {
        tvi.vi().insert(id, &vector).await.unwrap();
    }
    tvi
}

fn check(dir: &Path) -> Result<SavedIndex> {
    check_as(dir, "unimatrix", &config())
}

fn check_as(dir: &Path, basename: &str, config: &VectorConfig) -> Result<SavedIndex> {
    SavedIndex::check(
        &std::fs::read_to_string(dir.join(METADATA_FILENAME)).unwrap(),
        &dir.join(format!("{basename}.hnsw.graph")),
        &dir.join(format!("{basename}.hnsw.data")),
        config,
    )
}

async fn load(tvi: &TestVectorIndex, dir: &Path) -> Result<VectorIndex> {
    VectorIndex::load(tvi.store().clone(), config(), dir).await
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir(to).unwrap();
    for file in std::fs::read_dir(from).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), to.join(file.file_name())).unwrap();
    }
}

fn edit(path: &Path, change: impl FnOnce(&mut Vec<u8>)) {
    let original = std::fs::read(path).unwrap();
    let mut bytes = original.clone();
    change(&mut bytes);
    assert_ne!(bytes, original, "nothing changed in {}", path.display());
    std::fs::write(path, bytes).unwrap();
}

fn edit_meta(dir: &Path, from: &str, to: &str) {
    edit(&dir.join(METADATA_FILENAME), |bytes| {
        let text = String::from_utf8(bytes.clone()).unwrap();
        *bytes = text.replace(from, to).into_bytes();
    });
}

fn change_nothing(_: &Path) {}

fn shorten_first_vector(dir: &Path) {
    edit(&dir.join(DATA), |bytes| {
        for value in bytes[FIRST_VECTOR..FIRST_VECTOR + 4 * DIM]
            .as_chunks_mut::<4>()
            .0
        {
            let shorter = f32::from_ne_bytes(*value) * 0.9;
            *value = shorter.to_ne_bytes();
        }
    });
}

/// The vector keeps its length, but the stored link distances no longer fit.
fn flip_first_sign(dir: &Path) {
    edit(&dir.join(DATA), |b| b[FIRST_VECTOR + 3] ^= 0x80);
}

/// Every file set goes through `check` and `load`. Both must give the verdict in the table,
/// and the same error.
#[tokio::test]
async fn test_check_agrees_with_load() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Verdict {
        Verified(usize),
        Unverified(usize),
        /// Part of the error text.
        Rejected(&'static str),
    }
    use Verdict::{Rejected, Unverified, Verified};
    type Case<'a> = (&'a str, &'a Path, Verdict, fn(&Path));

    let tvi = index_with(20).await;
    let good = &tvi.dir().join("good");
    tvi.vi().dump(good).unwrap();
    // Older versions saved such graphs (GH #1118).
    let shared = &tvi.dir().join("shared");
    let vector = &seeded_unit_vectors(2, 1, DIM)[0];
    tvi.vi().insert_hnsw_only(99, 2, vector).unwrap();
    tvi.vi().dump(shared).unwrap();
    let empty = &tvi.dir().join("empty");
    index_with(0).await.vi().dump(empty).unwrap();
    let hnsw_033 = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/graph-hnsw-0.3.3"
    ));

    let cases: &[Case] = &[
        ("good", good, Verified(20), change_nothing),
        ("empty", empty, Verified(0), change_nothing),
        ("shared point IDs", shared, Verified(21), change_nothing),
        ("hnsw_rs 0.3.3", hnsw_033, Unverified(40), change_nothing),
        ("numbered basename", good, Verified(20), |dir| {
            for extension in ["graph", "data"] {
                let file = |stem| dir.join(format!("{stem}.hnsw.{extension}"));
                std::fs::rename(file("unimatrix"), file("unimatrix-12")).unwrap();
            }
            edit_meta(dir, "basename=unimatrix", "basename=unimatrix-12");
        }),
        ("no checksums", good, Unverified(20), remove_checksums),
        (
            "no checksums, vector length",
            good,
            Rejected("vector values"),
            |dir| {
                remove_checksums(dir);
                shorten_first_vector(dir);
            },
        ),
        (
            "no checksums, link distance",
            good,
            Rejected("link distance"),
            |dir| {
                remove_checksums(dir);
                flip_first_sign(dir);
            },
        ),
        ("truncated graph", good, Rejected("truncated"), |dir| {
            edit(&dir.join(GRAPH), |b| b.truncate(b.len() - 1));
        }),
        ("truncated data", good, Rejected("size"), |dir| {
            edit(&dir.join(DATA), |b| b.truncate(b.len() / 2));
        }),
        // Well formed, so only the checksum shows it.
        ("changed bit", good, Rejected("their checksums"), |dir| {
            edit(&dir.join(DATA), |b| b[FIRST_VECTOR] ^= 1);
        }),
        (
            "swapped checksums",
            good,
            Rejected("their checksums"),
            |dir| {
                edit_meta(dir, "graph_sha256", "x");
                edit_meta(dir, "data_sha256", "graph_sha256");
                edit_meta(dir, "x=", "data_sha256=");
            },
        ),
        (
            "one checksum",
            good,
            Rejected("missing 'data_sha256'"),
            |dir| {
                edit_meta(dir, "data_sha256", "x");
            },
        ),
        (
            "unparsable metadata",
            good,
            Rejected("missing 'next_data_id'"),
            |dir| {
                std::fs::write(dir.join(METADATA_FILENAME), "damaged").unwrap();
            },
        ),
        (
            "huge count in metadata",
            good,
            Rejected("point count"),
            |dir| {
                edit_meta(dir, "point_count=20", "point_count=18446744073709551615");
            },
        ),
        ("huge count in both", good, Rejected("size"), |dir| {
            edit_meta(dir, "point_count=20", "point_count=9223372036854775807");
            edit(&dir.join(GRAPH), |b| {
                b[POINT_COUNT..POINT_COUNT + 8].copy_from_slice(&i64::MAX.to_ne_bytes());
            });
        }),
        (
            "other dimension",
            good,
            Rejected("dimension mismatch"),
            |dir| {
                edit_meta(dir, "dimension=16", "dimension=32");
            },
        ),
        (
            "missing graph",
            good,
            Rejected("cannot open graph"),
            |dir| {
                std::fs::remove_file(dir.join(GRAPH)).unwrap();
            },
        ),
        ("missing data", good, Rejected("cannot open data"), |dir| {
            std::fs::remove_file(dir.join(DATA)).unwrap();
        }),
        ("directory", good, Rejected("not a regular file"), |dir| {
            std::fs::remove_file(dir.join(GRAPH)).unwrap();
            std::fs::create_dir(dir.join(GRAPH)).unwrap();
        }),
    ];

    for (number, (name, source, expected, change)) in cases.iter().enumerate() {
        let dir = &tvi.dir().join(format!("case-{number}"));
        copy_dir(source, dir);
        change(dir);
        let basename = match *name {
            "numbered basename" => "unimatrix-12",
            _ => "unimatrix",
        };
        let checked = check_as(dir, basename, &config());
        let loaded = load(&tvi, dir).await;
        match (checked, loaded) {
            (Ok(saved), Ok(index)) => {
                let verdict = match saved.verified() {
                    true => Verified(saved.points()),
                    false => Unverified(saved.points()),
                };
                assert_eq!(verdict, *expected, "{name}");
                assert_eq!(index.point_count(), saved.points(), "{name}");
                assert_eq!(index.reembed_pending(), !saved.verified(), "{name}");
            }
            (Err(checked), Err(loaded)) => {
                let checked = checked.to_string();
                assert_eq!(checked, loaded.to_string(), "{name}");
                let Rejected(reason) = expected else {
                    panic!("{name}: rejected with {checked}");
                };
                assert!(checked.contains(reason), "{name}: {checked}");
            }
            (checked, loaded) => {
                let loaded = loaded.map(|index| index.point_count());
                panic!("{name}: check gave {checked:?}, load {loaded:?}");
            }
        }
    }
}

#[tokio::test]
async fn test_check_wrong_config_dimension_is_rejected() {
    let tvi = index_with(3).await;
    let dir = tvi.dir().join("index");
    tvi.vi().dump(&dir).unwrap();
    let error = check_as(&dir, "unimatrix", &VectorConfig::default()).unwrap_err();
    assert!(error.to_string().contains("dimension mismatch"), "{error}");
}

/// A snapshot checks its files under temporary names.
#[tokio::test]
async fn test_check_accepts_files_under_other_names() {
    let tvi = index_with(4).await;
    let dir = tvi.dir().join("index");
    tvi.vi().dump(&dir).unwrap();
    std::fs::rename(dir.join(GRAPH), dir.join("a.tmp")).unwrap();
    std::fs::rename(dir.join(DATA), dir.join("b.tmp")).unwrap();
    let metadata = std::fs::read_to_string(dir.join(METADATA_FILENAME)).unwrap();
    let saved = SavedIndex::check(&metadata, &dir.join("a.tmp"), &dir.join("b.tmp"), &config());
    assert_eq!(saved.unwrap().points(), 4);
}

#[tokio::test]
async fn test_points_counts_all_layers() {
    for count in [0, 1, 4, 300] {
        let tvi = index_with(count).await;
        let dir = tvi.dir().join("index");
        tvi.vi().dump(&dir).unwrap();
        if count == 300 {
            // The entry point ends the file: origin ID 8, layer 1, rank 4.
            let graph = std::fs::read(dir.join(GRAPH)).unwrap();
            assert_ne!(graph[graph.len() - 5], 0, "precondition: several layers");
        }
        let saved = check(&dir).unwrap();
        assert!(saved.verified());
        assert_eq!(saved.points(), count);
        assert_eq!(
            saved.points(),
            load(&tvi, &dir).await.unwrap().point_count()
        );
        let mappings = tvi.store().iter_vector_mappings().await.unwrap();
        assert_eq!(saved.searchable(mappings), count);
    }
}

/// The number is that of the entries which `load` keeps for the same VECTOR_MAP.
#[tokio::test]
async fn test_searchable_counts_what_load_maps() {
    // Data IDs 0 to 3 have one point each, and 4 has two.
    let source = index_with(5).await;
    let vector = &seeded_unit_vectors(2, 1, DIM)[0];
    source.vi().insert_hnsw_only(99, 4, vector).unwrap();
    let dir = source.dir().join("index");
    source.vi().dump(&dir).unwrap();
    let saved = check(&dir).unwrap();
    assert_eq!(saved.points(), 6);

    type Case<'a> = (&'a str, &'a [(u64, u64)], usize);
    let cases: &[Case] = &[
        ("all present", &[(1, 0), (2, 1), (3, 2), (4, 3)], 4),
        ("some missing", &[(1, 0), (2, 1), (3, 50)], 2),
        ("none present", &[(1, 50), (2, 51)], 0),
        ("empty", &[], 0),
        ("two entries with one ID", &[(1, 0), (2, 0), (3, 1)], 1),
        ("two points with one ID", &[(1, 0), (5, 4)], 1),
        ("two missing entries with one ID", &[(1, 50), (2, 50)], 0),
    ];
    for (name, mappings, expected) in cases {
        assert_eq!(saved.searchable(mappings.to_vec()), *expected, "{name}");

        let target = index_with(0).await;
        for (entry, data_id) in *mappings {
            let store = target.store();
            store.put_vector_mapping(*entry, *data_id).await.unwrap();
        }
        let stored = target.store().iter_vector_mappings().await.unwrap();
        assert_eq!(stored.len(), mappings.len(), "{name}");
        let index = load(&target, &dir).await.unwrap();
        let mapped = mappings.iter().filter(|(entry, _)| index.contains(*entry));
        assert_eq!(mapped.count(), *expected, "{name}: load");
    }
}
