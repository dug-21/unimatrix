//! Transport-provided audit identity shared by every service (vnc-006).

use crate::infra::audit::AuditEvent;
use crate::infra::registry::TrustLevel;

/// Transport-provided context for audit and retrospective compatibility.
///
/// Fields are part of the service contract; some are consumed by audit emission
/// which will be fully migrated to services in a follow-up.
#[allow(dead_code)]
pub(crate) struct AuditContext {
    pub source: AuditSource,
    pub caller_id: String,
    pub session_id: Option<String>,
    pub feature_cycle: Option<String>,
}

/// Identifies the caller's transport origin.
#[allow(dead_code)]
pub(crate) enum AuditSource {
    Mcp {
        agent_id: String,
        trust_level: TrustLevel,
        /// Client name declared at MCP `initialize` (ADR-001 vnc-014, #6196).
        client_type: Option<String>,
    },
    Uds {
        uid: u32,
        pid: Option<u32>,
        session_id: String,
    },
    Internal {
        service: String,
    },
}

impl AuditContext {
    /// Audit event pre-filled with this caller's identity: session id, agent id,
    /// `agent_attribution` and `metadata`. Emit sites set the operation fields.
    ///
    /// Only MCP callers declare a client name; the rest get `""` and `{}`.
    pub(crate) fn event_base(&self) -> AuditEvent {
        let client_type = match &self.source {
            AuditSource::Mcp { client_type, .. } => {
                client_type.as_deref().filter(|name| !name.is_empty())
            }
            AuditSource::Uds { .. } | AuditSource::Internal { .. } => None,
        };
        AuditEvent {
            session_id: self.session_id.clone().unwrap_or_default(),
            agent_id: self.caller_id.clone(),
            agent_attribution: client_type.unwrap_or_default().to_string(),
            metadata: match client_type {
                Some(name) => serde_json::json!({ "client_type": name }).to_string(),
                None => "{}".to_string(),
            },
            ..AuditEvent::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(source: AuditSource) -> AuditEvent {
        AuditContext {
            source,
            caller_id: "agent".to_string(),
            session_id: Some("sess".to_string()),
            feature_cycle: None,
        }
        .event_base()
    }

    fn mcp(client_type: Option<&str>) -> AuditSource {
        AuditSource::Mcp {
            agent_id: "agent".to_string(),
            trust_level: TrustLevel::Internal,
            client_type: client_type.map(str::to_string),
        }
    }

    #[test]
    fn test_event_base_mcp_named_client_is_attributed() {
        let event = base(mcp(Some("quo\"ted")));
        assert_eq!(event.session_id, "sess");
        assert_eq!(event.agent_id, "agent");
        assert_eq!(event.agent_attribution, "quo\"ted");
        let metadata: serde_json::Value = serde_json::from_str(&event.metadata).unwrap();
        assert_eq!(metadata, serde_json::json!({"client_type": "quo\"ted"}));
        assert_eq!(event.credential_type, "none");
    }

    #[test]
    fn test_event_base_without_client_name_is_blank() {
        let uds = AuditSource::Uds {
            uid: 1000,
            pid: None,
            session_id: "sess".to_string(),
        };
        let internal = AuditSource::Internal {
            service: "svc".to_string(),
        };
        for source in [mcp(None), mcp(Some("")), uds, internal] {
            let event = base(source);
            assert_eq!(event.agent_id, "agent");
            assert_eq!(event.agent_attribution, "");
            assert_eq!(event.metadata, "{}");
        }
    }
}
