//! Provisioned slug restore (#1217). Compare raw rows, not normalized AgentRecords.
use super::*;
use std::path::PathBuf;

type Registry = Vec<(
    String,
    i64,
    String,
    Option<String>,
    Option<String>,
    i64,
    i64,
    i64,
)>;

pub(super) async fn registry(store: &SqlxStore) -> Registry {
    sqlx::query_as(
        "SELECT agent_id, trust_level, capabilities, allowed_topics, allowed_categories,
                enrolled_at, last_seen_at, active FROM agent_registry ORDER BY agent_id",
    )
    .fetch_all(store.write_pool_server())
    .await
    .unwrap()
}

pub(super) async fn provision(base: &Path) -> (PathBuf, Registry) {
    let dir = seed_slug_store(base, "bslug").await;
    let store = open_store(&dir.join(SLUG_DB_NAME));
    store.agent_bootstrap_defaults().await.unwrap();
    let seeds = registry(&store).await;
    assert_eq!(seeds.len(), 3);
    store.close().await.unwrap();
    (dir, seeds)
}

pub(super) async fn source(store: &SqlxStore) -> Registry {
    store.agent_bootstrap_defaults().await.unwrap();
    store
        .agent_resolve_or_enroll("ordinary", false, None)
        .await
        .unwrap();
    let pool = store.write_pool_server();
    sqlx::query("UPDATE agent_registry SET enrolled_at=101, last_seen_at=202")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        r#"UPDATE agent_registry SET trust_level=3, capabilities='[0]',
            allowed_topics='["topic"]', allowed_categories='["pattern"]', active=0
            WHERE agent_id='cortical-implant'"#,
    )
    .execute(pool)
    .await
    .unwrap();
    let rows = registry(store).await;
    assert_eq!(
        rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
        ["cortical-implant", "human", "ordinary", "system"]
    );
    rows
}

fn agent(id: &str) -> Value {
    serde_json::json!({
        "_table":"agent_registry", "agent_id":id,
        "trust_level": match id { "system"=>0, "human"=>1, _=>2 },
        "capabilities":if id=="cortical-implant" { "[0,2]" } else { "[0,1,2,3]" },
        "allowed_topics":null, "allowed_categories":null,
        "enrolled_at":101, "last_seen_at":202, "active":1
    })
}

async fn refuses(change: Option<&str>, rows: &[String], reason: &str) {
    let (project, base, _) = setup_project();
    let (dir, _) = provision(base.path()).await;
    let db = dir.join(SLUG_DB_NAME);
    let store = open_store(&db);
    if let Some(sql) = change {
        sqlx::query(sql)
            .execute(store.write_pool_server())
            .await
            .unwrap();
    }
    let before = registry(&store).await;
    let mut lines = vec![
        make_header(get_schema_version(&store).await, 2, 1),
        make_entry_line(1, "import", "rollback", ""),
    ];
    store.close().await.unwrap();
    lines.extend_from_slice(rows);
    let input = write_jsonl(&base, &lines);
    let err = run_import_with_base(
        Some(project.path()),
        &input,
        Some("bslug"),
        false,
        false,
        base.path(),
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains(reason), "{err}");
    if reason.contains("policy") {
        assert!(err.contains(db.to_str().unwrap()), "{err}");
        assert!(!err.contains("--force"));
    }
    let reopened = open_store(&db);
    assert_eq!(registry(&reopened).await, before);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM entries")
        .fetch_one(reopened.write_pool_server())
        .await
        .unwrap();
    assert_eq!(count, 0);
    reopened.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_modified_seed_is_not_overwritten() {
    for change in [
        "trust_level=258",
        "capabilities='[0,2,99]'",
        "allowed_topics='[]'",
        "allowed_categories='[]'",
        "active=2",
    ] {
        refuses(
            Some(&format!(
                "UPDATE agent_registry SET {change} WHERE agent_id='cortical-implant'"
            )),
            &[agent("cortical-implant").to_string()],
            "cortical-implant: modified target policy",
        )
        .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn test_protected_policy_and_malformed_implant_rejected() {
    for id in ["system", "human"] {
        let mut row = agent(id);
        row["capabilities"] = "[0,2]".into();
        refuses(
            None,
            &[row.to_string()],
            &format!("{id}: divergent protected policy"),
        )
        .await;
    }
    for (field, value) in [
        ("trust_level", 258.into()),
        ("trust_level", 77.into()),
        ("active", 2.into()),
        ("capabilities", "[0,2,99]".into()),
        ("capabilities", "bad".into()),
        ("allowed_topics", "[42]".into()),
        ("allowed_categories", "{}".into()),
    ] {
        let mut row = agent("cortical-implant");
        row[field] = value;
        refuses(
            None,
            &[row.to_string()],
            "cortical-implant: invalid backup policy",
        )
        .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn test_duplicate_or_late_failure_rolls_back_reconciliation() {
    let seed = agent("system").to_string();
    for id in ["system", "ordinary"] {
        let row = agent(id).to_string();
        refuses(
            None,
            &[row.clone(), row],
            "UNIQUE constraint failed: agent_registry.agent_id",
        )
        .await;
    }
    let corrupt = make_entry_line(2, "late", "original", "").replace("original", "tampered");
    refuses(None, &[seed.clone(), corrupt], "content hash mismatch").await;
    refuses(None, &[seed, "{".into()], "JSON parse error").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_unprovisioned_slug_inserts_defaults_normally() {
    let (project, base, _) = setup_project();
    let db = seed_slug_store(base.path(), "bslug")
        .await
        .join(SLUG_DB_NAME);
    let store = open_store(&db);
    assert!(registry(&store).await.is_empty());
    let lines = [
        make_header(get_schema_version(&store).await, 2, 1),
        make_entry_line(1, "restore", "unprovisioned", ""),
        agent("human").to_string(),
    ];
    store.close().await.unwrap();
    let input = write_jsonl(&base, &lines);
    run_import_with_base(
        Some(project.path()),
        &input,
        Some("bslug"),
        false,
        false,
        base.path(),
    )
    .unwrap();
    let reopened = open_store(&db);
    assert_eq!(
        registry(&reopened).await,
        vec![(
            "human".into(),
            1,
            "[0,1,2,3]".into(),
            None,
            None,
            101,
            202,
            1
        )]
    );
    reopened.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn test_no_slug_retains_strict_seed_insert() {
    let (project, base, db) = setup_project();
    let store = open_store(&db);
    store.agent_bootstrap_defaults().await.unwrap();
    let lines = [
        make_header(get_schema_version(&store).await, 2, 0),
        agent("human").to_string(),
    ];
    store.close().await.unwrap();
    let input = write_jsonl(&base, &lines);
    let err = run_import_with_base(
        Some(project.path()),
        &input,
        None,
        false,
        false,
        base.path(),
    )
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("UNIQUE constraint failed: agent_registry.agent_id"),
        "{err}"
    );
}
