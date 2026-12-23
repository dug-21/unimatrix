use super::*;
use crate::test_helpers::open_test_store;

fn make_record(topic: &str, created_at: u64) -> TopicDeliveryRecord {
    TopicDeliveryRecord {
        topic: topic.to_string(),
        created_at,
        completed_at: None,
        status: "active".to_string(),
        github_issue: None,
        total_sessions: 0,
        total_tool_calls: 0,
        total_duration_secs: 0,
        phases_completed: None,
    }
}

/// Flush the analytics drain for a test store.
///
/// Closes the store (triggers drain shutdown flush) and re-opens it.
/// Returns the path so the caller can re-open if needed.
async fn flush_analytics(store: SqlxStore, dir: &tempfile::TempDir) -> SqlxStore {
    store.close().await.expect("close failed");
    let path = dir.path().join("test.db");
    SqlxStore::open(&path, Default::default())
        .await
        .expect("re-open failed")
}

#[tokio::test]
async fn test_upsert_topic_delivery_insert() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let record = make_record("nxs-010", 1000);
    store.upsert_topic_delivery(&record);
    let store = flush_analytics(store, &dir).await;

    let fetched = store.get_topic_delivery("nxs-010").await.unwrap().unwrap();
    assert_eq!(fetched.topic, "nxs-010");
    assert_eq!(fetched.created_at, 1000);
    assert_eq!(fetched.status, "active");
    assert_eq!(fetched.total_sessions, 0);
    assert_eq!(fetched.total_tool_calls, 0);
    assert_eq!(fetched.total_duration_secs, 0);
    assert!(fetched.completed_at.is_none());
    assert!(fetched.github_issue.is_none());
    assert!(fetched.phases_completed.is_none());
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_upsert_topic_delivery_replace() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let mut record = make_record("nxs-010", 1000);
    record.total_sessions = 5;
    record.status = "active".to_string();
    store.upsert_topic_delivery(&record);

    // Replace with different status and reset sessions
    record.status = "completed".to_string();
    record.total_sessions = 0;
    store.upsert_topic_delivery(&record);
    let store = flush_analytics(store, &dir).await;

    let fetched = store.get_topic_delivery("nxs-010").await.unwrap().unwrap();
    assert_eq!(fetched.status, "completed");
    assert_eq!(fetched.total_sessions, 0);
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_upsert_replace_overwrites_counters() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let mut record = make_record("nxs-010", 1000);
    record.total_sessions = 5;
    record.total_tool_calls = 10;
    store.upsert_topic_delivery(&record);
    let store = flush_analytics(store, &dir).await;

    // Increment counters via direct write
    store
        .update_topic_delivery_counters("nxs-010", 3, 5, 0)
        .await
        .unwrap();

    // Now upsert with zeroed counters — should overwrite
    record.total_sessions = 0;
    record.total_tool_calls = 0;
    store.upsert_topic_delivery(&record);
    let store = flush_analytics(store, &dir).await;

    let fetched = store.get_topic_delivery("nxs-010").await.unwrap().unwrap();
    assert_eq!(fetched.total_sessions, 0);
    assert_eq!(fetched.total_tool_calls, 0);
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_get_topic_delivery_not_found() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let result = store.get_topic_delivery("nonexistent").await.unwrap();
    assert!(result.is_none());
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_get_topic_delivery_all_fields() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let record = TopicDeliveryRecord {
        topic: "nxs-010".to_string(),
        created_at: 1000,
        completed_at: Some(2000),
        status: "completed".to_string(),
        github_issue: Some(42),
        total_sessions: 5,
        total_tool_calls: 100,
        total_duration_secs: 3600,
        phases_completed: Some("design,delivery".to_string()),
    };
    store.upsert_topic_delivery(&record);
    let store = flush_analytics(store, &dir).await;

    let fetched = store.get_topic_delivery("nxs-010").await.unwrap().unwrap();
    assert_eq!(fetched.topic, "nxs-010");
    assert_eq!(fetched.created_at, 1000);
    assert_eq!(fetched.completed_at, Some(2000));
    assert_eq!(fetched.status, "completed");
    assert_eq!(fetched.github_issue, Some(42));
    assert_eq!(fetched.total_sessions, 5);
    assert_eq!(fetched.total_tool_calls, 100);
    assert_eq!(fetched.total_duration_secs, 3600);
    assert_eq!(fetched.phases_completed.as_deref(), Some("design,delivery"));
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_update_topic_delivery_counters_increment() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let mut record = make_record("topic-a", 1000);
    record.total_sessions = 2;
    record.total_tool_calls = 10;
    record.total_duration_secs = 500;
    store.upsert_topic_delivery(&record);
    let store = flush_analytics(store, &dir).await;

    store
        .update_topic_delivery_counters("topic-a", 3, 5, 100)
        .await
        .unwrap();

    let fetched = store.get_topic_delivery("topic-a").await.unwrap().unwrap();
    assert_eq!(fetched.total_sessions, 5);
    assert_eq!(fetched.total_tool_calls, 15);
    assert_eq!(fetched.total_duration_secs, 600);
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_update_topic_delivery_counters_decrement() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let mut record = make_record("topic-b", 1000);
    record.total_sessions = 10;
    record.total_tool_calls = 20;
    record.total_duration_secs = 1000;
    store.upsert_topic_delivery(&record);
    let store = flush_analytics(store, &dir).await;

    store
        .update_topic_delivery_counters("topic-b", -3, -5, -100)
        .await
        .unwrap();

    let fetched = store.get_topic_delivery("topic-b").await.unwrap().unwrap();
    assert_eq!(fetched.total_sessions, 7);
    assert_eq!(fetched.total_tool_calls, 15);
    assert_eq!(fetched.total_duration_secs, 900);
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_update_topic_delivery_counters_nonexistent_topic_returns_error() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let err = store
        .update_topic_delivery_counters("missing", 1, 1, 1)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, StoreError::TopicDeliveryNotFound(topic) if topic == "missing"),
        "expected TopicDeliveryNotFound, got: {err:?}"
    );
    let err_msg = err.to_string();
    assert!(
        err_msg.contains("topic_delivery not found"),
        "expected 'topic_delivery not found' in: {err_msg}"
    );
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_list_topic_deliveries_empty() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let result = store.list_topic_deliveries().await.unwrap();
    assert!(result.is_empty());
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_list_topic_deliveries_ordered_by_created_at_desc() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    store.upsert_topic_delivery(&make_record("topic-old", 1000));
    store.upsert_topic_delivery(&make_record("topic-new", 3000));
    store.upsert_topic_delivery(&make_record("topic-mid", 2000));
    let store = flush_analytics(store, &dir).await;

    let result = store.list_topic_deliveries().await.unwrap();
    assert_eq!(result.len(), 3);
    assert_eq!(result[0].created_at, 3000);
    assert_eq!(result[0].topic, "topic-new");
    assert_eq!(result[1].created_at, 2000);
    assert_eq!(result[1].topic, "topic-mid");
    assert_eq!(result[2].created_at, 1000);
    assert_eq!(result[2].topic, "topic-old");
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_set_topic_delivery_counters_basic() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    store.upsert_topic_delivery(&make_record("test-topic", 1000));
    let store = flush_analytics(store, &dir).await;

    store
        .set_topic_delivery_counters("test-topic", 5, 100, 3600)
        .await
        .unwrap();

    let fetched = store
        .get_topic_delivery("test-topic")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched.total_sessions, 5);
    assert_eq!(fetched.total_tool_calls, 100);
    assert_eq!(fetched.total_duration_secs, 3600);
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_set_topic_delivery_counters_idempotent() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    store.upsert_topic_delivery(&make_record("idem-topic", 1000));
    let store = flush_analytics(store, &dir).await;

    store
        .set_topic_delivery_counters("idem-topic", 5, 100, 3600)
        .await
        .unwrap();
    store
        .set_topic_delivery_counters("idem-topic", 5, 100, 3600)
        .await
        .unwrap();

    let fetched = store
        .get_topic_delivery("idem-topic")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched.total_sessions, 5);
    assert_eq!(fetched.total_tool_calls, 100);
    assert_eq!(fetched.total_duration_secs, 3600);
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_set_topic_delivery_counters_overwrite() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    store.upsert_topic_delivery(&make_record("overwrite-topic", 1000));
    let store = flush_analytics(store, &dir).await;

    store
        .set_topic_delivery_counters("overwrite-topic", 5, 100, 3600)
        .await
        .unwrap();
    store
        .set_topic_delivery_counters("overwrite-topic", 10, 200, 7200)
        .await
        .unwrap();

    let fetched = store
        .get_topic_delivery("overwrite-topic")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched.total_sessions, 10);
    assert_eq!(fetched.total_tool_calls, 200);
    assert_eq!(fetched.total_duration_secs, 7200);
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_set_topic_delivery_counters_missing_record() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let err = store
        .set_topic_delivery_counters("nonexistent", 1, 1, 1)
        .await
        .unwrap_err();
    assert!(
        matches!(&err, StoreError::TopicDeliveryNotFound(topic) if topic == "nonexistent"),
        "expected TopicDeliveryNotFound, got: {err:?}"
    );
    let err_msg = err.to_string();
    assert!(
        err_msg.contains("topic_delivery not found"),
        "expected 'topic_delivery not found' in: {err_msg}"
    );
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_set_topic_delivery_counters_preserves_non_counter_fields() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let record = TopicDeliveryRecord {
        topic: "preserve-topic".to_string(),
        created_at: 1000,
        completed_at: Some(2000),
        status: "completed".to_string(),
        github_issue: Some(42),
        total_sessions: 0,
        total_tool_calls: 0,
        total_duration_secs: 0,
        phases_completed: Some("design,delivery".to_string()),
    };
    store.upsert_topic_delivery(&record);
    let store = flush_analytics(store, &dir).await;

    store
        .set_topic_delivery_counters("preserve-topic", 5, 100, 3600)
        .await
        .unwrap();

    let fetched = store
        .get_topic_delivery("preserve-topic")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fetched.status, "completed");
    assert_eq!(fetched.github_issue, Some(42));
    assert_eq!(fetched.completed_at, Some(2000));
    assert_eq!(fetched.phases_completed.as_deref(), Some("design,delivery"));
    assert_eq!(fetched.total_sessions, 5);
    assert_eq!(fetched.total_tool_calls, 100);
    assert_eq!(fetched.total_duration_secs, 3600);
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_upsert_topic_delivery_nullable_fields() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let record = TopicDeliveryRecord {
        topic: "nullable-test".to_string(),
        created_at: 500,
        completed_at: None,
        status: "active".to_string(),
        github_issue: None,
        total_sessions: 0,
        total_tool_calls: 0,
        total_duration_secs: 0,
        phases_completed: None,
    };
    store.upsert_topic_delivery(&record);
    let store = flush_analytics(store, &dir).await;

    let fetched = store
        .get_topic_delivery("nullable-test")
        .await
        .unwrap()
        .unwrap();
    assert!(fetched.completed_at.is_none());
    assert!(fetched.github_issue.is_none());
    assert!(fetched.phases_completed.is_none());
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_upsert_topic_delivery_counters_new_topic_persists_immediately() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    store
        .upsert_topic_delivery_counters("new-topic", 1000, 3, 42, 900)
        .await
        .unwrap();

    // Read back with no analytics flush, then again after the drain interval (GH #1084).
    for wait_ms in [0, 700] {
        tokio::time::sleep(std::time::Duration::from_millis(wait_ms)).await;
        let fetched = store
            .get_topic_delivery("new-topic")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(fetched.created_at, 1000);
        assert_eq!(fetched.status, "active");
        assert_eq!(fetched.total_sessions, 3);
        assert_eq!(fetched.total_tool_calls, 42);
        assert_eq!(fetched.total_duration_secs, 900);
        assert!(fetched.completed_at.is_none());
        assert!(fetched.github_issue.is_none());
        assert!(fetched.phases_completed.is_none());
    }
    store.close().await.unwrap();
}

#[tokio::test]
async fn test_upsert_topic_delivery_counters_existing_row_changes_only_counters() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_test_store(&dir).await;

    let record = TopicDeliveryRecord {
        completed_at: Some(2000),
        status: "completed".to_string(),
        github_issue: Some(42),
        total_sessions: 1,
        total_tool_calls: 2,
        total_duration_secs: 3,
        phases_completed: Some("design,delivery".to_string()),
        ..make_record("existing-topic", 1000)
    };
    store.upsert_topic_delivery(&record);
    let store = flush_analytics(store, &dir).await;

    // The second, identical call must change nothing.
    for _ in 0..2 {
        store
            .upsert_topic_delivery_counters("existing-topic", 9999, 5, 100, 3600)
            .await
            .unwrap();

        let fetched = store
            .get_topic_delivery("existing-topic")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(fetched.total_sessions, 5);
        assert_eq!(fetched.total_tool_calls, 100);
        assert_eq!(fetched.total_duration_secs, 3600);
        assert_eq!(fetched.created_at, 1000);
        assert_eq!(fetched.completed_at, Some(2000));
        assert_eq!(fetched.status, "completed");
        assert_eq!(fetched.github_issue, Some(42));
        assert_eq!(fetched.phases_completed.as_deref(), Some("design,delivery"));
    }
    assert_eq!(store.list_topic_deliveries().await.unwrap().len(), 1);
    store.close().await.unwrap();
}
