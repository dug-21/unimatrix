//! MCP tool handler context.
//!
//! ToolContext encapsulates the pre-validation ceremony that every MCP tool
//! handler repeats: identity resolution, format parsing, and AuditContext
//! construction (ADR-002).

use crate::infra::registry::TrustLevel;
use crate::mcp::response::ResponseFormat;
use crate::services::{AuditContext, CallerId};

/// Pre-validated context available to every MCP tool handler.
///
/// Constructed via `UnimatrixServer::build_context_with_external_identity()`.
/// Capability checking is a separate `UnimatrixServer::require_cap()` call
/// because different tools require different capabilities.
pub(crate) struct ToolContext {
    /// Resolved agent identity.
    pub agent_id: String,
    /// Agent trust level.
    pub trust_level: TrustLevel,
    /// Parsed response format.
    pub format: ResponseFormat,
    /// Pre-built audit context for service calls.
    pub audit_ctx: AuditContext,
    /// Typed caller identity for rate limiting.
    pub caller_id: CallerId,
    /// Client name declared at MCP `initialize` and fixed for the session; a tool
    /// parameter cannot change it. Not authenticated (ADR-007 vnc-014, #6198).
    ///
    /// Read from the session's rmcp `peer_info()`, capped at 256 chars.
    /// `None` when the client declared no name.
    ///
    /// Used to populate `AuditEvent.agent_attribution` and `AuditEvent.metadata`.
    /// MUST NOT be confused with `agent_id` (which is agent-declared per call).
    pub client_type: Option<String>,
    /// Token-mode capability ceiling (vnc-050 ADR-003). None = no ceiling
    /// (stdio, UDS, legacy token).
    // rationale: read by `require_cap` (vnc-050 Wave 1).
    #[allow(dead_code)]
    pub cap_ceiling: Option<crate::mcp::cap_ceiling::CapCeiling>,
}
