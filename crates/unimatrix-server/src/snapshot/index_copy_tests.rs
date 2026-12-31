//! Tests of the index copy (vnc-051 C6), with indexes that `VectorIndex` saved.

use std::cell::Cell;
use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use tempfile::TempDir;
use tokio::runtime::Runtime;
use unimatrix_store::{PoolConfig, SqlxStore};
use unimatrix_vector::VectorIndex;
use unimatrix_vector::test_helpers::{TestVectorIndex, remove_checksums, seeded_unit_vectors};

use super::super::database::{OpenMode, vector_mappings, write_copy};
use super::*;
use crate::test_support::skip_if_root;

const GRAPH: &str = "unimatrix.hnsw.graph";
const DATA: &str = "unimatrix.hnsw.data";
const META: &str = VECTOR_META_FILENAME;

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

pub(in crate::snapshot) const SHORT: RetryPolicy = RetryPolicy {
    every: ms(10),
    settled_after: ms(30),
    give_up_after: ms(150),
};
/// For sources that do change: enough time also on a loaded machine.
pub(in crate::snapshot) const PATIENT: RetryPolicy = RetryPolicy {
    every: ms(10),
    settled_after: ms(30),
    give_up_after: ms(20_000),
};

/// The store of a running server, with `vector/` beside its database.
pub(in crate::snapshot) struct Server {
    rt: Runtime,
    index: TestVectorIndex,
    vectors: Vec<Vec<f32>>,
}

impl Server {
    /// With the entries `1..=count`, saved.
    pub(in crate::snapshot) fn new(count: usize) -> Self {
        let rt = Runtime::new().unwrap();
        let index = rt.block_on(TestVectorIndex::new());
        let mut server = Server {
            rt,
            index,
            vectors: Vec::new(),
        };
        server.add(count);
        server.save();
        server
    }

    pub(in crate::snapshot) fn dir(&self) -> &Path {
        self.index.dir()
    }

    pub(in crate::snapshot) fn vector_dir(&self) -> PathBuf {
        self.index.dir().join("vector")
    }

    fn at(&self, name: &str) -> PathBuf {
        self.vector_dir().join(name)
    }

    pub(in crate::snapshot) fn add(&mut self, count: usize) {
        self.vectors = seeded_unit_vectors(1, self.vectors.len() + count, 384);
        let new = self.vectors.len() - count;
        for (id, vector) in (1..).zip(&self.vectors).skip(new) {
            self.rt
                .block_on(self.index.vi().insert(id, vector))
                .unwrap();
        }
    }

    pub(in crate::snapshot) fn save(&self) {
        self.index.vi().dump(&self.vector_dir()).unwrap();
    }

    /// Without the save that follows it in the server.
    pub(in crate::snapshot) fn compact(&self) {
        let entries = (1..).zip(self.vectors.iter().cloned()).collect();
        self.rt.block_on(self.index.vi().compact(entries)).unwrap();
    }

    /// `vector_map` through a real copy of the database.
    fn mappings(&self) -> Result<Vec<(u64, u64)>, sqlx::Error> {
        let tmp = TempDir::new().unwrap();
        let out = tmp.path().join("copy.db");
        fs::write(&out, "").unwrap();
        self.rt.block_on(async {
            write_copy(&self.index.dir().join("test.db"), &out, OpenMode::ReadOnly)
                .await
                .unwrap();
            vector_mappings(&out).await
        })
    }

    fn edit(&self, name: &str, change: impl FnOnce(&mut Vec<u8>)) {
        let mut bytes = fs::read(self.at(name)).unwrap();
        let before = bytes.clone();
        change(&mut bytes);
        assert_ne!(bytes, before);
        fs::write(self.at(name), bytes).unwrap();
    }

    fn edit_meta(&self, from: &str, to: &str) {
        self.edit(META, |bytes| {
            *bytes = String::from_utf8_lossy(bytes)
                .replace(from, to)
                .into_bytes();
        });
    }

    fn set_mode(&self, name: &str, mode: u32) {
        fs::set_permissions(self.at(name), Permissions::from_mode(mode)).unwrap();
    }
}

/// `vector/` of a snapshot.
struct Target {
    _tmp: TempDir,
    dir: PathBuf,
    created: Created,
}

impl Target {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.path().join("vector");
        let mut created = Created::new();
        created.dir(&dir).unwrap();
        Target {
            _tmp: tmp,
            dir,
            created,
        }
    }

    fn names(&self) -> Vec<String> {
        names_in(&self.dir)
    }

    /// A failed run: the error reaches the caller, and nothing stays.
    fn assert_undone(self, cause: Box<dyn Error>) -> String {
        let text = cause.to_string();
        assert_eq!(self.created.undo(cause).to_string(), text, "left something");
        assert!(!self.dir.exists());
        text
    }
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Graph, data and metadata.
fn bytes_in(dir: &Path) -> [Vec<u8>; 3] {
    [GRAPH, DATA, META].map(|name| fs::read(dir.join(name)).unwrap())
}

fn warning(outcome: &IndexOutcome) -> String {
    let mut text = Vec::new();
    outcome.warn(&mut text);
    String::from_utf8(text).unwrap()
}

fn kept(verified: bool, searchable: usize, listed: usize) -> IndexOutcome {
    IndexOutcome::Kept {
        verified,
        searchable,
        listed,
    }
}

/// Both phases, with `between` in place of the database copy.
fn try_copy(
    source: &Path,
    retry: &RetryPolicy,
    target: &mut Target,
    between: impl FnOnce() -> Result<Vec<(u64, u64)>, sqlx::Error>,
) -> Result<IndexOutcome, Box<dyn Error>> {
    let mut index = IndexCopy::new(source, &target.dir, retry);
    index.copy(&mut target.created)?;
    let mappings = between();
    let mappings = index.has_copy().then_some(mappings);
    index.compare(mappings, &mut target.created)
}

fn copy(server: &Server, retry: &RetryPolicy) -> (IndexOutcome, Target) {
    let mut target = Target::new();
    let outcome = try_copy(&server.vector_dir(), retry, &mut target, || {
        server.mappings()
    });
    (outcome.unwrap(), target)
}

fn assert_unusable(outcome: &IndexOutcome, reason: &str, case: &str) {
    let IndexOutcome::Unusable(text) = outcome else {
        panic!("{case}: {outcome:?}");
    };
    assert!(text.contains(reason), "{case}: {text}");
    let expected = format!(
        "WARNING: the snapshot has no vector index: {text}. Vector search on it will find nothing\n"
    );
    assert_eq!(warning(outcome), expected, "{case}");
}

#[test]
fn test_shipped_retry_limits() {
    let policy = RetryPolicy::default();
    assert_eq!(policy.every, ms(500));
    assert_eq!(policy.settled_after, ms(1_000));
    assert_eq!(policy.give_up_after, ms(10_000));
}

// --- Outcomes and warnings ---

#[test]
fn test_good_index_is_kept_without_a_warning() {
    let server = Server::new(4);
    // Not part of the index: other files, and those of a save in progress.
    for name in [
        "notes.txt",
        ".unimatrix.hnsw.graph.tmp",
        "unimatrix-3.hnsw.data",
    ] {
        fs::write(server.at(name), "x").unwrap();
    }
    for name in [GRAPH, DATA, META] {
        server.set_mode(name, 0o644);
    }
    let (outcome, target) = copy(&server, &SHORT);
    assert_eq!(outcome, kept(true, 4, 4));
    assert_eq!(warning(&outcome), "");
    assert_eq!(target.names(), [META, DATA, GRAPH]);
    assert_eq!(bytes_in(&target.dir), bytes_in(&server.vector_dir()));
    for name in target.names() {
        let mode = fs::metadata(target.dir.join(&name))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o7777, 0o600, "{name}");
    }
}

const UNVERIFIED: &str = "WARNING: the saved index has no checksums (an older version saved it), \
                          so it could not be verified\n";
const TWO_OF_FIVE: &str = "WARNING: vector search on this snapshot finds only 2 of 5 entries. \
                           Restart the server, which saves its index, and take a new snapshot\n";

#[test]
fn test_missing_entries_and_checksums_give_independent_warnings() {
    for checksums in [true, false] {
        for added in [0, 3] {
            let mut server = Server::new(2);
            if !checksums {
                remove_checksums(&server.vector_dir());
            }
            server.add(added);
            let (outcome, target) = copy(&server, &SHORT);
            assert_eq!(outcome, kept(checksums, 2, 2 + added));
            let mut expected = String::new();
            if !checksums {
                expected += UNVERIFIED;
            }
            if added > 0 {
                expected += TWO_OF_FIVE;
            }
            assert_eq!(warning(&outcome), expected);
            assert_eq!(target.names().len(), 3);
        }
    }
}

#[test]
fn test_unverified_index_with_empty_map_is_kept() {
    let server = Server::new(2);
    remove_checksums(&server.vector_dir());
    let mut target = Target::new();
    let outcome = try_copy(&server.vector_dir(), &SHORT, &mut target, || Ok(vec![])).unwrap();
    assert_eq!(outcome, kept(false, 0, 0));
    assert_eq!(warning(&outcome), UNVERIFIED);
    assert_eq!(target.names().len(), 3);
}

#[test]
fn test_never_saved() {
    let server = Server::new(2);
    fs::remove_file(server.at(META)).unwrap();
    for step in ["no metadata", "no vector directory"] {
        let (outcome, target) = copy(&server, &PATIENT);
        assert_eq!(outcome, IndexOutcome::NoIndex, "{step}");
        assert_eq!(
            warning(&outcome),
            "WARNING: the project has no saved vector index. Vector search on this snapshot will \
             find nothing\n"
        );
        assert!(target.names().is_empty(), "{step}");
        let _ = fs::remove_dir_all(server.vector_dir());
    }
}

#[test]
fn test_index_saved_empty() {
    let mut server = Server::new(0);
    // Files of an earlier save, which `load` ignores.
    fs::write(server.at(GRAPH), "stale").unwrap();
    let (outcome, target) = copy(&server, &SHORT);
    assert_eq!(outcome, kept(true, 0, 0));
    assert_eq!(warning(&outcome), "");
    assert_eq!(target.names(), [META]);

    server.add(3);
    let (outcome, target) = copy(&server, &SHORT);
    assert_unusable(&outcome, "none of the 3 entries can be found", "filled map");
    assert!(target.names().is_empty());
}

#[test]
fn test_damaged_index_is_not_kept() {
    type Case = (&'static str, &'static str, fn(&Server));
    let cases: [Case; 12] = [
        ("truncated graph", "truncated", |s| {
            s.edit(GRAPH, |b| b.truncate(b.len() - 1));
        }),
        ("truncated data", "size", |s| {
            s.edit(DATA, |b| b.truncate(b.len() / 2));
        }),
        ("wrong checksum", "do not match their checksums", |s| {
            s.edit(DATA, |b| b[32] ^= 1);
        }),
        ("no checksums and damaged", "vector values", |s| {
            remove_checksums(&s.vector_dir());
            s.edit(DATA, |b| b[32..32 + 4 * 384].fill(0));
        }),
        ("unparsable metadata", "missing 'basename'", |s| {
            fs::write(s.at(META), "damaged").unwrap();
        }),
        ("damaged basename", "invalid basename", |s| {
            s.edit_meta("basename=unimatrix", "basename=other");
        }),
        ("metadata is not text", "cannot read", |s| {
            fs::write(s.at(META), [0xff, 0xfe]).unwrap();
        }),
        ("no files", "cannot open graph", |s| {
            fs::remove_file(s.at(GRAPH)).unwrap();
            fs::remove_file(s.at(DATA)).unwrap();
        }),
        ("no data file", "cannot open data", |s| {
            fs::remove_file(s.at(DATA)).unwrap();
        }),
        ("wrong dimension", "dimension mismatch", |s| {
            s.edit_meta("dimension=384", "dimension=16");
        }),
        ("unreadable graph", "cannot read", |s| s.set_mode(GRAPH, 0)),
        ("unreadable metadata", "cannot read", |s| {
            s.set_mode(META, 0)
        }),
    ];
    for (case, reason, damage) in cases {
        if case.starts_with("unreadable") && skip_if_root(case) {
            continue;
        }
        let server = Server::new(4);
        damage(&server);
        let (outcome, target) = copy(&server, &SHORT);
        assert_unusable(&outcome, reason, case);
        assert!(target.names().is_empty(), "{case}");
        // The temporary copies are gone, so the text must not send the operator there.
        let text = warning(&outcome);
        let target_dir = target.dir.display().to_string();
        assert!(!text.contains(&target_dir), "{case}: {text}");
        assert!(!text.contains("snapshot.tmp"), "{case}: {text}");
    }
}

/// Never "no index" (D-087).
#[test]
fn test_vector_as_plain_file_is_damage() {
    let tmp = TempDir::new().unwrap();
    let source = tmp.path().join("vector");
    fs::write(&source, "x").unwrap();
    assert_eq!(find_files(&source).unwrap(), [META]);
    let mut target = Target::new();
    let outcome = try_copy(&source, &SHORT, &mut target, || Ok(vec![])).unwrap();
    assert_unusable(&outcome, "cannot read", "plain file");
    assert!(target.names().is_empty());
}

/// The caller decides whether to refuse it (slug mode) or not (local mode).
#[test]
fn test_unreadable_vector_directory_is_damage() {
    if skip_if_root("test_unreadable_vector_directory_is_damage") {
        return;
    }
    let server = Server::new(1);
    server.set_mode("", 0);
    let result = copy(&server, &SHORT);
    server.set_mode("", 0o700);
    assert_unusable(&result.0, "cannot read", "mode 0000");
    assert!(result.1.names().is_empty());
}

#[test]
fn test_unreadable_vector_map_leaves_no_index() {
    let server = Server::new(2);
    server.rt.block_on(async {
        let options =
            sqlx::sqlite::SqliteConnectOptions::new().filename(server.index.dir().join("test.db"));
        let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
        sqlx::raw_sql("DROP TABLE vector_map")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
    });
    let (outcome, target) = copy(&server, &PATIENT);
    assert_unusable(
        &outcome,
        "cannot read vector_map from the database copy",
        "",
    );
    assert_unusable(&outcome, "no such table", "");
    assert!(target.names().is_empty());
}

#[test]
fn test_shared_data_id_for_all_entries_is_unusable() {
    let server = Server::new(2);
    let mut target = Target::new();
    let outcome = try_copy(&server.vector_dir(), &SHORT, &mut target, || {
        Ok(vec![(1, 0), (2, 0)])
    });
    assert_unusable(&outcome.unwrap(), "none of the 2 entries", "shared ID");
    assert!(target.names().is_empty());
}

/// It passes, because every project numbers from 0. So no text may speak of a match (FR-29).
#[test]
fn test_index_of_another_project_is_kept_without_a_claim() {
    let (own, other) = (Server::new(5), Server::new(2));
    let mut target = Target::new();
    let outcome = try_copy(&other.vector_dir(), &SHORT, &mut target, || own.mappings());
    let outcome = outcome.unwrap();
    assert_eq!(outcome, kept(true, 2, 5));
    assert_eq!(warning(&outcome), TWO_OF_FIVE);
}

#[test]
fn test_numbered_basename_is_copied() {
    let server = Server::new(3);
    for (from, to) in [(GRAPH, "graph"), (DATA, "data")] {
        let to = server.at(&format!("unimatrix-12.hnsw.{to}"));
        fs::rename(server.at(from), to).unwrap();
    }
    server.edit_meta("basename=unimatrix", "basename=unimatrix-12");
    let (outcome, target) = copy(&server, &SHORT);
    assert_eq!(outcome, kept(true, 3, 3));
    assert_eq!(
        target.names(),
        ["unimatrix-12.hnsw.data", "unimatrix-12.hnsw.graph", META]
    );
}

/// `searchable` is what a search on the loaded snapshot finds (AC-14).
#[test]
fn test_searchable_equals_what_search_finds() {
    let mut later = Server::new(6);
    later.add(4);
    let mappings = later.mappings().unwrap();
    let shared_id = Server::new(6);
    let mut one_id_for_two = shared_id.mappings().unwrap();
    one_id_for_two[1].1 = one_id_for_two[0].1;
    let two_points = Server::new(6);
    let extra = &seeded_unit_vectors(2, 1, 384)[0];
    two_points
        .index
        .vi()
        .insert_hnsw_only(99, 3, extra)
        .unwrap();
    two_points.save();
    let two_points_map = two_points.mappings().unwrap();

    for (case, server, mappings, expected) in [
        ("added later", &later, mappings, 6),
        ("two entries, one ID", &shared_id, one_id_for_two, 4),
        ("two points, one ID", &two_points, two_points_map, 5),
    ] {
        let listed = mappings.len();
        let mut target = Target::new();
        let outcome = try_copy(&server.vector_dir(), &SHORT, &mut target, || {
            Ok(mappings.clone())
        });
        assert_eq!(outcome.unwrap(), kept(true, expected, listed), "{case}");

        let tmp = TempDir::new().unwrap();
        let found = server.rt.block_on(async {
            let store = SqlxStore::open(&tmp.path().join("s.db"), PoolConfig::default()).await;
            let store = std::sync::Arc::new(store.unwrap());
            for (entry, id) in &mappings {
                store.put_vector_mapping(*entry, *id).await.unwrap();
            }
            let index = VectorIndex::load(store, VectorConfig::default(), &target.dir)
                .await
                .unwrap();
            let finds = |(id, vector): &(u64, &Vec<f32>)| {
                let results = index.search(vector, 1, 64).unwrap();
                results.first().is_some_and(|hit| hit.entry_id == *id)
            };
            (1..).zip(&server.vectors).filter(finds).count()
        });
        assert_eq!(found, expected, "{case}");
    }
}

#[test]
fn test_closed_stderr_does_not_matter() {
    IndexOutcome::NoIndex.warn(&mut FailingWriter { left: 0 });
}

// --- Files that are refused ---

fn assert_find_and_copy_refuse(server: &Server, text: &str, case: &str) {
    let error = find_files(&server.vector_dir()).unwrap_err();
    assert!(error.contains(text), "{case}: {error}");
    let mut target = Target::new();
    let error = try_copy(&server.vector_dir(), &SHORT, &mut target, || Ok(vec![]));
    assert!(target.assert_undone(error.unwrap_err()).contains(text));
}

#[test]
fn test_unsafe_files_are_refused() {
    for name in [GRAPH, DATA, META] {
        for case in ["link", "dangling link", "pipe", "directory"] {
            let server = Server::new(1);
            let (path, moved) = (server.at(name), server.at("moved"));
            fs::rename(&path, &moved).unwrap();
            replace_with(case, &path, &moved);
            assert_find_and_copy_refuse(&server, "not a regular file", case);
        }
    }
    for basename in ["../secret", "/etc/secret", "sub/unimatrix"] {
        let server = Server::new(1);
        server.edit_meta("basename=unimatrix", &format!("basename={basename}"));
        assert_find_and_copy_refuse(&server, "basename", basename);
    }
}

fn replace_with(case: &str, path: &Path, moved: &Path) {
    match case {
        "link" => symlink(moved, path).unwrap(),
        "dangling link" => symlink("missing", path).unwrap(),
        "pipe" => nix::unistd::mkfifo(path, nix::sys::stat::Mode::S_IRWXU).unwrap(),
        _ => fs::create_dir(path).unwrap(),
    }
}

/// A file is replaced after the check: refused at the open, without following or blocking.
#[test]
fn test_file_replaced_after_the_check_is_refused() {
    for case in ["link", "dangling link", "pipe", "directory"] {
        let server = Server::new(1);
        let (source, mut target) = (server.vector_dir(), Target::new());
        let mut index = IndexCopy::new(&source, &target.dir, &SHORT);
        let from = index.read_source().unwrap();
        fs::rename(server.at(DATA), server.at("moved")).unwrap();
        replace_with(case, &server.at(DATA), &server.at("moved"));
        let Err(CopyError::Fatal(error)) = index.attempt(&from, &mut target.created) else {
            panic!("{case}: accepted");
        };
        let error = target.assert_undone(error);
        assert!(error.contains("not a regular file"), "{case}: {error}");
    }
}

#[test]
fn test_file_that_becomes_a_link_between_attempts_is_refused() {
    let server = Server::new(1);
    server.edit(DATA, |b| b[32] ^= 1);
    let slow = RetryPolicy {
        settled_after: PATIENT.give_up_after,
        ..PATIENT
    };
    let mut target = Target::new();
    let error = thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(ms(100));
            fs::rename(server.at(DATA), server.at("moved")).unwrap();
            symlink("moved", server.at(DATA)).unwrap();
        });
        try_copy(&server.vector_dir(), &slow, &mut target, || Ok(vec![])).unwrap_err()
    });
    let error = target.assert_undone(error);
    assert!(error.contains("not a regular file"), "{error}");
}

// --- Retry ---

/// The compaction commits its IDs after the index copy, and saves the index only when the
/// comparison already waits. Longer than `settled_after`: a consistent index waits on.
#[test]
fn test_compaction_saved_during_the_comparison() {
    let server = Server::new(4);
    let old = bytes_in(&server.vector_dir());
    let mut target = Target::new();
    let outcome = thread::scope(|scope| {
        try_copy(&server.vector_dir(), &PATIENT, &mut target, || {
            server.compact();
            let mappings = server.mappings();
            scope.spawn(|| {
                thread::sleep(PATIENT.settled_after * 5);
                server.save();
            });
            mappings
        })
    });
    assert_eq!(outcome.unwrap(), kept(true, 4, 4));
    let new = bytes_in(&server.vector_dir());
    assert_ne!(new, old);
    assert_eq!(bytes_in(&target.dir), new);
    assert_eq!(target.names().len(), 3, "files of the first copy");
}

/// The second one after the database copy: the index is newer than the database (D-049).
#[test]
fn test_two_compactions_end_with_a_warning() {
    let server = Server::new(4);
    let mut target = Target::new();
    let start = Instant::now();
    let outcome = try_copy(&server.vector_dir(), &SHORT, &mut target, || {
        server.compact();
        let mappings = server.mappings();
        server.compact();
        server.save();
        mappings
    });
    assert_unusable(
        &outcome.unwrap(),
        "none of the 4 entries",
        "two compactions",
    );
    assert!(target.names().is_empty());
    assert!(start.elapsed() < ms(10_000));
}

/// The database copy is not part of the limit, and a consistent index does not count as settled.
#[test]
fn test_permanent_mismatch_waits_for_the_whole_limit() {
    let server = Server::new(2);
    let mut target = Target::new();
    let after_database = Cell::new(None);
    let outcome = try_copy(&server.vector_dir(), &SHORT, &mut target, || {
        thread::sleep(SHORT.give_up_after * 2);
        after_database.set(Some(Instant::now()));
        Ok(vec![(1, 50), (2, 51)])
    });
    let waited = after_database.get().unwrap().elapsed();
    assert_unusable(&outcome.unwrap(), "none of the 2 entries", "mismatch");
    assert!(waited >= SHORT.give_up_after, "{waited:?}");
    assert!(target.names().is_empty());
}

#[test]
fn test_settled_damage_ends_before_the_limit() {
    let server = Server::new(1);
    server.edit(DATA, |b| b[32] ^= 1);
    let start = Instant::now();
    let (outcome, _) = copy(&server, &PATIENT);
    assert_unusable(&outcome, "checksums", "settled");
    let elapsed = start.elapsed();
    assert!(elapsed >= PATIENT.settled_after, "{elapsed:?}");
    assert!(elapsed < PATIENT.give_up_after, "{elapsed:?}");
}

/// Between the renames of a save: the graph is new, the rest is old.
#[test]
fn test_copy_between_two_renames_waits_for_the_rest() {
    let server = Server::new(3);
    let old = bytes_in(&server.vector_dir());
    server.compact();
    server.save();
    let new = bytes_in(&server.vector_dir());
    let put = |name: &str, bytes: &[u8]| {
        fs::write(server.at("next"), bytes).unwrap();
        fs::rename(server.at("next"), server.at(name)).unwrap();
    };
    for renamed in [1, 2] {
        for (i, name) in [GRAPH, DATA, META].into_iter().enumerate() {
            put(name, if i < renamed { &new[i] } else { &old[i] });
        }
        let slow = RetryPolicy {
            settled_after: PATIENT.give_up_after,
            ..PATIENT
        };
        let mut target = Target::new();
        let outcome = thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(ms(100));
                for (i, name) in [GRAPH, DATA, META].into_iter().enumerate().skip(renamed) {
                    put(name, &new[i]);
                }
            });
            try_copy(&server.vector_dir(), &slow, &mut target, || {
                server.mappings()
            })
        });
        assert_eq!(outcome.unwrap(), kept(true, 3, 3), "{renamed} renamed");
        assert_eq!(bytes_in(&target.dir), new, "{renamed} renamed");
    }
}

/// The new files fit the old metadata, so without checksums only the change shows it.
#[test]
fn test_unverified_index_that_changes_during_the_copy_is_copied_again() {
    let server = Server::new(3);
    remove_checksums(&server.vector_dir());
    let (source, mut target) = (server.vector_dir(), Target::new());
    let mut index = IndexCopy::new(&source, &target.dir, &SHORT);
    let from = index.read_source().unwrap();
    server.compact();
    server.save();
    remove_checksums(&server.vector_dir());

    let Err(CopyError::Damage(reason)) = index.attempt(&from, &mut target.created) else {
        panic!("a mix was accepted");
    };
    assert!(
        reason.contains("changed while they were copied"),
        "{reason}"
    );
    assert!(index.wait_for_change(&from, true).unwrap());
    index.remove_copy(&mut target.created).unwrap();
    index.copy(&mut target.created).unwrap();
    assert_eq!(
        index
            .compare(Some(server.mappings()), &mut target.created)
            .unwrap(),
        kept(false, 3, 3)
    );
    assert_eq!(bytes_in(&target.dir), bytes_in(&source));
}

/// Ends within the limit plus one attempt (D-060). A changing source never counts as settled.
#[test]
fn test_source_that_always_changes_ends_at_the_limit() {
    // Large enough that every attempt takes much longer than the time between two changes.
    let server = Server::new(300);
    let policy = RetryPolicy {
        every: ms(100),
        settled_after: ms(300),
        give_up_after: ms(600),
    };
    for (checksums, reason) in [(true, "checksums"), (false, "changed while")] {
        if checksums {
            server.edit(DATA, |b| b[32] ^= 1);
        } else {
            server.save();
            remove_checksums(&server.vector_dir());
        }
        let stop = AtomicBool::new(false);
        let mut target = Target::new();
        let (outcome, elapsed) = thread::scope(|scope| {
            for name in [GRAPH, DATA] {
                let file = File::open(server.at(name)).unwrap();
                let stop = &stop;
                scope.spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        file.set_modified(std::time::SystemTime::now()).unwrap();
                    }
                });
            }
            let start = Instant::now();
            let outcome = try_copy(&server.vector_dir(), &policy, &mut target, || Ok(vec![]));
            let elapsed = start.elapsed();
            stop.store(true, Ordering::Relaxed);
            (outcome, elapsed)
        });
        assert_unusable(&outcome.unwrap(), reason, "always changing");
        assert!(target.names().is_empty());
        assert!(elapsed >= policy.give_up_after, "{elapsed:?}");
        assert!(elapsed < ms(10_000), "{elapsed:?}");
    }
}

/// The metadata goes first, so that a kill in between leaves no index that looks complete.
#[test]
fn test_previous_copy_is_removed_metadata_first() {
    let server = Server::new(2);
    let (source, mut target) = (server.vector_dir(), Target::new());
    let mut index = IndexCopy::new(&source, &target.dir, &SHORT);
    index.copy(&mut target.created).unwrap();
    assert_eq!(target.names(), [META, DATA, GRAPH]);
    // A directory in place of a file cannot be removed as one.
    for name in [GRAPH, DATA] {
        fs::remove_file(target.dir.join(name)).unwrap();
        fs::create_dir(target.dir.join(name)).unwrap();
    }
    let error = index.remove_copy(&mut target.created).unwrap_err();
    assert!(error.to_string().contains("cannot remove"), "{error}");
    assert_eq!(target.names(), [DATA, GRAPH], "the metadata was not first");
    for name in [GRAPH, DATA] {
        fs::remove_dir(target.dir.join(name)).unwrap();
    }
    index.remove_copy(&mut target.created).unwrap();
    assert!(index.present.is_empty());
}

// --- Read and write errors ---

struct FailingReader<'a> {
    data: &'a [u8],
    interrupt: bool,
    fail: bool,
}

impl Read for FailingReader<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if std::mem::take(&mut self.interrupt) {
            return Err(ErrorKind::Interrupted.into());
        }
        if self.data.is_empty() && self.fail {
            return Err(io::Error::other("bad sector"));
        }
        self.data.read(buffer)
    }
}

struct FailingWriter {
    left: usize,
}

impl Write for FailingWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Err(io::Error::other("disk full"));
        }
        let n = bytes.len().min(self.left);
        self.left -= n;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn test_copy_stream_tells_read_from_write_errors() {
    let data: Vec<u8> = (0..300_000).map(|i| (i % 251) as u8).collect();
    let reader = |fail| FailingReader {
        data: &data,
        interrupt: true,
        fail,
    };
    let mut copied = Vec::new();
    copy_stream(&mut reader(false), &mut copied).unwrap();
    assert_eq!(copied, data);

    copied.clear();
    let error = copy_stream(&mut reader(true), &mut copied).unwrap_err();
    assert!(
        matches!(&error, CopyError::Damage(e) if e == "bad sector"),
        "{error:?}"
    );
    assert_eq!(copied, data, "fails after the data");

    let error = copy_stream(&mut reader(true), &mut FailingWriter { left: 200_000 }).unwrap_err();
    let CopyError::Fatal(error) = error else {
        panic!("{error:?}");
    };
    assert_eq!(error.to_string(), "disk full");

    let mut full = OpenOptions::new().write(true).open("/dev/full").unwrap();
    let error = copy_stream(&mut reader(false), &mut full).unwrap_err();
    let CopyError::Fatal(error) = error else {
        panic!("{error:?}");
    };
    let error = error.downcast::<io::Error>().unwrap();
    assert_eq!(error.kind(), ErrorKind::StorageFull);
}

/// Something is already at a temporary name (create) or at a final name (rename).
#[test]
fn test_failed_write_is_an_error_and_is_undone() {
    let taken = |name: &str| format!(".{name}.snapshot.tmp");
    for name in [GRAPH, DATA, META] {
        for blocked in [taken(name), name.to_string()] {
            let server = Server::new(2);
            let mut target = Target::new();
            let foreign = target.dir.join(&blocked);
            fs::write(&foreign, "foreign").unwrap();
            let error = try_copy(&server.vector_dir(), &SHORT, &mut target, || Ok(vec![]))
                .expect_err("a write error became a warning");
            let text = error.to_string();
            assert!(text.contains("cannot write"), "{blocked}: {text}");
            assert!(text.contains(&blocked), "{blocked}: {text}");
            // Only what this run made is removed.
            target.created.undo(error);
            assert_eq!(names_in(&target.dir), [blocked.as_str()]);
            assert_eq!(fs::read_to_string(&foreign).unwrap(), "foreign");
        }
    }
}

#[test]
fn test_read_only_target_is_an_error() {
    if skip_if_root("test_read_only_target_is_an_error") {
        return;
    }
    let server = Server::new(1);
    let mut target = Target::new();
    fs::set_permissions(&target.dir, Permissions::from_mode(0o500)).unwrap();
    let error = try_copy(&server.vector_dir(), &SHORT, &mut target, || Ok(vec![])).unwrap_err();
    let error = target.assert_undone(error);
    assert!(error.contains("cannot write"), "{error}");
}
