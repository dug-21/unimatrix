//! Forced restore must leave a rejected target usable for retry (#1218).
use super::*;
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

async fn seed_original(db: &Path, fault: Option<&str>) -> i64 {
    let store = open_store(db);
    let version = get_schema_version(&store).await;
    let pool = store.write_pool_server();
    insert_full_entry(pool, 41).await;
    sqlx::query(
        "INSERT INTO entry_tags(entry_id, tag) VALUES (41, 'original');
         INSERT OR REPLACE INTO counters(name, value) VALUES ('next_entry_id', 42);",
    )
    .execute(pool)
    .await
    .unwrap();
    if let Some(sql) = fault {
        sqlx::query(sql).execute(pool).await.unwrap();
    }
    store.close().await.unwrap();
    version
}

fn replacement(version: i64, previous_hash: &str) -> Vec<String> {
    vec![
        make_header(version, 2, 1),
        make_counter_line("next_entry_id", 8),
        make_entry_line(7, "Replacement", "Fresh", previous_hash),
    ]
}

// Store::open runs migrations and could hide an incorrectly downgraded marker.
async fn assert_raw_marker(db: &Path, expected: i64) {
    let opts = SqliteConnectOptions::new().filename(db).read_only(true);
    let mut conn = SqliteConnection::connect_with(&opts).await.unwrap();
    let marker: i64 = sqlx::query_scalar("SELECT value FROM counters WHERE name='schema_version'")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    assert_eq!(marker, expected);
    conn.close().await.unwrap();
}

async fn assert_original(db: &Path, version: i64) {
    assert_raw_marker(db, version).await;
    let store = open_store(db);
    let pool = store.write_pool_server();
    assert_eq!(get_schema_version(&store).await, version);
    let entries: Vec<(i64, String)> = sqlx::query_as("SELECT id, title FROM entries")
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(entries, [(41, "Entry 41".into())]);
    let tags: Vec<(i64, String)> = sqlx::query_as("SELECT entry_id, tag FROM entry_tags")
        .fetch_all(pool)
        .await
        .unwrap();
    assert_eq!(tags, [(41, "original".into())]);
    let next: i64 = sqlx::query_scalar("SELECT value FROM counters WHERE name='next_entry_id'")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(next, 42);
    store.close().await.unwrap();
}

async fn rejected_force(fault: Option<&str>, malformed: bool, expected: &str) {
    let (project, base, db) = setup_project();
    let version = seed_original(&db, fault).await;
    let mut rows = replacement(version, "");
    if malformed {
        rows.push("{".into());
    }
    let input = write_jsonl(&project, &rows);
    let error = run_import_with_base(Some(project.path()), &input, None, false, true, base.path())
        .unwrap_err()
        .to_string();
    assert!(error.contains(expected), "{error}");
    assert_original(&db, version).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_force_parse_failure_restores_original() {
    rejected_force(None, true, "JSON parse error on line 4").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_force_late_delete_failure_restores_original() {
    rejected_force(
        Some(
            "CREATE TRIGGER reject_wipe BEFORE DELETE ON counters WHEN OLD.name='next_entry_id'
             BEGIN SELECT RAISE(ABORT, 'late delete refused'); END;",
        ),
        false,
        "late delete refused",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_force_commit_failure_restores_original() {
    rejected_force(
        Some(
            "CREATE TABLE deferred_ref(id INTEGER REFERENCES entries(id) DEFERRABLE INITIALLY DEFERRED);
             INSERT INTO deferred_ref VALUES (41);",
        ),
        false,
        "FOREIGN KEY constraint failed",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_force_slug_chain_failure_restores_original_and_allows_valid_retry() {
    let (project, base, _) = setup_project();
    let (dir, seeds) = bootstrap::provision(base.path()).await;
    let db = dir.join(SLUG_DB_NAME);
    let version = seed_original(&db, None).await;
    let restore = |previous_hash| {
        let input = write_jsonl(&project, &replacement(version, previous_hash));
        run_import_with_base(
            Some(project.path()),
            &input,
            Some("bslug"),
            false,
            true,
            base.path(),
        )
    };
    let error = restore("dangling").unwrap_err().to_string();
    assert!(error.contains("chain integrity FAILED"), "{error}");
    assert!(error.contains("dangling link"), "{error}");
    assert_original(&db, version).await;
    let store = open_store(&db);
    assert_eq!(bootstrap::registry(&store).await, seeds);
    store.close().await.unwrap();

    // Same slug, no repair or registration, no schema counter in the dump.
    restore("").unwrap();
    assert_raw_marker(&db, version).await;
    let store = open_store(&db);
    let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM entries")
        .fetch_all(store.write_pool_server())
        .await
        .unwrap();
    assert_eq!(ids, [7]);
    store.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_target_schema_marker_ignores_contradictory_counters_in_both_modes() {
    for force in [false, true] {
        let (project, base, db) = setup_project();
        let store = open_store(&db);
        let version = get_schema_version(&store).await;
        store.close().await.unwrap();
        let rows = [
            make_header(version - 1, 2, 0),
            make_counter_line("schema_version", version + 1),
            make_counter_line("next_entry_id", 75),
            make_counter_line("schema_version", version - 1),
        ];
        let input = write_jsonl(&project, &rows);
        run_import_with_base(Some(project.path()), &input, None, true, force, base.path()).unwrap();
        assert_raw_marker(&db, version).await;
        let store = open_store(&db);
        let pool = store.write_pool_server();
        let next: i64 = sqlx::query_scalar("SELECT value FROM counters WHERE name='next_entry_id'")
            .fetch_one(pool)
            .await
            .unwrap();
        assert_eq!(next, 75);
        let detail: String =
            sqlx::query_scalar("SELECT detail FROM audit_log WHERE operation='import'")
                .fetch_one(pool)
                .await
                .unwrap();
        assert!(detail.contains(", 1 counters,"), "{detail}");
        store.close().await.unwrap();
    }
}
