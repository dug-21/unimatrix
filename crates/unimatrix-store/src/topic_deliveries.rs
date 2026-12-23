//! Topic delivery persistence for nxs-010.
//!
//! Provides CRUD operations on the `topic_deliveries` table for cross-session
//! topic aggregation. Consumed by col-020 (read + update counters) and
//! crt-018 (read).

use sqlx::Row;

use crate::analytics::AnalyticsWrite;
use crate::db::{SqlxStore, map_pool_timeout};
use crate::error::{PoolKind, Result, StoreError};

// -- Types --

/// Persistent record for a single topic delivery lifecycle.
#[derive(Debug, Clone)]
pub struct TopicDeliveryRecord {
    /// Natural key — the topic/feature-cycle name (e.g. "nxs-010").
    pub topic: String,
    /// Unix epoch seconds when this topic was first seen.
    pub created_at: u64,
    /// Unix epoch seconds when this topic was marked completed (if ever).
    pub completed_at: Option<u64>,
    /// Lifecycle status: "active" or "completed".
    pub status: String,
    /// Associated GitHub issue number (if any).
    pub github_issue: Option<i64>,
    /// Cumulative session count attributed to this topic.
    pub total_sessions: i64,
    /// Cumulative tool call count attributed to this topic.
    pub total_tool_calls: i64,
    /// Cumulative duration in seconds across all sessions.
    pub total_duration_secs: i64,
    /// Comma-separated list of completed phases (if any).
    pub phases_completed: Option<String>,
}

// -- Row helper --

fn row_to_topic_delivery(row: &sqlx::sqlite::SqliteRow) -> Result<TopicDeliveryRecord> {
    Ok(TopicDeliveryRecord {
        topic: row.try_get(0).map_err(|e| StoreError::Database(e.into()))?,
        created_at: row
            .try_get::<i64, _>(1)
            .map_err(|e| StoreError::Database(e.into()))? as u64,
        completed_at: row
            .try_get::<Option<i64>, _>(2)
            .map_err(|e| StoreError::Database(e.into()))?
            .map(|v| v as u64),
        status: row.try_get(3).map_err(|e| StoreError::Database(e.into()))?,
        github_issue: row.try_get(4).map_err(|e| StoreError::Database(e.into()))?,
        total_sessions: row.try_get(5).map_err(|e| StoreError::Database(e.into()))?,
        total_tool_calls: row.try_get(6).map_err(|e| StoreError::Database(e.into()))?,
        total_duration_secs: row.try_get(7).map_err(|e| StoreError::Database(e.into()))?,
        phases_completed: row
            .try_get::<Option<String>, _>(8)
            .map_err(|e| StoreError::Database(e.into()))?,
    })
}

// -- Store methods --

impl SqlxStore {
    /// Queue an insert-or-overwrite of a topic delivery record (via enqueue_analytics).
    ///
    /// If a record with the same topic already exists, every column except `created_at`
    /// is overwritten (including counter fields).
    ///
    /// Fire-and-forget: the row is not visible until the drain task commits, and the write
    /// may be shed. Do not mix with direct writes to the same row: a direct `UPDATE` can run
    /// before the row exists, and a late drain overwrites direct writes (GH #1084). Use
    /// `upsert_topic_delivery_counters` to create a row and set its counters.
    pub fn upsert_topic_delivery(&self, record: &TopicDeliveryRecord) {
        self.enqueue_analytics(AnalyticsWrite::TopicDelivery {
            topic: record.topic.clone(),
            created_at: record.created_at as i64,
            completed_at: record.completed_at.map(|v| v as i64),
            status: record.status.clone(),
            github_issue: record.github_issue,
            total_sessions: record.total_sessions,
            total_tool_calls: record.total_tool_calls,
            total_duration_secs: record.total_duration_secs,
            phases_completed: record.phases_completed.clone(),
        });
    }

    /// Retrieve a single topic delivery by topic name.
    ///
    /// Returns `None` if no record exists for the given topic.
    pub async fn get_topic_delivery(&self, topic: &str) -> Result<Option<TopicDeliveryRecord>> {
        let row = sqlx::query(
            "SELECT topic, created_at, completed_at, status, github_issue, \
                    total_sessions, total_tool_calls, total_duration_secs, phases_completed \
             FROM topic_deliveries WHERE topic = ?1",
        )
        .bind(topic)
        .fetch_optional(self.read_pool())
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        match row {
            Some(r) => Ok(Some(row_to_topic_delivery(&r)?)),
            None => Ok(None),
        }
    }

    /// Atomically increment (or decrement) the counter fields for a topic.
    ///
    /// Returns `StoreError::TopicDeliveryNotFound` if the topic does not exist (R-07). This prevents
    /// silent failures when downstream features try to update counters for
    /// a topic that was never created.
    ///
    /// Uses write_pool directly (not enqueue_analytics) because we need to
    /// check rows_affected and report an error if the topic doesn't exist.
    pub async fn update_topic_delivery_counters(
        &self,
        topic: &str,
        sessions_delta: i64,
        tool_calls_delta: i64,
        duration_delta: i64,
    ) -> Result<()> {
        let mut txn = self
            .write_pool
            .begin()
            .await
            .map_err(|e| map_pool_timeout(e, PoolKind::Write))?;

        let result = sqlx::query(
            "UPDATE topic_deliveries \
             SET total_sessions = total_sessions + ?1, \
                 total_tool_calls = total_tool_calls + ?2, \
                 total_duration_secs = total_duration_secs + ?3 \
             WHERE topic = ?4",
        )
        .bind(sessions_delta)
        .bind(tool_calls_delta)
        .bind(duration_delta)
        .bind(topic)
        .execute(&mut *txn)
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        if result.rows_affected() == 0 {
            return Err(StoreError::TopicDeliveryNotFound(topic.to_string()));
        }

        txn.commit()
            .await
            .map_err(|e| StoreError::Database(e.into()))?;
        Ok(())
    }

    /// Set the counter fields for a topic to absolute values (ADR-002: idempotent).
    ///
    /// Unlike `update_topic_delivery_counters` which applies additive deltas,
    /// this method overwrites the counter fields with the provided values.
    /// Repeated calls with the same values produce the same result.
    ///
    /// Returns `StoreError::TopicDeliveryNotFound` if the topic does not exist. If the
    /// record may be absent, use `upsert_topic_delivery_counters` instead. Do not call
    /// `upsert_topic_delivery` first: it is queued, so the row may not exist yet.
    ///
    /// Uses write_pool directly (not enqueue_analytics) because we need to
    /// check rows_affected and report an error if the topic doesn't exist.
    pub async fn set_topic_delivery_counters(
        &self,
        topic: &str,
        total_sessions: i64,
        total_tool_calls: i64,
        total_duration_secs: i64,
    ) -> Result<()> {
        let mut txn = self
            .write_pool
            .begin()
            .await
            .map_err(|e| map_pool_timeout(e, PoolKind::Write))?;

        let result = sqlx::query(
            "UPDATE topic_deliveries \
             SET total_sessions = ?1, \
                 total_tool_calls = ?2, \
                 total_duration_secs = ?3 \
             WHERE topic = ?4",
        )
        .bind(total_sessions)
        .bind(total_tool_calls)
        .bind(total_duration_secs)
        .bind(topic)
        .execute(&mut *txn)
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        if result.rows_affected() == 0 {
            return Err(StoreError::TopicDeliveryNotFound(topic.to_string()));
        }

        txn.commit()
            .await
            .map_err(|e| StoreError::Database(e.into()))?;
        Ok(())
    }

    /// Set the counter fields for a topic to absolute values, creating the record if absent.
    ///
    /// A new record gets `status = 'active'`, the given `created_at`, and NULL for the
    /// remaining columns. On an existing record only the three counters change.
    /// Repeated calls with the same values produce the same result (ADR-002).
    ///
    /// Single statement on write_pool (not enqueue_analytics), so the row is visible
    /// as soon as this returns (GH #1084).
    pub async fn upsert_topic_delivery_counters(
        &self,
        topic: &str,
        created_at: u64,
        total_sessions: i64,
        total_tool_calls: i64,
        total_duration_secs: i64,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO topic_deliveries \
                 (topic, created_at, status, total_sessions, total_tool_calls, total_duration_secs) \
             VALUES (?1, ?2, 'active', ?3, ?4, ?5) \
             ON CONFLICT (topic) DO UPDATE SET \
                 total_sessions = excluded.total_sessions, \
                 total_tool_calls = excluded.total_tool_calls, \
                 total_duration_secs = excluded.total_duration_secs",
        )
        .bind(topic)
        .bind(created_at as i64)
        .bind(total_sessions)
        .bind(total_tool_calls)
        .bind(total_duration_secs)
        .execute(&self.write_pool)
        .await
        .map_err(|e| map_pool_timeout(e, PoolKind::Write))?;
        Ok(())
    }

    /// List all topic deliveries ordered by created_at descending (newest first).
    pub async fn list_topic_deliveries(&self) -> Result<Vec<TopicDeliveryRecord>> {
        let rows = sqlx::query(
            "SELECT topic, created_at, completed_at, status, github_issue, \
                    total_sessions, total_tool_calls, total_duration_secs, phases_completed \
             FROM topic_deliveries ORDER BY created_at DESC",
        )
        .fetch_all(self.read_pool())
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        rows.iter().map(row_to_topic_delivery).collect()
    }
}

#[cfg(test)]
#[path = "topic_deliveries_tests.rs"]
mod tests;
