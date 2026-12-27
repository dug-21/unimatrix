//! Tests of `snapshot.rs`, declared there via `#[path]`.

use std::fs;

use tempfile::TempDir;
use unimatrix_store::{PoolConfig, SqlxStore};
use unimatrix_vector::test_helpers::seeded_unit_vectors;
use unimatrix_vector::{VectorConfig, VectorIndex};

use super::*;

// ---------------------------------------------------------------------------
// Helper: create a minimal valid file at `path` so that std::fs::canonicalize
// works. The content is irrelevant for path-guard tests.
// ---------------------------------------------------------------------------
fn create_stub_file(path: &Path) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("failed to create parent dir");
    }
    fs::write(path, b"stub").expect("failed to write stub file");
}

// ---------------------------------------------------------------------------
// Helper: resolve the db_path that ensure_data_directory will assign for a
// given project_dir and base_dir without requiring the DB to exist. The data
// directory is created by ensure_data_directory; the DB file itself is NOT.
// ---------------------------------------------------------------------------
fn resolve_db_path(project_dir: &Path, base_dir: &Path) -> PathBuf {
    let paths = project::ensure_data_directory(Some(project_dir), Some(base_dir))
        .expect("ensure_data_directory should succeed");
    // Meta-assertion: data_dir must live inside base_dir (GH#640 guard).
    assert!(
        paths.data_dir.starts_with(base_dir),
        "data_dir must be inside base_dir to prevent home directory leaks"
    );
    paths.db_path
}

// ---------------------------------------------------------------------------
// Test: path guard fires when out == active DB (after both are created)
// ---------------------------------------------------------------------------
#[test]
fn test_snapshot_path_guard_same_path() {
    let dir = TempDir::new().unwrap();
    let base = TempDir::new().unwrap();
    // Resolve the db_path that run_snapshot_with_base will use for this project dir.
    let db_path = resolve_db_path(dir.path(), base.path());
    // Create the DB file so canonicalize succeeds on the source side.
    create_stub_file(&db_path);

    // Pass the same path as `out` — guard must reject it.
    let result = run_snapshot_with_base(Some(dir.path()), &db_path, base.path());
    assert!(result.is_err(), "expected path guard to reject same path");
    let msg = result.unwrap_err().to_string();
    assert!(
        msg.contains("resolves to the active database"),
        "error should mention path conflict; got: {msg}"
    );
    assert!(
        msg.contains("active:"),
        "error should name active path; got: {msg}"
    );
    assert!(
        msg.contains("out:"),
        "error should name out path; got: {msg}"
    );
}

// ---------------------------------------------------------------------------
// Test: path guard fires when out is a symlink pointing to the active DB
// ---------------------------------------------------------------------------
#[test]
#[cfg(unix)]
fn test_snapshot_path_guard_symlink() {
    let dir = TempDir::new().unwrap();
    let base = TempDir::new().unwrap();
    let db_path = resolve_db_path(dir.path(), base.path());
    create_stub_file(&db_path);

    // Create a symlink in the temp dir pointing at the active DB.
    let symlink_path = dir.path().join("link.db");
    std::os::unix::fs::symlink(&db_path, &symlink_path).unwrap();

    let result = run_snapshot_with_base(Some(dir.path()), &symlink_path, base.path());
    assert!(result.is_err(), "expected symlink guard to reject");
    let msg = result.unwrap_err().to_string();
    assert!(
        msg.contains("resolves to the active database"),
        "error should mention path conflict via canonicalized symlink; got: {msg}"
    );
}

// ---------------------------------------------------------------------------
// Test: missing parent directory returns a descriptive error before any VACUUM
// ---------------------------------------------------------------------------
#[test]
fn test_snapshot_parent_dir_missing() {
    let dir = TempDir::new().unwrap();
    let base = TempDir::new().unwrap();
    let db_path = resolve_db_path(dir.path(), base.path());
    create_stub_file(&db_path);

    // Output path whose parent does not exist.
    let missing_parent = dir.path().join("nonexistent_parent").join("snap.db");
    let result = run_snapshot_with_base(Some(dir.path()), &missing_parent, base.path());
    assert!(result.is_err(), "expected error for missing parent dir");
    let msg = result.unwrap_err().to_string();
    assert!(
        msg.contains("parent directory not found") || msg.contains("not found"),
        "error should mention missing parent; got: {msg}"
    );
    assert!(
        !missing_parent.exists(),
        "no partial output file should be created"
    );
}

// ---------------------------------------------------------------------------
// Test: canonicalize fails on source DB (project dir with no DB file yet)
// ---------------------------------------------------------------------------
#[test]
fn test_snapshot_canonicalize_fails_on_source() {
    // Use a fresh temp dir — ensure_data_directory will create the data directory
    // but NOT the unimatrix.db file, so canonicalize on paths.db_path will fail.
    let dir = TempDir::new().unwrap();
    let base = TempDir::new().unwrap();
    let out = dir.path().join("snap.db");

    let result = run_snapshot_with_base(Some(dir.path()), &out, base.path());
    assert!(
        result.is_err(),
        "expected error when source DB does not exist"
    );
    let msg = result.unwrap_err().to_string();
    assert!(
        msg.contains("cannot resolve active database path"),
        "error should indicate unresolvable source; got: {msg}"
    );
}

// ---------------------------------------------------------------------------
// Test: canonicalize_or_parent — existing path returns canonical form
// ---------------------------------------------------------------------------
#[test]
fn test_canonicalize_or_parent_existing_file() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("existing.db");
    fs::write(&file, b"x").unwrap();

    let result = canonicalize_or_parent(&file).unwrap();
    assert!(result.is_absolute(), "result should be absolute");
    assert_eq!(result, fs::canonicalize(&file).unwrap());
}

// ---------------------------------------------------------------------------
// Test: canonicalize_or_parent — non-existent file in existing parent dir
// ---------------------------------------------------------------------------
#[test]
fn test_canonicalize_or_parent_nonexistent_file_existing_parent() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("new_snap.db");
    assert!(!file.exists(), "file should not exist before test");

    let result = canonicalize_or_parent(&file).unwrap();
    assert!(result.is_absolute(), "result should be absolute");
    assert_eq!(result.file_name().unwrap(), "new_snap.db");
}

// ---------------------------------------------------------------------------
// Test: canonicalize_or_parent — non-existent parent dir returns error
// ---------------------------------------------------------------------------
#[test]
fn test_canonicalize_or_parent_missing_parent_returns_error() {
    let missing = Path::new("/nonexistent_dir_xyz_abc/snap.db");
    let result = canonicalize_or_parent(missing);
    assert!(result.is_err(), "expected error for missing parent dir");
    let msg = result.unwrap_err().to_string();
    assert!(
        msg.contains("parent directory not found"),
        "error should mention missing parent; got: {msg}"
    );
}

// ---------------------------------------------------------------------------
// Test: SqlxStore::open is not called in this module (structural / doc check).
//
// This module intentionally does not import `unimatrix_store::SqlxStore`.
// Calling `SqlxStore::open()` would trigger schema migration on the source DB,
// violating R-02 (SqlxStore guard) and C-02. The absence of the import is the
// primary compile-time guard; this test documents the invariant explicitly.
// ---------------------------------------------------------------------------
#[test]
fn test_snapshot_no_sqlx_store_open_in_snapshot() {
    // Structural invariant documented here. If SqlxStore were ever imported into
    // this module, the doc comment and this test note would need to be removed,
    // which serves as a forcing function for review. The actual guard is the
    // absence of `unimatrix_store::SqlxStore` in the use statements above.
    let _: () = ();
}

// ---------------------------------------------------------------------------
// GH #1183: index files. These use a real database and a real saved index, so that a
// refused snapshot could have written both.
// ---------------------------------------------------------------------------

struct Project {
    dir: TempDir,
    paths: project::ProjectPaths,
}

impl Project {
    /// A project in `base` with a database and a saved index.
    fn new(base: &TempDir) -> Self {
        let dir = TempDir::new().unwrap();
        let db_path = resolve_db_path(dir.path(), base.path());
        let paths = project::ensure_data_directory(Some(dir.path()), Some(base.path())).unwrap();
        let vector_dir = paths.vector_dir.clone();
        block_export_sync(async move {
            let store = SqlxStore::open(&db_path, PoolConfig::default()).await?;
            let index = VectorIndex::new(std::sync::Arc::new(store), VectorConfig::default())?;
            for (id, vector) in (1..).zip(seeded_unit_vectors(1, 4, 384)) {
                index.insert(id, &vector).await?;
            }
            Ok(index.dump(&vector_dir)?)
        })
        .unwrap();
        Project { dir, paths }
    }

    fn snapshot(&self, base: &TempDir, out: &Path) -> Result<(), String> {
        run_snapshot_with_base(Some(self.dir.path()), out, base.path()).map_err(|e| e.to_string())
    }

    fn meta(&self) -> PathBuf {
        self.paths.vector_dir.join(VECTOR_META_FILENAME)
    }

    fn set_basename(&self, name: &str) {
        let text = fs::read_to_string(self.meta()).unwrap();
        let edited = text.replace("basename=unimatrix\n", &format!("basename={name}\n"));
        assert_ne!(edited, text);
        fs::write(self.meta(), edited).unwrap();
    }
}

/// Name and content of every file in `dir`.
fn contents(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|file| file.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| (path.clone(), fs::read(path).unwrap()))
        .collect();
    files.sort();
    files
}

#[test]
fn test_snapshot_refuses_basename_outside_the_directory() {
    let outside = TempDir::new().unwrap();
    let victim = outside.path().join("victim");
    for name in ["../../secret", victim.to_str().unwrap()] {
        let base = TempDir::new().unwrap();
        let project = Project::new(&base);
        project.set_basename(name);
        let target = project.paths.vector_dir.join(name);
        for extension in ["graph", "data"] {
            fs::write(format!("{}.hnsw.{extension}", target.display()), b"secret").unwrap();
        }
        let live = contents(&project.paths.vector_dir);
        let out_dir = TempDir::new().unwrap();

        let error = project
            .snapshot(&base, &out_dir.path().join("snap.db"))
            .unwrap_err();

        assert!(error.contains("basename"), "{error}");
        assert_eq!(fs::read_dir(out_dir.path()).unwrap().count(), 0, "{name}");
        assert!(contents(&project.paths.vector_dir) == live, "{name}");
        for extension in ["graph", "data"] {
            let file = format!("{}.hnsw.{extension}", target.display());
            assert_eq!(fs::read(file).unwrap(), b"secret");
        }
    }
}

#[test]
#[cfg(unix)]
fn test_snapshot_refuses_symlinked_index_files() {
    for name in [
        "unimatrix.hnsw.graph",
        "unimatrix.hnsw.data",
        VECTOR_META_FILENAME,
    ] {
        for dangling in [false, true] {
            let base = TempDir::new().unwrap();
            let project = Project::new(&base);
            let file = project.paths.vector_dir.join(name);
            let moved = project.dir.path().join("moved");
            fs::rename(&file, &moved).unwrap();
            std::os::unix::fs::symlink(&moved, &file).unwrap();
            if dangling {
                fs::remove_file(&moved).unwrap();
            }
            let out_dir = TempDir::new().unwrap();

            let error = project
                .snapshot(&base, &out_dir.path().join("snap.db"))
                .unwrap_err();

            assert!(error.contains("not a regular file"), "{error}");
            assert_eq!(fs::read_dir(out_dir.path()).unwrap().count(), 0, "{name}");
        }
    }
}

/// The directory of the active project, that of another one, and directories whose `vector`
/// leads into either: a snapshot there would replace a live index.
#[test]
#[cfg(unix)]
fn test_snapshot_refuses_project_directories() {
    use std::os::unix::fs::symlink;
    let base = TempDir::new().unwrap();
    let (active, other) = (Project::new(&base), Project::new(&base));
    let links = TempDir::new().unwrap();
    let linked = |name: &str, to: &Path| {
        let dir = links.path().join(name);
        fs::create_dir(&dir).unwrap();
        symlink(to, dir.join("vector")).unwrap();
        dir
    };
    let alias = links.path().join("alias");
    symlink(&active.paths.data_dir, &alias).unwrap();
    let targets = [
        active.paths.data_dir.clone(),
        other.paths.data_dir.clone(),
        alias,
        linked("to_active", &active.paths.vector_dir),
        linked("to_other", &other.paths.vector_dir),
        linked("dangling", &links.path().join("absent")),
    ];
    let live = || [&active, &other].map(|project| contents(&project.paths.vector_dir));
    let before = live();

    for target in &targets {
        let out = target.join("backup.db");
        assert!(active.snapshot(&base, &out).is_err(), "{target:?}");
        assert!(!out.exists(), "{target:?}");
        assert!(live() == before, "{target:?}");
    }

    // An `--out` that is itself a link: its own directory counts, not the one it leads to.
    let elsewhere = TempDir::new().unwrap();
    let out = other.paths.data_dir.join("link.db");
    symlink(elsewhere.path().join("snap.db"), &out).unwrap();
    assert!(active.snapshot(&base, &out).is_err());
    assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    assert!(live() == before);
}

#[test]
fn test_snapshots_with_different_names_share_a_directory() {
    let base = TempDir::new().unwrap();
    let project = Project::new(&base);
    let out_dir = TempDir::new().unwrap();
    let copied = || contents(&out_dir.path().join("vector"));
    let names = |files: Vec<(PathBuf, Vec<u8>)>| -> Vec<(String, Vec<u8>)> {
        let name = |path: PathBuf| path.file_name().unwrap().to_str().unwrap().to_string();
        files.into_iter().map(|(p, c)| (name(p), c)).collect()
    };
    for out in ["one.db", "two.db"] {
        project.snapshot(&base, &out_dir.path().join(out)).unwrap();
        assert!(out_dir.path().join(out).exists());
        assert!(names(copied()) == names(contents(&project.paths.vector_dir)));
    }

    // Saves before GH #826 could add a number to the file names.
    for extension in ["graph", "data"] {
        let file = |stem: &str| {
            let name = format!("{stem}.hnsw.{extension}");
            project.paths.vector_dir.join(name)
        };
        fs::rename(file("unimatrix"), file("unimatrix-12")).unwrap();
    }
    project.set_basename("unimatrix-12");
    project
        .snapshot(&base, &out_dir.path().join("three.db"))
        .unwrap();
    let all = names(copied());
    for file in names(contents(&project.paths.vector_dir)) {
        assert!(all.contains(&file), "{}", file.0);
    }

    // The name that marks a project directory: accepted once, then refused.
    let named = TempDir::new().unwrap();
    project
        .snapshot(&base, &named.path().join("unimatrix.db"))
        .unwrap();
    let error = project
        .snapshot(&base, &named.path().join("next.db"))
        .unwrap_err();
    assert!(error.contains("another directory"), "{error}");
    assert!(!named.path().join("next.db").exists());
}

/// Absent files are skipped: the index is empty or was never saved.
#[test]
fn test_snapshot_without_index_files() {
    let base = TempDir::new().unwrap();
    let project = Project::new(&base);
    for file in ["unimatrix.hnsw.graph", "unimatrix.hnsw.data"] {
        fs::remove_file(project.paths.vector_dir.join(file)).unwrap();
    }
    let empty = TempDir::new().unwrap();
    project.snapshot(&base, &empty.path().join("s.db")).unwrap();
    assert_eq!(contents(&empty.path().join("vector")).len(), 1);

    fs::remove_file(project.meta()).unwrap();
    let never = TempDir::new().unwrap();
    project.snapshot(&base, &never.path().join("s.db")).unwrap();
    assert!(!never.path().join("vector").exists());
}
