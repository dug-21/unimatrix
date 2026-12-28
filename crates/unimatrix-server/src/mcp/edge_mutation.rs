//! `context_edge` write path: apply one validated edge mutation and record it in
//! `audit_log` (GH #1146).

use serde::Serialize;
use sqlx::sqlite::SqliteRow;
use sqlx::{FromRow, Row};
use unimatrix_core::{CoreError, Store};
use unimatrix_engine::graph::RelationType;
use unimatrix_store::StoreError;

use crate::error::ServerError;
use crate::infra::audit::{AuditEvent, Outcome};
use crate::infra::registry::Capability;
use crate::mcp::edge_write::EDGE_SOURCE_AGENT;
use crate::server::UnimatrixServer;
use crate::services::{AuditContext, CallerId};

/// A `graph_edges` row without its `id`, values as stored.
///
/// Field names are the audit-metadata JSON keys: additive-only, never rename or remove.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct EdgeRow {
    pub source_id: i64,
    pub target_id: i64,
    pub relation_type: String,
    pub weight: f64,
    pub created_at: i64,
    pub created_by: String,
    pub source: String,
    pub bootstrap_only: i64,
    /// Nullable column (`co_access` rows store NULL).
    pub metadata: Option<String>,
}

impl FromRow<'_, SqliteRow> for EdgeRow {
    fn from_row(row: &SqliteRow) -> Result<Self, sqlx::Error> {
        Ok(EdgeRow {
            source_id: row.try_get("source_id")?,
            target_id: row.try_get("target_id")?,
            relation_type: row.try_get("relation_type")?,
            weight: row.try_get("weight")?,
            created_at: row.try_get("created_at")?,
            created_by: row.try_get("created_by")?,
            source: row.try_get("source")?,
            bootstrap_only: row.try_get("bootstrap_only")?,
            metadata: row.try_get("metadata")?,
        })
    }
}

/// Rows a mutation actually removed and inserted. Order is unspecified.
#[derive(Debug, Default)]
pub(crate) struct EdgeChange {
    pub removed: Vec<EdgeRow>,
    pub inserted: Vec<EdgeRow>,
}

impl EdgeChange {
    pub(crate) fn is_empty(&self) -> bool {
        self.removed.is_empty() && self.inserted.is_empty()
    }
}

/// A `context_edge` mode with its targets, already validated by the handler.
#[derive(Debug, Clone, Copy)]
pub(crate) enum EdgeMutation {
    Add { target_id: u64 },
    Remove { target_id: u64 },
    Redirect { target_id: u64, new_target_id: u64 },
}

/// `context_edge` audit metadata. All keys are always present; additive-only.
#[derive(Debug, Serialize)]
struct EdgeAuditMetadata<'a> {
    mode: &'static str,
    edge_type: &'static str,
    source_id: u64,
    target_id: u64,
    new_target_id: Option<u64>,
    removed: &'a [EdgeRow],
    inserted: &'a [EdgeRow],
}

/// Delete the edge to `remove_target` and/or insert the edge to `insert_target` in
/// one transaction, returning the rows that changed.
///
/// `Contradicts` covers both directions. Idempotent: deleting a missing edge or
/// inserting an existing one changes nothing. Rows are decoded before the commit, so
/// an error always means nothing was written.
pub(crate) async fn apply_edge_change(
    store: &Store,
    source_id: u64,
    remove_target: Option<u64>,
    insert_target: Option<u64>,
    relation_type: &str,
    created_at: u64,
) -> Result<EdgeChange, sqlx::Error> {
    // (?3, ?4) is the reverse pair for Contradicts; otherwise it repeats (?1, ?2),
    // which neither statement can apply twice.
    let second_pair = |target_id: u64| {
        if relation_type == RelationType::Contradicts.as_str() {
            (target_id as i64, source_id as i64)
        } else {
            (source_id as i64, target_id as i64)
        }
    };

    let mut change = EdgeChange::default();
    // RAII transaction: dropped without commit, it rolls back (lesson #2269).
    let mut txn = store.write_pool_server().begin().await?;

    if let Some(target_id) = remove_target {
        let (second_source, second_target) = second_pair(target_id);
        change.removed = sqlx::query_as(
            "DELETE FROM graph_edges \
             WHERE ((source_id = ?1 AND target_id = ?2) OR (source_id = ?3 AND target_id = ?4)) \
               AND relation_type = ?5 \
             RETURNING source_id, target_id, relation_type, weight, created_at, created_by, \
                       source, bootstrap_only, metadata",
        )
        .bind(source_id as i64)
        .bind(target_id as i64)
        .bind(second_source)
        .bind(second_target)
        .bind(relation_type)
        .fetch_all(&mut *txn)
        .await?;
    }

    if let Some(target_id) = insert_target {
        let (second_source, second_target) = second_pair(target_id);
        change.inserted = sqlx::query_as(
            "INSERT OR IGNORE INTO graph_edges \
             (source_id, target_id, relation_type, weight, created_at, created_by, source, \
              bootstrap_only, metadata) \
             VALUES (?1, ?2, ?5, 1.0, ?6, ?7, ?7, 0, ''), (?3, ?4, ?5, 1.0, ?6, ?7, ?7, 0, '') \
             RETURNING source_id, target_id, relation_type, weight, created_at, created_by, \
                       source, bootstrap_only, metadata",
        )
        .bind(source_id as i64)
        .bind(target_id as i64)
        .bind(second_source)
        .bind(second_target)
        .bind(relation_type)
        .bind(created_at as i64)
        .bind(EDGE_SOURCE_AGENT)
        .fetch_all(&mut *txn)
        .await?;
    }

    txn.commit().await?;
    Ok(change)
}

impl UnimatrixServer {
    /// Apply a validated `context_edge` mutation, then audit it in one row if it changed
    /// anything.
    ///
    /// Uses one unit of the caller's write budget, shared with store, correct and tag but
    /// not with searches and briefings (GH #1185, #1196). A rate-limited call, a no-op and
    /// a SQL error write no row. The row is emitted only after the commit: the write pool
    /// may hold a single connection.
    pub(crate) async fn mutate_edge(
        &self,
        source_id: u64,
        edge_type: RelationType,
        mutation: EdgeMutation,
        created_at: u64,
        audit_ctx: &AuditContext,
        caller_id: &CallerId,
    ) -> Result<EdgeChange, ServerError> {
        self.services
            .store_ops
            .gateway
            .check_write_rate(caller_id)?;

        let edge_type = edge_type.as_str();
        let (mode, target_id, new_target_id, remove, insert) = match mutation {
            EdgeMutation::Add { target_id } => ("add", target_id, None, None, Some(target_id)),
            EdgeMutation::Remove { target_id } => {
                ("remove", target_id, None, Some(target_id), None)
            }
            EdgeMutation::Redirect {
                target_id,
                new_target_id: new,
            } => ("redirect", target_id, Some(new), Some(target_id), Some(new)),
        };

        let change = apply_edge_change(
            &self.entry_store,
            source_id,
            remove,
            insert,
            edge_type,
            created_at,
        )
        .await
        .map_err(|e| {
            tracing::warn!(mode, edge_type, source_id, target_id, new_target_id, error = %e,
                "context_edge: write failed");
            ServerError::Core(CoreError::Store(StoreError::Database(e.into())))
        })?;

        // audit_log is append-only: it grows with real changes, not calls.
        if change.is_empty() {
            return Ok(change);
        }

        let metadata = match serde_json::to_string(&EdgeAuditMetadata {
            mode,
            edge_type,
            source_id,
            target_id,
            new_target_id,
            removed: &change.removed,
            inserted: &change.inserted,
        }) {
            Ok(metadata) => metadata,
            Err(e) => {
                // Already committed: skip the row rather than record "{}" (#5468).
                tracing::warn!(mode, edge_type, source_id, target_id, error = %e,
                    "context_edge: audit metadata serialization failed; audit row skipped");
                return Ok(change);
            }
        };

        let retarget = new_target_id.map_or_else(String::new, |id| format!(" => #{id}"));
        self.audit_fire_and_forget(AuditEvent {
            operation: "context_edge".to_string(),
            target_ids: [source_id, target_id]
                .into_iter()
                .chain(new_target_id)
                .collect(),
            outcome: Outcome::Success,
            detail: format!(
                "context_edge {mode} {edge_type} #{source_id} -> #{target_id}{retarget}: \
                 removed {}, inserted {}",
                change.removed.len(),
                change.inserted.len()
            ),
            capability_used: Capability::Write.as_audit_str().to_string(),
            // The client name is in agent_attribution only, as for context_tag (#5610).
            metadata,
            ..audit_ctx.event_base()
        });

        Ok(change)
    }
}

#[cfg(test)]
#[path = "edge_mutation_tests.rs"]
mod tests;
