//! One-shot exceptions to strict registry insertion for provisioned slugs (#1217).
use std::path::Path;

use sqlx::{Row, SqliteConnection};
use unimatrix_store::registry::{BootstrapAgent, bootstrap_agents};
use unimatrix_store::{Capability, TrustLevel};

use crate::format::AgentRegistryRow;
use crate::infra::registry::PROTECTED_AGENTS;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Debug)]
pub(super) struct Seeds<'a> {
    pending: Vec<(&'a Path, BootstrapAgent, bool)>,
}

impl<'a> Seeds<'a> {
    /// Snapshot only pre-existing keys, under BEGIN IMMEDIATE. Compare raw policy
    /// in SQLite: agent_get normalizes invalid values and uses another connection.
    pub(super) async fn snapshot(
        conn: &mut SqliteConnection,
        db: Option<&'a Path>,
    ) -> Result<Self> {
        let mut pending = Vec::new();
        if let Some(db) = db {
            let seeds = bootstrap_agents()?;
            let mut query = sqlx::query(
                "SELECT agent_id, trust_level, capabilities,
                        allowed_topics IS NULL AND allowed_categories IS NULL AND active = 1 AS unrestricted
                 FROM agent_registry WHERE agent_id IN (?1, ?2, ?3)",
            );
            for seed in &seeds {
                query = query.bind(seed.id);
            }
            let rows = query.fetch_all(conn).await?;
            for row in rows {
                let id = row.try_get::<&str, _>("agent_id")?;
                let seed = seeds
                    .iter()
                    .find(|s| s.id == id)
                    .ok_or("unexpected bootstrap identity")?;
                let pristine = row
                    .try_get::<i64, _>("trust_level")
                    .is_ok_and(|v| v == seed.trust)
                    && row
                        .try_get::<&str, _>("capabilities")
                        .is_ok_and(|v| v == seed.capabilities)
                    && row.try_get::<bool, _>("unrestricted")?;
                pending.push((db, seed.clone(), pristine));
            }
        }
        Ok(Self { pending })
    }

    pub(super) async fn restore(
        &mut self,
        conn: &mut SqliteConnection,
        row: &AgentRegistryRow,
    ) -> Result<()> {
        let Some(index) = self
            .pending
            .iter()
            .position(|(_, s, _)| s.id == row.agent_id)
        else {
            return super::inserters::insert_agent_registry(conn, row).await;
        };
        // A duplicate dump key must now take the strict INSERT path, even if
        // this first row happens to be byte-for-byte identical to the seed.
        let (db, seed, pristine) = self.pending.swap_remove(index);
        let conflict = |reason: &str| format!("{}: {}: {reason}", db.display(), seed.id);
        if !pristine {
            return Err(conflict("modified target policy").into());
        }
        if PROTECTED_AGENTS.contains(&seed.id) {
            if row.trust_level != seed.trust
                || row.capabilities != seed.capabilities
                || row.allowed_topics.is_some()
                || row.allowed_categories.is_some()
                || row.active != 1
            {
                return Err(conflict("divergent protected policy").into());
            }
        } else if !valid_policy(row) {
            return Err(conflict("invalid backup policy").into());
        }
        let result = sqlx::query(
            "UPDATE agent_registry SET trust_level=?2, capabilities=?3, allowed_topics=?4,
                    allowed_categories=?5, enrolled_at=?6, last_seen_at=?7, active=?8
             WHERE agent_id=?1",
        )
        .bind(&row.agent_id)
        .bind(row.trust_level)
        .bind(&row.capabilities)
        .bind(&row.allowed_topics)
        .bind(&row.allowed_categories)
        .bind(row.enrolled_at)
        .bind(row.last_seen_at)
        .bind(row.active)
        .execute(conn)
        .await?;
        if result.rows_affected() != 1 {
            return Err(conflict("expected exactly one bootstrap row").into());
        }
        Ok(())
    }
}

// Trusted backups may customize the enrollable implant. Validate the wire
// representation without re-serializing it or dropping unknown permissions.
fn valid_policy(row: &AgentRegistryRow) -> bool {
    matches!(row.active, 0 | 1)
        && u8::try_from(row.trust_level).is_ok_and(|v| TrustLevel::try_from(v).is_ok())
        && serde_json::from_str::<Vec<u8>>(&row.capabilities)
            .is_ok_and(|caps| caps.into_iter().all(|v| Capability::try_from(v).is_ok()))
        && [&row.allowed_topics, &row.allowed_categories]
            .into_iter()
            .flatten()
            .all(|s| serde_json::from_str::<Vec<String>>(s).is_ok())
}
