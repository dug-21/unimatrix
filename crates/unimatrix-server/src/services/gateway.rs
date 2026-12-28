//! SecurityGateway: S1 content scanning, S2 rate limiting, S3 input validation,
//! S4 quarantine exclusion, S5 structured audit emission.

use std::sync::Arc;

use unimatrix_core::Status;

use crate::infra::audit::{AuditEvent, AuditLog, Outcome};
use crate::infra::scanning::ContentScanner;
use crate::services::{AuditContext, AuditSource, CallerId, ServiceError};
pub(crate) use rate_limiter::RateLimitConfig;
use rate_limiter::{RateClass, RateLimiter};

#[path = "rate_limiter.rs"]
mod rate_limiter;

/// Non-fatal scan detection on search queries.
#[allow(dead_code)]
pub(crate) struct ScanWarning {
    pub category: String,
    pub description: String,
    pub matched_text: String,
}

// ---------------------------------------------------------------------------
// SecurityGateway
// ---------------------------------------------------------------------------

/// Security gateway enforcing S1/S2/S3/S4/S5 invariants.
///
/// Injected into services via Arc. Services call gateway methods internally
/// at the appropriate pipeline points (ADR-001 hybrid injection pattern).
pub(crate) struct SecurityGateway {
    pub(crate) audit: Arc<AuditLog>,
    rate_limiter: RateLimiter,
}

impl SecurityGateway {
    pub(crate) fn with_rate_config(audit: Arc<AuditLog>, config: RateLimitConfig) -> Self {
        SecurityGateway {
            audit,
            rate_limiter: RateLimiter::new(
                config.search_limit,
                config.write_limit,
                config.window_secs,
            ),
        }
    }

    /// S2: Check the caller's search budget, shared by searches and briefings.
    pub(crate) fn check_search_rate(&self, caller: &CallerId) -> Result<(), ServiceError> {
        self.rate_limiter.check_rate(caller, RateClass::Search)
    }

    /// S2: Check the caller's write budget, shared by store, correct, tag and edge.
    pub(crate) fn check_write_rate(&self, caller: &CallerId) -> Result<(), ServiceError> {
        self.rate_limiter.check_rate(caller, RateClass::Write)
    }

    /// S1+S3: Validate and scan a search query.
    ///
    /// Returns `Ok(Some(ScanWarning))` if injection pattern detected (warn, not reject).
    /// Returns `Ok(None)` if clean.
    /// Returns `Err(ServiceError::ValidationFailed)` if input fails S3 bounds.
    pub(crate) fn validate_search_query(
        &self,
        query: &str,
        k: usize,
        audit_ctx: &AuditContext,
    ) -> Result<Option<ScanWarning>, ServiceError> {
        // S3: Query length
        if query.len() > 10_000 {
            return Err(ServiceError::ValidationFailed(
                "query exceeds 10000 characters".to_string(),
            ));
        }

        // S3: k range
        if k == 0 || k > 100 {
            return Err(ServiceError::ValidationFailed(
                "k must be between 1 and 100".to_string(),
            ));
        }

        // S3: Control character check (allow \n, \t)
        for ch in query.chars() {
            if ch.is_control() && ch != '\n' && ch != '\t' {
                return Err(ServiceError::ValidationFailed(
                    "query contains control characters".to_string(),
                ));
            }
        }

        // S1: Content scan (warn mode) -- skip for Internal callers
        if matches!(&audit_ctx.source, AuditSource::Internal { .. }) {
            return Ok(None);
        }

        let scanner = ContentScanner::global();
        match scanner.scan(query) {
            Err(scan_result) => {
                let warning = ScanWarning {
                    category: scan_result.category.to_string(),
                    description: scan_result.description.to_string(),
                    matched_text: scan_result.matched_text,
                };

                // S5: Log the warning via audit
                self.emit_audit(AuditEvent {
                    operation: "security_scan_warning".to_string(),
                    target_ids: vec![],
                    outcome: Outcome::Success,
                    detail: format!(
                        "search query scan warning: {} ({})",
                        warning.category, warning.description
                    ),
                    ..audit_ctx.event_base()
                });

                Ok(Some(warning))
            }
            Ok(()) => Ok(None),
        }
    }

    /// S1+S3: Validate and scan a store/correct operation.
    ///
    /// Hard-rejects on injection/PII match (returns `ServiceError::ContentRejected`).
    /// Skips S1 content scan when `audit_ctx.source` is `AuditSource::Internal` (ADR-002).
    pub(crate) fn validate_write(
        &self,
        title: &str,
        content: &str,
        _category: &str,
        tags: &[String],
        audit_ctx: &AuditContext,
    ) -> Result<(), ServiceError> {
        // S3: Title validation
        if title.is_empty() {
            return Err(ServiceError::ValidationFailed(
                "title cannot be empty".to_string(),
            ));
        }
        if title.len() > 500 {
            return Err(ServiceError::ValidationFailed(
                "title exceeds 500 characters".to_string(),
            ));
        }

        // S3: Content validation
        if content.is_empty() {
            return Err(ServiceError::ValidationFailed(
                "content cannot be empty".to_string(),
            ));
        }
        if content.len() > 50_000 {
            return Err(ServiceError::ValidationFailed(
                "content exceeds 50000 characters".to_string(),
            ));
        }

        // S3: Control characters in title (allow \n, \t)
        for ch in title.chars() {
            if ch.is_control() && ch != '\n' && ch != '\t' {
                return Err(ServiceError::ValidationFailed(
                    "title contains control characters".to_string(),
                ));
            }
        }

        // S3: Tag validation
        for tag in tags {
            if tag.is_empty() {
                return Err(ServiceError::ValidationFailed("empty tag".to_string()));
            }
            if tag.len() > 100 {
                return Err(ServiceError::ValidationFailed(
                    "tag exceeds 100 characters".to_string(),
                ));
            }
        }

        // S1: Content scan -- skip for Internal callers (ADR-002)
        if !matches!(&audit_ctx.source, AuditSource::Internal { .. }) {
            // Scan content for injection + PII
            if let Err(scan_result) = ContentScanner::global().scan(content) {
                return Err(ServiceError::ContentRejected {
                    category: scan_result.category.to_string(),
                    description: scan_result.description.to_string(),
                });
            }

            // Scan title for injection only
            if let Err(scan_result) = ContentScanner::global().scan_title(title) {
                return Err(ServiceError::ContentRejected {
                    category: scan_result.category.to_string(),
                    description: scan_result.description.to_string(),
                });
            }
        }

        Ok(())
    }

    /// S4: Returns true if the entry should be excluded from results.
    pub(crate) fn is_quarantined(status: &Status) -> bool {
        *status == Status::Quarantined
    }

    /// S5: Emit an audit event (fire-and-forget, never blocks caller).
    ///
    /// Uses `spawn_blocking` to keep `store.lock_conn()` off the async
    /// runtime thread (#176). Falls back to a direct call when no tokio
    /// runtime is available (e.g., unit tests).
    pub(crate) fn emit_audit(&self, event: AuditEvent) {
        if tokio::runtime::Handle::try_current().is_ok() {
            let audit = Arc::clone(&self.audit);
            let _detached = tokio::task::spawn_blocking(move || {
                let _ = audit.log_event(event);
            });
        } else {
            let _ = self.audit.log_event(event);
        }
    }

    /// Create a permissive gateway for unit tests (no-op audit, unlimited rate).
    #[cfg(test)]
    pub(crate) fn new_permissive() -> Self {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let dir = tempfile::tempdir().expect("tempdir");
        let store = rt
            .block_on(unimatrix_store::SqlxStore::open(
                &dir.path().join("test.db"),
                unimatrix_store::pool_config::PoolConfig::default(),
            ))
            .expect("store");
        let audit = AuditLog::new(Arc::new(store));
        std::mem::forget(dir);
        SecurityGateway {
            audit: Arc::new(audit),
            rate_limiter: RateLimiter::new(u32::MAX, u32::MAX, 3600),
        }
    }
}

#[cfg(test)]
#[path = "gateway_tests.rs"]
mod gateway_tests;
