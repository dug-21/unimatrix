//! Tests of the database copy (vnc-051 C5).
//!
//! ADR-005 depends on undocumented behaviour of the bundled SQLite: `VACUUM INTO` keeps the
//! inode and mode of an existing empty file, and gives its journal the same mode. If one of
//! these tests fails after an SQLite update, ADR-005 no longer holds. Raise it; do not adapt
//! the test.

use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use sqlx::sqlite::SqliteJournalMode;
use tempfile::TempDir;
use unimatrix_store::{PoolConfig, SqlxStore};

use super::super::files::Created;
use super::*;
use crate::export::block_export_sync;
use crate::test_support::{ran_with_umask_0, skip_if_root};

const SIDECARS: [&str; 3] = ["-journal", "-wal", "-shm"];
const ROWS_PER_BATCH: i64 = 10;

fn run<T>(future: impl Future<Output = T>) -> T {
    let result = RefCell::new(None);
    block_export_sync(async {
        *result.borrow_mut() = Some(future.await);
        Ok(())
    })
    .unwrap();
    result.into_inner().unwrap()
}

/// `write_copy` as the command calls it; the error passes through the bridge.
fn copy(source: &Path, out: &Path, open: OpenMode) -> Result<(), String> {
    block_export_sync(write_copy(source, out, open)).map_err(|e| e.to_string())
}

async fn open_wal(db: &Path) -> SqlitePool {
    let options = SqliteConnectOptions::new()
        .filename(db)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal);
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap()
}

async fn execute(pool: &SqlitePool, sql: &str) {
    sqlx::raw_sql(sql).execute(pool).await.unwrap();
}

async fn number(pool: &SqlitePool, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

/// A closed WAL database `store/unimatrix.db` with `kib` KiB of data.
fn wal_store(tmp: &TempDir, kib: u32) -> PathBuf {
    let dir = tmp.path().join("store");
    fs::create_dir(&dir).unwrap();
    let db = dir.join("unimatrix.db");
    run(async {
        let pool = open_wal(&db).await;
        execute(
            &pool,
            &format!(
                "CREATE TABLE fill(data BLOB);
                 CREATE TABLE batches(batch INTEGER, data BLOB);
                 WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < {kib})
                 INSERT INTO fill SELECT randomblob(1024) FROM n;"
            ),
        )
        .await;
        pool.close().await;
    });
    db
}

/// An empty private file in its own directory, as the command creates it.
fn new_out(tmp: &TempDir) -> (PathBuf, Created) {
    let dir = tmp.path().join("out");
    let out = dir.join("unimatrix.db");
    let mut created = Created::new();
    created.dir(&dir).unwrap();
    created.sidecars_of(&out).unwrap();
    created.file(&out).unwrap();
    (out, created)
}

fn sidecar(db: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}{suffix}", db.display()))
}

fn assert_no_sidecars(db: &Path) {
    for suffix in SIDECARS {
        assert!(!sidecar(db, suffix).exists(), "{suffix} is there");
    }
}

fn assert_intact(db: &Path) {
    let check: String = run(async {
        let pool = connect(db, true).await.unwrap();
        let check = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&pool)
            .await
            .unwrap();
        pool.close().await;
        check
    });
    assert_eq!(check, "ok");
}

/// Name, content, mode and inode of everything in `dir`.
fn state(dir: &Path) -> Vec<(PathBuf, Vec<u8>, u32, u64)> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let meta = fs::symlink_metadata(&path).unwrap();
            let content = fs::read(&path).unwrap();
            (path, content, meta.mode(), meta.ino())
        })
        .collect();
    files.sort();
    files
}

// --- Behaviour of the bundled SQLite that ADR-005 depends on ---

#[test]
fn test_vacuum_into_keeps_private_file() {
    if ran_with_umask_0("snapshot::database::tests::test_vacuum_into_keeps_private_file") {
        return;
    }
    let tmp = TempDir::new().unwrap();
    let source = wal_store(&tmp, 64);
    let control = tmp.path().join("control.db");
    copy(&source, &control, OpenMode::ReadOnly).unwrap();
    let mode = |path: &Path| fs::metadata(path).unwrap().mode() & 0o7777;
    assert_ne!(mode(&control), 0o600, "SQLite's own mode proves nothing");

    let (out, _created) = new_out(&tmp);
    let inode = fs::metadata(&out).unwrap().ino();
    copy(&source, &out, OpenMode::ReadOnly).unwrap();

    assert_eq!(fs::metadata(&out).unwrap().ino(), inode);
    assert_eq!(mode(&out), 0o600);
    assert_intact(&out);
}

#[test]
fn test_journal_is_private() {
    if ran_with_umask_0("snapshot::database::tests::test_journal_is_private") {
        return;
    }
    let tmp = TempDir::new().unwrap();
    let source = wal_store(&tmp, 16 * 1024);
    let (out, _created) = new_out(&tmp);
    let journal = sidecar(&out, "-journal");
    let done = AtomicBool::new(false);
    let (ready, is_ready) = mpsc::channel();

    let modes = thread::scope(|scope| {
        let watcher = scope.spawn(|| {
            let mut modes = Vec::new();
            ready.send(()).unwrap();
            while !done.load(Ordering::Relaxed) {
                if let Ok(meta) = fs::symlink_metadata(&journal) {
                    modes.push(meta.mode() & 0o7777);
                }
            }
            modes
        });
        is_ready.recv().unwrap();
        let copied = copy(&source, &out, OpenMode::ReadOnly);
        done.store(true, Ordering::Relaxed);
        copied.unwrap();
        watcher.join().unwrap()
    });

    assert!(!modes.is_empty(), "the journal was never seen");
    assert!(modes.iter().all(|mode| *mode == 0o600), "{modes:?}");
    assert_no_sidecars(&out);
}

#[test]
fn test_vacuum_into_refuses_filled_file() {
    let tmp = TempDir::new().unwrap();
    let source = wal_store(&tmp, 64);
    let other = tmp.path().join("other.db");
    copy(&source, &other, OpenMode::ReadOnly).unwrap();
    let text = tmp.path().join("text");
    fs::write(&text, "content").unwrap();

    for out in [&other, &text] {
        let before = fs::read(out).unwrap();
        let error = copy(&source, out, OpenMode::ReadOnly).unwrap_err();
        assert!(error.contains(&out.display().to_string()), "{error}");
        assert_eq!(fs::read(out).unwrap(), before);
    }
}

#[test]
fn test_copy_is_not_in_wal_mode() {
    let tmp = TempDir::new().unwrap();
    let source = wal_store(&tmp, 64);
    let (out, _created) = new_out(&tmp);
    copy(&source, &out, OpenMode::ReadOnly).unwrap();

    // Bytes 18 and 19 of the header: 2 is WAL, 1 is a rollback journal.
    assert_eq!(fs::read(&source).unwrap()[18..20], [2, 2]);
    assert_eq!(fs::read(&out).unwrap()[18..20], [1, 1]);
    run(async {
        let pool = connect(&out, true).await.unwrap();
        assert_eq!(number(&pool, "SELECT count(*) FROM fill").await, 64);
        assert_no_sidecars(&out);
        pool.close().await;
    });
    assert_no_sidecars(&out);
}

/// The caller creates the output exclusively, so a link in its place never reaches SQLite.
#[test]
fn test_output_link_is_not_written_through() {
    let tmp = TempDir::new().unwrap();
    let source = wal_store(&tmp, 64);
    let target = tmp.path().join("missing.db");
    let link = tmp.path().join("link.db");
    symlink(&target, &link).unwrap();

    let mut created = Created::new();
    let result = created
        .file(&link)
        .map_err(|e| e.to_string())
        .and_then(|_| copy(&source, &link, OpenMode::ReadOnly));

    assert!(result.is_err());
    assert!(!target.exists());
    assert!(link.is_symlink());
}

// --- Open modes ---

/// The read-only open of a WAL database needs `-shm`, which cannot be created here.
#[test]
fn test_read_only_never_falls_back() {
    if skip_if_root("test_read_only_never_falls_back") {
        return;
    }
    let tmp = TempDir::new().unwrap();
    let source = wal_store(&tmp, 64);
    let store = source.parent().unwrap();
    assert_no_sidecars(&source);
    let before = state(store);
    let (out, _created) = new_out(&tmp);

    fs::set_permissions(store, fs::Permissions::from_mode(0o500)).unwrap();
    let result = copy(&source, &out, OpenMode::ReadOnly);
    fs::set_permissions(store, fs::Permissions::from_mode(0o700)).unwrap();

    let error = result.unwrap_err();
    assert!(error.contains(&source.display().to_string()), "{error}");
    assert_eq!(state(store), before);
}

/// Only `ReadOnlyOrFallback` opens a second time: its error is that of the second open. No
/// source is known that opens for writing but not read-only, because SQLite reads the file
/// only at the first statement.
#[test]
fn test_only_local_mode_opens_twice() {
    let tmp = TempDir::new().unwrap();
    let missing = tmp.path().join("missing.db");
    let (out, _created) = new_out(&tmp);

    let slug = copy(&missing, &out, OpenMode::ReadOnly).unwrap_err();
    let local = copy(&missing, &out, OpenMode::ReadOnlyOrFallback).unwrap_err();

    let opened = format!("failed to open source database '{}'", missing.display());
    assert!(slug.starts_with(&format!("{opened} read-only: ")), "{slug}");
    assert!(local.starts_with(&format!("{opened}: ")), "{local}");
    assert!(!missing.exists(), "an open created the source");
}

#[test]
fn test_corrupt_source() {
    for open in [OpenMode::ReadOnly, OpenMode::ReadOnlyOrFallback] {
        let tmp = TempDir::new().unwrap();
        let source = tmp.path().join("corrupt.db");
        fs::write(&source, "this is not a database\n".repeat(500)).unwrap();
        let before = fs::read(&source).unwrap();
        let (out, created) = new_out(&tmp);

        let error = block_export_sync(write_copy(&source, &out, open)).unwrap_err();
        let error = created.undo(error).to_string();

        assert!(error.contains(&source.display().to_string()), "{error}");
        assert!(error.contains("not a database"), "{error}");
        assert!(!error.contains("cannot remove"), "{error}");
        assert_eq!(fs::read(&source).unwrap(), before);
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
}

#[test]
fn test_old_schema_is_not_migrated() {
    const VERSION: &str = "SELECT value FROM counters WHERE name = 'schema_version'";
    let tmp = TempDir::new().unwrap();
    let source = tmp.path().join("unimatrix.db");
    let (out, _created) = new_out(&tmp);
    run(async {
        let store = SqlxStore::open(&source, PoolConfig::default())
            .await
            .unwrap();
        store.close().await.unwrap();
        let pool = open_wal(&source).await;
        let old = number(&pool, VERSION).await - 1;
        execute(
            &pool,
            &format!("UPDATE counters SET value = {old} WHERE name = 'schema_version'"),
        )
        .await;
        pool.close().await;

        write_copy(&source, &out, OpenMode::ReadOnly).await.unwrap();

        for db in [&source, &out] {
            let pool = connect(db, true).await.unwrap();
            assert_eq!(number(&pool, VERSION).await, old, "{}", db.display());
            pool.close().await;
        }
    });
}

// --- Consistency ---

/// The source is given as a link, and its `-wal` is beside the target of the link.
#[test]
fn test_copy_reads_the_wal() {
    let tmp = TempDir::new().unwrap();
    let source = wal_store(&tmp, 64);
    let link = tmp.path().join("link.db");
    symlink(&source, &link).unwrap();
    let (out, _created) = new_out(&tmp);
    run(async {
        let writer = open_wal(&source).await;
        execute(
            &writer,
            "PRAGMA wal_autocheckpoint = 0; INSERT INTO batches VALUES (7, 'only in the WAL')",
        )
        .await;
        let main_file = fs::read(&source).unwrap();
        let text = b"only in the WAL";
        assert!(!main_file.windows(text.len()).any(|window| window == text));

        write_copy(&link, &out, OpenMode::ReadOnly).await.unwrap();

        let pool = connect(&out, true).await.unwrap();
        assert_eq!(number(&pool, "SELECT batch FROM batches").await, 7);
        pool.close().await;
        writer.close().await;
    });
}

#[test]
fn test_copy_during_writes() {
    let tmp = TempDir::new().unwrap();
    let source = wal_store(&tmp, 32 * 1024);
    let (out, _created) = new_out(&tmp);
    let stop = AtomicBool::new(false);
    let (committed, commits) = mpsc::channel();

    let (last_before, started, finished, later) = thread::scope(|scope| {
        let writer = scope.spawn(|| {
            run(async {
                let pool = open_wal(&source).await;
                let mut batch = 0;
                while !stop.load(Ordering::Relaxed) {
                    batch += 1;
                    let mut transaction = pool.begin().await?;
                    for _ in 0..ROWS_PER_BATCH {
                        sqlx::query("INSERT INTO batches VALUES (?, randomblob(100))")
                            .bind(batch)
                            .execute(&mut *transaction)
                            .await?;
                    }
                    transaction.commit().await?;
                    // Fails only if the test has already panicked.
                    let _ = committed.send((batch, Instant::now()));
                }
                pool.close().await;
                Ok::<_, sqlx::Error>(())
            })
        });
        let mut last_before = 0;
        while last_before < 5 {
            match commits.recv_timeout(Duration::from_secs(30)) {
                Ok((batch, _)) => last_before = batch,
                Err(_) => break,
            }
        }
        while let Ok((batch, _)) = commits.try_recv() {
            last_before = batch;
        }
        let started = Instant::now();
        let copied = copy(&source, &out, OpenMode::ReadOnly);
        let finished = Instant::now();
        stop.store(true, Ordering::Relaxed);
        writer.join().unwrap().expect("the writer saw an error");
        copied.unwrap();
        let later: Vec<(i64, Instant)> = commits.try_iter().collect();
        (last_before, started, finished, later)
    });

    assert!(last_before >= 5, "the writer did not start");
    assert!(
        later.iter().any(|(_, at)| (started..finished).contains(at)),
        "no overlap"
    );
    assert_intact(&out);
    run(async {
        let pool = connect(&out, true).await.unwrap();
        let batches = number(&pool, "SELECT count(DISTINCT batch) FROM batches").await;
        let newest = number(&pool, "SELECT max(batch) FROM batches").await;
        let torn = format!(
            "SELECT count(*) FROM (SELECT 1 FROM batches GROUP BY batch
             HAVING count(*) <> {ROWS_PER_BATCH})"
        );
        assert_eq!(number(&pool, &torn).await, 0);
        assert_eq!(batches, newest, "a batch is missing");
        assert!(newest >= last_before, "{newest} < {last_before}");
        pool.close().await;
    });
}

// --- vector_mappings ---

#[test]
fn test_vector_mappings() {
    let tmp = TempDir::new().unwrap();
    let source = tmp.path().join("unimatrix.db");
    let (out, _created) = new_out(&tmp);
    let large = i64::MAX as u64;
    run(async {
        let store = SqlxStore::open(&source, PoolConfig::default())
            .await
            .unwrap();
        store.close().await.unwrap();
        let empty = tmp.path().join("empty.db");
        write_copy(&source, &empty, OpenMode::ReadOnly)
            .await
            .unwrap();
        assert_eq!(vector_mappings(&empty).await.unwrap(), []);

        let pool = open_wal(&source).await;
        // -1 is how the store writes u64::MAX.
        execute(
            &pool,
            &format!(
                "PRAGMA foreign_keys = OFF;
                 INSERT INTO vector_map (entry_id, hnsw_data_id) VALUES ({large}, -1), (3, 0)"
            ),
        )
        .await;
        pool.close().await;
        write_copy(&source, &out, OpenMode::ReadOnly).await.unwrap();
        assert_eq!(
            vector_mappings(&out).await.unwrap(),
            [(3, 0), (large, u64::MAX)]
        );
    });
    assert_eq!(fs::read_dir(out.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn test_vector_mappings_without_table() {
    let tmp = TempDir::new().unwrap();
    let source = wal_store(&tmp, 1);
    let (out, _created) = new_out(&tmp);
    copy(&source, &out, OpenMode::ReadOnly).unwrap();

    let error = run(vector_mappings(&out)).unwrap_err().to_string();

    assert!(error.contains("vector_map"), "{error}");
    assert_eq!(fs::read_dir(out.parent().unwrap()).unwrap().count(), 1);
}
