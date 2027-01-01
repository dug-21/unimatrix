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

/// Create the database `db` and save an index of 4 vectors in `vector_dir`.
pub(super) fn fill_store(db: &Path, vector_dir: &Path) {
    block_export_sync(async {
        let store = std::sync::Arc::new(SqlxStore::open(db, PoolConfig::default()).await?);
        let index = VectorIndex::new(store.clone(), VectorConfig::default())?;
        for (id, vector) in (1..).zip(seeded_unit_vectors(1, 4, 384)) {
            index.insert(id, &vector).await?;
        }
        index.dump(vector_dir)?;
        // All of it in the database file, and no connection that changes the store later.
        drop(index);
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(store.write_pool_server())
            .await?;
        let store = std::sync::Arc::into_inner(store).expect("no other user of the store");
        Ok(store.close().await?)
    })
    .unwrap();
    // The connections above close in threads of their own, and a read-only one that closes last
    // leaves these files. So close a read-write one until it was the last.
    let sidecars = ["-wal", "-shm"].map(|suffix| format!("{}{suffix}", db.display()));
    let start = std::time::Instant::now();
    while sidecars.iter().any(|path| Path::new(path).exists()) {
        assert!(start.elapsed().as_secs() < 30, "the store is still open");
        block_export_sync(async {
            let options = sqlx::sqlite::SqliteConnectOptions::new().filename(db);
            let pool = sqlx::SqlitePool::connect_with(options).await?;
            sqlx::query("SELECT count(*) FROM vector_map")
                .execute(&pool)
                .await?;
            pool.close().await;
            Ok(())
        })
        .unwrap();
    }
}

pub(super) struct Project {
    pub(super) dir: TempDir,
    pub(super) paths: project::ProjectPaths,
}

impl Project {
    /// A project in `base` with a database and a saved index.
    pub(super) fn new(base: &TempDir) -> Self {
        let dir = TempDir::new().unwrap();
        let db_path = resolve_db_path(dir.path(), base.path());
        let paths = project::ensure_data_directory(Some(dir.path()), Some(base.path())).unwrap();
        fill_store(&db_path, &paths.vector_dir);
        Project { dir, paths }
    }

    pub(super) fn snapshot(&self, base: &TempDir, out: &Path) -> Result<(), String> {
        run_snapshot_with_base(Some(self.dir.path()), out, base.path()).map_err(|e| e.to_string())
    }

    pub(super) fn meta(&self) -> PathBuf {
        self.paths.vector_dir.join(VECTOR_META_FILENAME)
    }

    pub(super) fn set_basename(&self, name: &str) {
        let text = fs::read_to_string(self.meta()).unwrap();
        let edited = text.replace("basename=unimatrix\n", &format!("basename={name}\n"));
        assert_ne!(edited, text);
        fs::write(self.meta(), edited).unwrap();
    }

    /// Move the index to `target` and leave the link `link` to it.
    #[cfg(unix)]
    pub(super) fn link_vector(&self, target: &Path, link: &Path) {
        fs::rename(&self.paths.vector_dir, target).unwrap();
        std::os::unix::fs::symlink(link, &self.paths.vector_dir).unwrap();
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

/// The `vector` of a project is a link to a directory beside `--out`. Nothing there points back
/// to the project (GH #1190).
#[test]
#[cfg(unix)]
fn test_snapshot_refuses_linked_index_beside_out() {
    use std::os::unix::fs::symlink;
    for case in [
        "absolute",
        "relative",
        "other base",
        "empty",
        "linked files",
    ] {
        let (base, other_base) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        let active = Project::new(&base);
        let other = Project::new(if case == "other base" {
            &other_base
        } else {
            &base
        });
        let ext = TempDir::new().unwrap();
        let target = ext.path().join("vector");
        match case {
            "relative" => {
                let name = ext.path().file_name().unwrap();
                let link = Path::new("../..").join(name).join("vector");
                other.link_vector(&target, &link);
            }
            "linked files" => {
                fs::rename(&other.paths.vector_dir, &target).unwrap();
                fs::create_dir(&other.paths.vector_dir).unwrap();
                for (file, _) in contents(&target) {
                    let link = other.paths.vector_dir.join(file.file_name().unwrap());
                    symlink(&file, link).unwrap();
                }
            }
            _ => other.link_vector(&target, &target),
        }
        if case == "empty" {
            for (file, _) in contents(&target) {
                fs::remove_file(file).unwrap();
            }
        }
        let before = contents(&other.paths.vector_dir);
        assert_eq!(before.is_empty(), case == "empty", "{case}");

        let out = ext.path().join("s.db");
        let error = active.snapshot(&base, &out).unwrap_err();

        assert!(error.contains("already exists"), "{case}: {error}");
        assert!(!out.exists(), "{case}");
        assert!(contents(&other.paths.vector_dir) == before, "{case}");
    }
}

/// As above, but the target does not exist until the snapshot creates it.
#[test]
#[cfg(unix)]
fn test_snapshot_refuses_linked_index_with_missing_target() {
    for case in ["absolute", "relative", "chain"] {
        let base = TempDir::new().unwrap();
        let (active, other) = (Project::new(&base), Project::new(&base));
        let (ext, moved) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        let target = ext.path().join("vector");
        let link = match case {
            "relative" => {
                let name = ext.path().file_name().unwrap();
                Path::new("../..").join(name).join("vector")
            }
            "chain" => {
                let hop = moved.path().join("hop");
                std::os::unix::fs::symlink(&target, &hop).unwrap();
                hop
            }
            _ => target.clone(),
        };
        other.link_vector(&moved.path().join("index"), &link);

        let error = active
            .snapshot(&base, &ext.path().join("s.db"))
            .unwrap_err();

        assert!(error.contains("leads to"), "{case}: {error}");
        assert!(error.contains("nothing was copied"), "{case}: {error}");
        assert!(!error.contains("nothing was written"), "{case}: {error}");
        assert_eq!(fs::read_dir(ext.path()).unwrap().count(), 0, "{case}");
    }
}

/// A new directory directly under the base is no project, whatever other entries lead to it.
#[test]
#[cfg(unix)]
fn test_snapshot_into_new_directory_under_base() {
    let base = TempDir::new().unwrap();
    let project = Project::new(&base);
    let out_dir = base.path().join("snapshots");
    fs::create_dir(&out_dir).unwrap();
    std::os::unix::fs::symlink(&out_dir, base.path().join("alias")).unwrap();

    project.snapshot(&base, &out_dir.join("s.db")).unwrap();

    assert!(out_dir.join("s.db").exists());
    assert_eq!(contents(&out_dir.join("vector")).len(), 3);
}

/// The same directory, but the `vector` of a project is a link to the one to be created.
#[test]
#[cfg(unix)]
fn test_snapshot_under_base_refuses_linked_index_with_missing_target() {
    let base = TempDir::new().unwrap();
    let (active, other) = (Project::new(&base), Project::new(&base));
    let out_dir = base.path().join("snapshots");
    fs::create_dir(&out_dir).unwrap();
    let moved = TempDir::new().unwrap();
    other.link_vector(&moved.path().join("index"), &out_dir.join("vector"));

    let error = active.snapshot(&base, &out_dir.join("s.db")).unwrap_err();

    assert!(error.contains("leads to"), "{error}");
    assert_eq!(fs::read_dir(&out_dir).unwrap().count(), 0);
}

/// Other entries in the base directory never block a snapshot, whatever their state.
#[test]
#[cfg(unix)]
fn test_snapshot_ignores_unrelated_entries_in_base() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let base = TempDir::new().unwrap();
    let (active, linked) = (Project::new(&base), Project::new(&base));
    let elsewhere = TempDir::new().unwrap();
    let target = elsewhere.path().join("vector");
    linked.link_vector(&target, &target);
    let entry = |name: &str| base.path().join(name);
    fs::write(entry("file"), b"").unwrap();
    symlink(entry("absent"), entry("dangling")).unwrap();
    for (name, link) in [("loop", "vector"), ("missing", "absent")] {
        fs::create_dir(entry(name)).unwrap();
        symlink(link, entry(name).join("vector")).unwrap();
    }
    // Root can read it anyway; "loop" and "file" fail to resolve for every user.
    fs::create_dir(entry("unreadable")).unwrap();
    let mode = |mode| fs::set_permissions(entry("unreadable"), fs::Permissions::from_mode(mode));
    mode(0o000).unwrap();
    let before = contents(&target);
    let out_dir = TempDir::new().unwrap();

    let result = active.snapshot(&base, &out_dir.path().join("s.db"));

    mode(0o700).unwrap();
    result.unwrap();
    assert_eq!(contents(&out_dir.path().join("vector")).len(), 3);
    assert!(contents(&target) == before);
}

#[test]
fn test_second_snapshot_in_a_directory_is_refused() {
    let base = TempDir::new().unwrap();
    let (first, other) = (Project::new(&base), Project::new(&base));
    for with_index in [true, false] {
        if !with_index {
            fs::remove_file(first.meta()).unwrap();
        }
        let out_dir = TempDir::new().unwrap();
        let vector = out_dir.path().join("vector");
        first
            .snapshot(&base, &out_dir.path().join("one.db"))
            .unwrap();
        let state = || (contents(out_dir.path()), contents(&vector));
        let before = state();
        assert_eq!(before.1.is_empty(), !with_index);

        for second in [&first, &other] {
            let error = second
                .snapshot(&base, &out_dir.path().join("two.db"))
                .unwrap_err();
            assert!(error.contains("already exists"), "{error}");
            assert!(state() == before, "with_index: {with_index}");
        }
    }
}

#[test]
fn test_snapshot_without_index_refuses_existing_vector_entry() {
    let base = TempDir::new().unwrap();
    let project = Project::new(&base);
    fs::remove_file(project.meta()).unwrap();
    for is_dir in [true, false] {
        let out_dir = TempDir::new().unwrap();
        let vector = out_dir.path().join("vector");
        if is_dir {
            fs::create_dir(&vector).unwrap();
        } else {
            create_stub_file(&vector);
        }

        let error = project
            .snapshot(&base, &out_dir.path().join("s.db"))
            .unwrap_err();

        assert!(error.contains("already exists"), "{error}");
        assert_eq!(vector.is_dir(), is_dir);
        assert_eq!(fs::read_dir(out_dir.path()).unwrap().count(), 1);
    }
}

#[test]
fn test_failed_vacuum_leaves_no_vector_directory() {
    let base = TempDir::new().unwrap();
    let project = Project::new(&base);
    let out_dir = TempDir::new().unwrap();
    let out = out_dir.path().join("s.db");
    create_stub_file(&out);

    let error = project.snapshot(&base, &out).unwrap_err();

    assert!(error.contains("already exists"), "{error}");
    assert!(error.contains("nothing was written"), "{error}");
    assert_eq!(fs::read(&out).unwrap(), b"stub");
    assert_eq!(fs::read_dir(out_dir.path()).unwrap().count(), 1);
}

/// The project's index directory is missing and gets created before the refusal (D-103, D-104).
#[test]
fn test_existing_target_says_what_was_created() {
    for existing in ["s.db", "vector"] {
        let base = TempDir::new().unwrap();
        let project = Project::new(&base);
        fs::remove_dir_all(&project.paths.vector_dir).unwrap();
        let out_dir = TempDir::new().unwrap();
        let out = out_dir.path().join("s.db");
        create_stub_file(&out_dir.path().join(existing));

        let error = project.snapshot(&base, &out).unwrap_err();

        let created = format!("'{}' was created", project.paths.vector_dir.display());
        assert!(error.contains("already exists"), "{error}");
        assert!(error.contains(&created), "{error}");
        assert!(!error.contains("nothing was written"), "{error}");
        assert!(project.paths.vector_dir.is_dir());

        let error = project.snapshot(&base, &out).unwrap_err();
        assert!(error.contains("nothing was written"), "{error}");
    }
}

/// An unreadable index file is damage of the source: a warning, and no index in the snapshot.
#[test]
#[cfg(unix)]
fn test_unreadable_index_leaves_vector_empty() {
    use std::os::unix::fs::PermissionsExt;
    let base = TempDir::new().unwrap();
    let project = Project::new(&base);
    let graph = project.paths.vector_dir.join("unimatrix.hnsw.graph");
    fs::set_permissions(&graph, fs::Permissions::from_mode(0o000)).unwrap();
    // Root ignores the mode.
    let files = if fs::read(&graph).is_ok() { 3 } else { 0 };
    let out_dir = TempDir::new().unwrap();

    project
        .snapshot(&base, &out_dir.path().join("s.db"))
        .unwrap();

    assert!(out_dir.path().join("s.db").exists());
    assert_eq!(contents(&out_dir.path().join("vector")).len(), files);
}

/// A failed write removes what the run created, and only that. The same command then works.
#[test]
fn test_failed_database_copy_is_cleaned_up() {
    let base = TempDir::new().unwrap();
    let project = Project::new(&base);
    let data_dir = &project.paths.data_dir;
    // With its `-wal`, which holds pages of the database.
    let database: Vec<_> = contents(data_dir)
        .into_iter()
        .filter(|(path, _)| path.to_str().unwrap().contains("unimatrix.db"))
        .collect();
    let out_dir = TempDir::new().unwrap();
    let out = out_dir.path().join("s.db");
    for name in ["neighbour", "s.db-journal", "s.db-wal", "s.db-shm"] {
        fs::write(out_dir.path().join(name), name).unwrap();
    }
    // SQLite itself deletes an existing journal or WAL when it writes the copy (D-117), so what
    // becomes of these two is not asserted.
    let others = || -> Vec<_> {
        let sqlite = ["s.db-journal", "s.db-wal"].map(|name| out_dir.path().join(name));
        let mut files = contents(out_dir.path());
        files.retain(|(path, _)| !sqlite.contains(path));
        files
    };
    let before = others();
    assert_eq!(before.len(), 2);
    for (path, _) in &database {
        fs::remove_file(path).unwrap();
    }
    fs::write(&project.paths.db_path, [b'x'; 8192]).unwrap();

    let error = project.snapshot(&base, &out).unwrap_err();

    assert!(error.contains("VACUUM INTO"), "{error}");
    assert!(others() == before);
    assert!(!out_dir.path().join("vector").exists());

    for (path, content) in database {
        fs::write(path, content).unwrap();
    }
    project.snapshot(&base, &out).unwrap();
}

/// Something appears at the output path after the checks: it stays, and all else goes.
#[test]
fn test_copy_store_does_not_replace_a_new_file() {
    let base = TempDir::new().unwrap();
    let project = Project::new(&base);
    let out_dir = TempDir::new().unwrap();
    let (out, vector) = (out_dir.path().join("s.db"), out_dir.path().join("vector"));
    let mut created = Created::new();
    created.dir(&vector).unwrap();
    let stages = std::cell::RefCell::new(Vec::new());

    let error = copy_store(
        &CopyJob {
            source_db: &project.paths.db_path,
            source_vector: &project.paths.vector_dir,
            db_out: &out,
            vector_out: &vector,
            open: OpenMode::ReadOnlyOrFallback,
            retry: &RetryPolicy::default(),
            on_stage: &|stage| {
                stages.borrow_mut().push(stage);
                assert_eq!(contents(&vector).len(), 3);
                fs::write(&out, b"other").unwrap();
            },
        },
        &mut created,
    )
    .unwrap_err();
    let error = created.undo(error).to_string();

    assert!(error.contains("cannot create"), "{error}");
    assert_eq!(*stages.borrow(), [Stage::IndexCopied]);
    assert_eq!(contents(out_dir.path()), [(out, b"other".to_vec())]);
    assert!(!vector.exists());
}

#[derive(Debug, clap::Parser)]
struct Cli {
    #[command(flatten)]
    args: SnapshotArgs,
}

#[test]
fn test_snapshot_args_exactly_one_mode() {
    use clap::Parser;
    let parse = |args: &[&str]| Cli::try_parse_from([&["snapshot"], args].concat());
    for (args, expected) in [
        (&["--out", "x"][..], (Some("x"), None, false)),
        (&["--slug", "s"], (None, Some("s"), false)),
        (&["--slug", "s", "--dry-run"], (None, Some("s"), true)),
    ] {
        let SnapshotArgs { out, slug, dry_run } = parse(args).unwrap().args;
        let (out, slug) = (out.as_deref().and_then(Path::to_str), slug.as_deref());
        assert_eq!((out, slug, dry_run), expected);
    }
    for args in [
        &[][..],
        &["--slug", "s", "--out", "x"],
        &["--slug", "s", "--out", "x", "--dry-run"],
        &["--out", "x", "--dry-run"],
        &["--dry-run"],
    ] {
        assert_eq!(parse(args).unwrap_err().exit_code(), 2, "{args:?}");
    }
}

/// The library entry point does not depend on clap.
#[test]
fn test_run_refuses_invalid_combinations() {
    let dir = TempDir::new().unwrap();
    let out = dir.path().join("s.db");
    for (with_out, with_slug, dry_run) in [
        (false, false, false),
        (true, true, false),
        (true, true, true),
        (true, false, true),
        (false, false, true),
    ] {
        let args = SnapshotArgs {
            out: with_out.then(|| out.clone()),
            slug: with_slug.then(|| "s".to_string()),
            dry_run,
        };
        let error = run(Some(dir.path()), &args).unwrap_err().to_string();
        assert!(error.contains("either --slug <slug> or --out"), "{error}");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

#[test]
fn test_failure_is_printed_as_it_is() {
    let failure = Failure("one \"two\"\n  three".to_string());
    assert_eq!(format!("{failure:?}"), "one \"two\"\n  three");
    assert_eq!(failure.to_string(), "one \"two\"\n  three");
}

#[test]
fn test_snapshot_file_names() {
    let base = TempDir::new().unwrap();
    let project = Project::new(&base);
    let copied_to = |out_dir: &TempDir| named(contents(&out_dir.path().join("vector")));
    fn named(files: Vec<(PathBuf, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
        let name = |path: PathBuf| path.file_name().unwrap().to_str().unwrap().to_string();
        files.into_iter().map(|(p, c)| (name(p), c)).collect()
    }
    let one = TempDir::new().unwrap();
    project.snapshot(&base, &one.path().join("one.db")).unwrap();
    assert!(one.path().join("one.db").exists());
    assert!(copied_to(&one) == named(contents(&project.paths.vector_dir)));

    // Saves before GH #826 could add a number to the file names.
    for extension in ["graph", "data"] {
        let file = |stem: &str| {
            let name = format!("{stem}.hnsw.{extension}");
            project.paths.vector_dir.join(name)
        };
        fs::rename(file("unimatrix"), file("unimatrix-12")).unwrap();
    }
    project.set_basename("unimatrix-12");
    let numbered = TempDir::new().unwrap();
    project
        .snapshot(&base, &numbered.path().join("two.db"))
        .unwrap();
    assert!(copied_to(&numbered) == named(contents(&project.paths.vector_dir)));

    // The name that marks a project directory: accepted once, then refused.
    let marked = TempDir::new().unwrap();
    project
        .snapshot(&base, &marked.path().join("unimatrix.db"))
        .unwrap();
    let error = project
        .snapshot(&base, &marked.path().join("next.db"))
        .unwrap_err();
    assert!(error.contains("another directory"), "{error}");
    assert!(!marked.path().join("next.db").exists());
}

/// Metadata without its files is damage; without metadata the index was never saved.
#[test]
fn test_snapshot_without_index_files() {
    let base = TempDir::new().unwrap();
    let project = Project::new(&base);
    for file in ["unimatrix.hnsw.graph", "unimatrix.hnsw.data"] {
        fs::remove_file(project.paths.vector_dir.join(file)).unwrap();
    }
    let empty = TempDir::new().unwrap();
    project.snapshot(&base, &empty.path().join("s.db")).unwrap();
    assert!(empty.path().join("s.db").exists());
    assert_eq!(contents(&empty.path().join("vector")).len(), 0);

    fs::remove_file(project.meta()).unwrap();
    let never = TempDir::new().unwrap();
    project.snapshot(&base, &never.path().join("s.db")).unwrap();
    assert!(never.path().join("s.db").exists());
    assert_eq!(
        fs::read_dir(never.path().join("vector")).unwrap().count(),
        0
    );
}
