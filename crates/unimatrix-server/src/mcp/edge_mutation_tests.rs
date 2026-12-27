//! GH #1146: `mutate_edge` reports and audits exactly the rows it changed.
//! Handler-level coverage over HTTP is in `client_type_http_tests.rs`.

use super::*;
use crate::mcp::client_type::tests::audit_rows;
use crate::server::tests::make_server;
use crate::services::AuditSource;

const NOW: u64 = 1_798_307_140_000;

fn audit_ctx() -> AuditContext {
    AuditContext {
        source: AuditSource::Internal {
            service: "edge-test".to_string(),
        },
        caller_id: "edge-agent".to_string(),
        session_id: Some("edge-session".to_string()),
        feature_cycle: None,
    }
}

fn agent_row(source_id: i64, target_id: i64, relation_type: &str) -> EdgeRow {
    EdgeRow {
        source_id,
        target_id,
        relation_type: relation_type.to_string(),
        weight: 1.0,
        created_at: NOW as i64,
        created_by: "agent".to_string(),
        source: "agent".to_string(),
        bootstrap_only: 0,
        metadata: Some(String::new()),
    }
}

/// `RETURNING` order is unspecified, so compare sorted.
fn sorted(mut rows: Vec<EdgeRow>) -> Vec<EdgeRow> {
    rows.sort_by_key(|r| (r.source_id, r.target_id));
    rows
}

async fn stored(server: &UnimatrixServer) -> Vec<EdgeRow> {
    sqlx::query_as("SELECT * FROM graph_edges ORDER BY source_id, target_id")
        .fetch_all(server.store.write_pool_server())
        .await
        .expect("read edges")
}

async fn exec(server: &UnimatrixServer, sql: &str) {
    sqlx::query(sql)
        .execute(server.store.write_pool_server())
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

async fn mutate(
    server: &UnimatrixServer,
    edge_type: RelationType,
    mutation: EdgeMutation,
) -> Result<EdgeChange, ServerError> {
    server
        .mutate_edge(
            1,
            edge_type,
            mutation,
            NOW,
            &audit_ctx(),
            &CallerId::Agent("edge-agent".to_string()),
        )
        .await
}

/// Assert the `context_edge` audit rows, in order, by their (removed, inserted) counts.
async fn assert_audited(server: &UnimatrixServer, expected: &[(usize, usize)]) {
    let rows = audit_rows(server, "context_edge", expected.len()).await;
    assert_eq!(rows.len(), expected.len(), "{rows:?}");
    for (row, (removed, inserted)) in rows.iter().zip(expected) {
        let counts = format!("removed {removed}, inserted {inserted}");
        assert!(row.detail.ends_with(&counts), "{counts}: {}", row.detail);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn test_mutate_edge_remove_records_prior_row_as_stored() {
    let server = make_server().await;
    // A non-agent edge with NULL metadata and a seconds timestamp.
    exec(
        &server,
        "INSERT INTO graph_edges (source_id, target_id, relation_type, weight, created_at, \
         created_by, source, bootstrap_only, metadata) \
         VALUES (1, 2, 'CoAccess', 0.25, 1700000000, 'tick', 'co_access', 1, NULL)",
    )
    .await;
    let prior = stored(&server).await;

    let change = mutate(
        &server,
        RelationType::CoAccess,
        EdgeMutation::Remove { target_id: 2 },
    )
    .await
    .expect("remove");

    assert_eq!(change.removed, prior);
    assert!(change.inserted.is_empty());
    assert!(stored(&server).await.is_empty());

    let rows = audit_rows(&server, "context_edge", 1).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].agent_id, "edge-agent");
    assert_eq!(rows[0].session_id, "edge-session");
    assert_eq!(rows[0].capability_used, "write");
    assert_eq!(rows[0].outcome, Outcome::Success);
    assert_eq!(rows[0].target_ids, [1, 2]);
    let metadata: serde_json::Value = serde_json::from_str(&rows[0].metadata).expect("json");
    assert_eq!(
        metadata,
        serde_json::json!({
            "mode": "remove", "edge_type": "CoAccess",
            "source_id": 1, "target_id": 2, "new_target_id": null,
            "removed": [{
                "source_id": 1, "target_id": 2, "relation_type": "CoAccess", "weight": 0.25,
                "created_at": 1_700_000_000, "created_by": "tick", "source": "co_access",
                "bootstrap_only": 1, "metadata": null
            }],
            "inserted": []
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn test_mutate_edge_contradicts_covers_both_directions() {
    let server = make_server().await;
    let rel = RelationType::Contradicts;
    let pair = |other: i64| {
        vec![
            agent_row(1, other, "Contradicts"),
            agent_row(other, 1, "Contradicts"),
        ]
    };

    let add = mutate(&server, rel, EdgeMutation::Add { target_id: 2 })
        .await
        .expect("add");
    assert_eq!(sorted(add.inserted), pair(2));

    let redirect = EdgeMutation::Redirect {
        target_id: 2,
        new_target_id: 3,
    };
    let change = mutate(&server, rel, redirect).await.expect("redirect");
    assert_eq!(sorted(change.removed), pair(2));
    assert_eq!(sorted(change.inserted), pair(3));
    assert_eq!(stored(&server).await, pair(3));

    // Only the missing direction is reported when one already exists.
    exec(&server, "DELETE FROM graph_edges WHERE source_id = 3").await;
    let change = mutate(&server, rel, EdgeMutation::Add { target_id: 3 })
        .await
        .expect("repair");
    assert_eq!(change.inserted, [agent_row(3, 1, "Contradicts")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn test_mutate_edge_one_directional_leaves_reverse_edge() {
    let server = make_server().await;
    let rel = RelationType::Supports;
    exec(
        &server,
        "INSERT INTO graph_edges (source_id, target_id, relation_type, created_at) \
         VALUES (2, 1, 'Supports', 1)",
    )
    .await;
    let reverse = stored(&server).await;

    let add = mutate(&server, rel, EdgeMutation::Add { target_id: 2 })
        .await
        .expect("add");
    assert_eq!(add.inserted, [agent_row(1, 2, "Supports")]);
    let remove = mutate(&server, rel, EdgeMutation::Remove { target_id: 2 })
        .await
        .expect("remove");
    assert_eq!(remove.removed, [agent_row(1, 2, "Supports")]);
    assert_eq!(stored(&server).await, reverse);
}

#[tokio::test(flavor = "multi_thread")]
async fn test_mutate_edge_redirect_partial_changes_reported() {
    let server = make_server().await;
    let rel = RelationType::Supports;
    let redirect = EdgeMutation::Redirect {
        target_id: 2,
        new_target_id: 3,
    };

    // Old edge missing: insert only.
    let change = mutate(&server, rel, redirect).await.expect("redirect");
    assert!(change.removed.is_empty());
    assert_eq!(change.inserted, [agent_row(1, 3, "Supports")]);

    // New edge already present: delete only.
    mutate(&server, rel, EdgeMutation::Add { target_id: 2 })
        .await
        .expect("add");
    let change = mutate(&server, rel, redirect).await.expect("redirect");
    assert_eq!(change.removed, [agent_row(1, 2, "Supports")]);
    assert!(change.inserted.is_empty());
    assert_audited(&server, &[(0, 1), (0, 1), (1, 0)]).await;
}

/// GH #1185: one missing `Contradicts` direction is a real change in every mode.
#[tokio::test(flavor = "multi_thread")]
async fn test_mutate_edge_contradicts_partial_changes_audited() {
    let server = make_server().await;
    let rel = RelationType::Contradicts;
    let redirect = EdgeMutation::Redirect {
        target_id: 2,
        new_target_id: 3,
    };
    // (edges present, mutation, rows removed, rows inserted)
    let cases = [
        ("(1, 2)", EdgeMutation::Add { target_id: 2 }, 0, 1),
        ("(2, 1)", EdgeMutation::Remove { target_id: 2 }, 1, 0),
        ("(1, 3)", redirect, 0, 1),
        ("(2, 1), (1, 3), (3, 1)", redirect, 1, 0),
    ];
    let mut expected = Vec::new();
    for (present, mutation, removed, inserted) in cases {
        exec(&server, "DELETE FROM graph_edges").await;
        exec(
            &server,
            &format!(
                "WITH present(s, t) AS (VALUES {present}) \
                 INSERT INTO graph_edges (source_id, target_id, relation_type, created_at) \
                 SELECT s, t, 'Contradicts', 1 FROM present"
            ),
        )
        .await;
        let change = mutate(&server, rel, mutation).await.expect("mutate");
        assert_eq!(change.removed.len(), removed, "{present}: {mutation:?}");
        assert_eq!(change.inserted.len(), inserted, "{present}: {mutation:?}");
        expected.push((removed, inserted));
        assert_audited(&server, &expected).await;
    }
}

/// GH #1185: redirecting an edge to its own target overwrites its weight and source.
#[tokio::test(flavor = "multi_thread")]
async fn test_mutate_edge_redirect_to_same_target_audited() {
    let server = make_server().await;
    exec(
        &server,
        "INSERT INTO graph_edges (source_id, target_id, relation_type, weight, created_at, \
         source) VALUES (1, 2, 'Supports', 0.25, 1, 'tick')",
    )
    .await;
    let prior = stored(&server).await;

    let redirect = EdgeMutation::Redirect {
        target_id: 2,
        new_target_id: 2,
    };
    let change = mutate(&server, RelationType::Supports, redirect)
        .await
        .expect("redirect");
    assert_eq!(change.removed, prior);
    assert_eq!(change.inserted, [agent_row(1, 2, "Supports")]);
    assert_audited(&server, &[(1, 1)]).await;
}

/// A row that cannot be decoded must not be deleted without a record.
#[tokio::test(flavor = "multi_thread")]
async fn test_mutate_edge_decode_failure_rolls_back() {
    let server = make_server().await;
    exec(
        &server,
        "INSERT INTO graph_edges (source_id, target_id, relation_type, created_at, metadata) \
         VALUES (1, 2, 'Supports', 1, x'ff')",
    )
    .await;

    for mutation in [
        EdgeMutation::Remove { target_id: 2 },
        EdgeMutation::Redirect {
            target_id: 2,
            new_target_id: 3,
        },
    ] {
        let err = mutate(&server, RelationType::Supports, mutation)
            .await
            .expect_err("decode must fail");
        assert!(
            matches!(err, ServerError::Core(CoreError::Store(_))),
            "{err:?}"
        );
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM graph_edges WHERE target_id = 2")
        .fetch_one(server.store.write_pool_server())
        .await
        .expect("count");
    assert_eq!(count, 1, "the edge survives");

    // Only the bracketing control call is audited.
    let control = EdgeMutation::Add { target_id: 4 };
    mutate(&server, RelationType::Supports, control)
        .await
        .expect("control");
    let rows = audit_rows(&server, "context_edge", 1).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].target_ids, [1, 4]);
}
