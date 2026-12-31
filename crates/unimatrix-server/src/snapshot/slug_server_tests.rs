//! Tests of `snapshot --slug` on the store of a server that writes, compacts and saves its index
//! during the snapshot (vnc-051 C2).

use super::super::super::index_copy::tests::{PATIENT, Server};
use super::*;

/// A home whose store `acme` is a link to the store of `server`.
fn served(server: &Server) -> Home {
    let home = Home::without_store();
    symlink(
        server.dir().join("test.db"),
        server.dir().join("unimatrix.db"),
    )
    .unwrap();
    symlink(server.dir(), home.base.join("acme")).unwrap();
    home
}

/// AC-27: a compaction after the index copy, saved at once or only while the comparison waits.
#[test]
fn test_compaction_after_the_index_copy() {
    for at_once in [true, false] {
        let server = Server::new(4);
        let home = served(&server);
        let finished = thread::scope(|scope| {
            let on_stage = |stage| match stage {
                Stage::IndexCopied => {
                    server.compact();
                    if at_once {
                        server.save();
                    }
                }
                Stage::DatabaseWritten if !at_once => {
                    scope.spawn(|| {
                        thread::sleep(PATIENT.settled_after * 5);
                        server.save();
                    });
                }
                _ => {}
            };
            home.run(Hooks {
                retry: PATIENT,
                on_stage: &on_stage,
                ..Hooks::default()
            })
        })
        .unwrap();
        assert_eq!(names(&finished.join("vector")).len(), 3);
        assert_eq!(searchable(&finished), 4, "at once: {at_once}");
        assert!(tree(&finished.join("vector")).iter().skip(1).all(|copy| {
            let name = copy.0.file_name().unwrap();
            fs::read(server.vector_dir().join(name)).unwrap() == copy.3
        }));
    }
}

/// D-049: the second one after the database copy. No index, but a snapshot.
#[test]
fn test_two_compactions() {
    let server = Server::new(4);
    let home = served(&server);
    let on_stage = |stage| {
        if matches!(stage, Stage::IndexCopied | Stage::DatabaseWritten) {
            server.compact();
            server.save();
        }
    };
    let finished = home
        .run(Hooks {
            on_stage: &on_stage,
            ..Hooks::default()
        })
        .unwrap();
    assert_eq!(names(&finished.join("vector")), [""; 0]);
    let rows: i64 = query(
        &finished.join("unimatrix.db"),
        "SELECT count(*) FROM vector_map",
    );
    assert_eq!(rows, 4);
}

/// D-061: the mappings cannot be read from the copy.
#[test]
fn test_unreadable_vector_map_in_the_copy() {
    let home = Home::new();
    let on_stage = |stage| {
        if stage == Stage::DatabaseWritten {
            let copy = home.slug_dir.join(names(&home.slug_dir).remove(0));
            block_export_sync(async {
                let options =
                    sqlx::sqlite::SqliteConnectOptions::new().filename(copy.join("unimatrix.db"));
                let pool = sqlx::SqlitePool::connect_with(options).await?;
                sqlx::query("DROP TABLE vector_map").execute(&pool).await?;
                pool.close().await;
                Ok(())
            })
            .unwrap();
        }
    };
    let finished = home
        .run(Hooks {
            on_stage: &on_stage,
            ..Hooks::default()
        })
        .unwrap();
    assert_eq!(names(&finished), ["unimatrix.db", "vector"]);
    assert_eq!(names(&finished.join("vector")), [""; 0]);
}

/// AC-02 and AC-42: a server that writes, compacts and saves during the snapshot; and there is
/// never more than one copy of the index, with room for exactly one.
#[test]
fn test_snapshot_during_writes_and_compaction() {
    const ROWS: i64 = 10;
    let server = Server::new(300);
    let home = served(&server);
    let source = server.dir().join("test.db");
    let connect = || {
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&source)
            .busy_timeout(Duration::from_secs(30));
        sqlx::SqlitePool::connect_with(options)
    };
    block_export_sync(async {
        let pool = connect().await?;
        let prefill = "CREATE TABLE batches (batch INTEGER, data BLOB);
             CREATE TABLE filler AS WITH RECURSIVE n(i) AS
             (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 16384)
             SELECT randomblob(1024) AS data FROM n;";
        sqlx::raw_sql(prefill).execute(&pool).await?;
        pool.close().await;
        Ok(())
    })
    .unwrap();

    let (stop, committed) = (AtomicBool::new(false), AtomicUsize::new(0));
    let (at_start, copied, written) = (Cell::new(0), Cell::new(0), Cell::new(0));
    let peak = AtomicUsize::new(0);
    let finished = thread::scope(|scope| {
        let writer = scope.spawn(|| {
            block_export_sync(async {
                let pool = connect().await?;
                let mut batch = 0;
                while !stop.load(Ordering::Relaxed) {
                    batch += 1;
                    let mut transaction = pool.begin().await?;
                    for _ in 0..ROWS {
                        sqlx::query("INSERT INTO batches VALUES (?, randomblob(100))")
                            .bind(batch)
                            .execute(&mut *transaction)
                            .await?;
                    }
                    transaction.commit().await?;
                    committed.store(batch as usize, Ordering::SeqCst);
                }
                pool.close().await;
                Ok(())
            })
            .map_err(|e| e.to_string())
        });
        scope.spawn(|| {
            while !stop.load(Ordering::Relaxed) {
                let partial = fs::read_dir(&home.slug_dir).into_iter().flatten().flatten();
                for vector in partial.map(|p| p.path().join("vector")) {
                    let files = fs::read_dir(vector).into_iter().flatten().flatten();
                    let graphs = files
                        .filter(|f| f.file_name().to_string_lossy().contains(".graph"))
                        .count();
                    peak.fetch_max(graphs, Ordering::Relaxed);
                }
            }
        });
        while committed.load(Ordering::SeqCst) < 5 && !writer.is_finished() {
            thread::yield_now();
        }
        at_start.set(committed.load(Ordering::SeqCst));
        let on_stage = |stage| match stage {
            Stage::IndexCopied => {
                server.compact();
                server.save();
                copied.set(committed.load(Ordering::SeqCst));
            }
            Stage::DatabaseWritten => written.set(committed.load(Ordering::SeqCst)),
            _ => {}
        };
        let finished = home.run(Hooks {
            retry: PATIENT,
            on_stage: &on_stage,
            ..Hooks::default()
        });
        stop.store(true, Ordering::Relaxed);
        writer.join().unwrap().expect("the writer saw an error");
        finished
    })
    .unwrap();

    assert!(at_start.get() >= 5);
    assert!(copied.get() < written.get(), "no overlap");
    let db = finished.join("unimatrix.db");
    let number = |sql: &str| query::<i64>(&db, sql);
    let newest = number("SELECT max(batch) FROM batches");
    assert!(newest >= at_start.get() as i64);
    assert_eq!(number("SELECT count(DISTINCT batch) FROM batches"), newest);
    assert_eq!(number("SELECT count(*) FROM batches"), newest * ROWS);
    assert_eq!(names(&finished.join("vector")).len(), 3);
    assert_eq!(searchable(&finished), 99, "of the entries 1 to 99");
    assert_eq!(peak.load(Ordering::Relaxed), 1, "copies of the graph");
}

/// R-12.7: the second copy of the index fits where the first one was.
#[test]
fn test_retry_with_room_for_one_copy() {
    let server = Server::new(300);
    let home = served(&server);
    let archive = home.home.join("archive");
    fs::create_dir(&archive).unwrap();
    let size = |dir: &Path| -> u64 {
        let files = names(dir).into_iter().map(|name| dir.join(name));
        let sizes = files.map(|file| fs::metadata(file).unwrap());
        sizes.filter(|m| m.is_file()).map(|m| m.len()).sum()
    };
    let index = size(&server.vector_dir());
    // A copy is smaller than the database with its `-wal`, for which the check asks.
    let database = size(&home.run(Hooks::default()).unwrap());
    home.mount(&archive, (database + index + index / 2) / 1024);
    let on_stage = |stage| {
        if stage == Stage::IndexCopied {
            server.compact();
            server.save();
        }
    };
    let finished = home
        .run(Hooks {
            retry: PATIENT,
            on_stage: &on_stage,
            free_space: &|_| Ok(u64::MAX),
            ..Hooks::default()
        })
        .unwrap();
    // Only the second copy has the new save.
    for name in names(&finished.join("vector")) {
        let saved = fs::read(server.vector_dir().join(&name)).unwrap();
        assert!(fs::read(finished.join("vector").join(&name)).unwrap() == saved);
    }
    assert_eq!(names(&finished.join("vector")).len(), 3);
    let room = fs2::available_space(&archive).unwrap();
    assert!(room < index, "{room} bytes hold another copy of {index}");
}
