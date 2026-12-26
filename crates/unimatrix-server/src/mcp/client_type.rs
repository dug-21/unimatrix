//! Client name declared at MCP `initialize` (ADR-001 vnc-014, #6196).
//!
//! rmcp keeps each session's initialize params on its `Peer`, on stdio, UDS and
//! stateful HTTP, so the server holds no client-identity state of its own.

use rmcp::model::InitializeRequestParams;

/// Longest client name recorded, in Unicode scalar values (NFR-02).
const MAX_CLIENT_NAME_CHARS: usize = 256;

/// The session's client name: control characters stripped (including `\n` and
/// `\t`), then capped at 256 chars. `None` when absent or nothing is left.
///
/// `peer_info` holds the raw client-supplied name, so both apply on every read,
/// from the borrowed value: never clone the raw name.
pub(crate) fn client_type_from(info: Option<&InitializeRequestParams>) -> Option<String> {
    let name: String = info?
        .client_info
        .name
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_CLIENT_NAME_CHARS)
        .collect();
    (!name.is_empty()).then_some(name)
}

/// Log a client name that will be recorded blank, stripped or truncated.
/// Logs counts only, never the raw name.
pub(crate) fn warn_on_client_name(name: &str) {
    let stripped = name.chars().filter(|c| c.is_control()).count();
    if stripped > 0 {
        tracing::warn!(stripped, "control characters stripped from clientInfo.name");
    }
    let kept = name.chars().count() - stripped;
    if kept == 0 {
        tracing::warn!(
            "clientInfo.name empty on initialize — agent_attribution will be blank for this session"
        );
        return;
    }
    if kept > MAX_CLIENT_NAME_CHARS {
        tracing::warn!(
            original_len = kept,
            "clientInfo.name truncated to 256 chars"
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::Duration;

    use rmcp::model::{ClientCapabilities, Implementation};

    use super::*;
    use crate::infra::audit::AuditEvent;
    use crate::server::UnimatrixServer;

    /// Poll the audit log until `n` rows for `operation` exist; returns them in
    /// insertion order. Audit writes are fire-and-forget, so callers must poll.
    pub(crate) async fn audit_rows(
        server: &UnimatrixServer,
        operation: &str,
        n: usize,
    ) -> Vec<AuditEvent> {
        let poll = async {
            loop {
                let mut rows = Vec::new();
                let mut id = 1;
                while let Some(row) = server.store.read_audit_event(id).await.expect("read audit") {
                    if row.operation == operation {
                        rows.push(row);
                    }
                    id += 1;
                }
                if rows.len() >= n {
                    return rows;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(15), poll)
            .await
            .unwrap_or_else(|_| panic!("timed out waiting for {n} {operation} audit rows"))
    }

    /// Assert both attribution fields of a row whose metadata holds only the client name.
    pub(crate) fn assert_attributed(row: &AuditEvent, name: &str) {
        assert_eq!(row.agent_attribution, name, "row: {row:?}");
        let metadata: serde_json::Value = serde_json::from_str(&row.metadata).expect("json");
        assert_eq!(metadata, serde_json::json!({"client_type": name}));
    }

    fn resolve(name: &str) -> Option<String> {
        client_type_from(Some(&InitializeRequestParams::new(
            ClientCapabilities::default(),
            Implementation::new(name, "0"),
        )))
    }

    #[test]
    fn test_client_type_from_absent_or_empty_returns_none() {
        assert_eq!(client_type_from(None), None);
        assert_eq!(resolve(""), None);
    }

    #[test]
    fn test_client_type_from_256_chars_returned_unchanged() {
        assert_eq!(
            resolve("codex-mcp-client").as_deref(),
            Some("codex-mcp-client")
        );
        let name = "a".repeat(256);
        assert_eq!(resolve(&name), Some(name));
    }

    #[test]
    fn test_client_type_from_257_chars_capped() {
        assert_eq!(resolve(&"x".repeat(257)), Some("x".repeat(256)));
    }

    #[test]
    fn test_client_type_from_control_chars_stripped() {
        assert_eq!(
            resolve("co\ndex\t\r\u{1b}[31m\0\u{7f}\u{85}-cli").as_deref(),
            Some("codex[31m-cli")
        );
    }

    #[test]
    fn test_client_type_from_only_control_chars_returns_none() {
        assert_eq!(resolve("\n\t\0\u{1b}\u{9f}"), None);
    }

    #[test]
    fn test_client_type_from_cap_applies_after_strip() {
        let name = format!("{}{}", "\n".repeat(300), "x".repeat(257));
        assert_eq!(resolve(&name), Some("x".repeat(256)));
    }

    #[test]
    fn test_client_type_from_multibyte_capped_on_char_boundary() {
        let kept = format!("{}\u{1F600}", "b".repeat(255));
        assert_eq!(resolve(&kept), Some(kept.clone()));
        assert_eq!(resolve(&format!("{kept}\u{1F600}")), Some(kept));
    }

    const BLANK: &str = "clientInfo.name empty on initialize";
    const STRIPPED: &str = "control characters stripped from clientInfo.name";
    const TRUNCATED: &str = "clientInfo.name truncated to 256 chars";

    /// Exactly the `expected` warnings were logged, in order.
    fn check_logs(lines: &[&str], expected: &[&str]) -> Result<(), String> {
        let matches = lines.len() == expected.len()
            && lines
                .iter()
                .zip(expected)
                .all(|(line, want)| line.contains("WARN") && line.contains(want));
        matches
            .then_some(())
            .ok_or_else(|| format!("expected {expected:?}, got {lines:?}"))
    }

    #[tracing_test::traced_test]
    #[test]
    fn test_warn_on_client_name_clean_logs_nothing() {
        warn_on_client_name("codex-mcp-client");
        warn_on_client_name(&"\u{1F600}".repeat(256));
        logs_assert(|lines| check_logs(lines, &[]));
    }

    #[tracing_test::traced_test]
    #[test]
    fn test_warn_on_client_name_empty_warns_blank() {
        warn_on_client_name("");
        logs_assert(|lines| check_logs(lines, &[BLANK]));
    }

    #[tracing_test::traced_test]
    #[test]
    fn test_warn_on_client_name_over_256_chars_warns_truncated() {
        warn_on_client_name(&"x".repeat(257));
        logs_assert(|lines| check_logs(lines, &[TRUNCATED]));
        assert!(logs_contain("original_len=257"));
        assert!(!logs_contain("xxx"), "raw name must not be logged");
    }

    #[tracing_test::traced_test]
    #[test]
    fn test_warn_on_client_name_control_chars_warns_stripped() {
        warn_on_client_name("forged\nline\t");
        logs_assert(|lines| check_logs(lines, &[STRIPPED]));
        assert!(logs_contain("stripped=2"));
        assert!(!logs_contain("forged"), "raw name must not be logged");
    }

    #[tracing_test::traced_test]
    #[test]
    fn test_warn_on_client_name_combined_conditions_warn_for_each() {
        warn_on_client_name("\n\t");
        warn_on_client_name(&format!("\n{}", "x".repeat(257)));
        logs_assert(|lines| check_logs(lines, &[STRIPPED, BLANK, STRIPPED, TRUNCATED]));
    }
}
