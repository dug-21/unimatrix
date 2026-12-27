//! MCP transport layer modules.
//!
//! Contains MCP tool handlers, identity resolution, response formatting,
//! and ToolContext for handler ceremony reduction.

pub(crate) mod activity_fold_handler;
pub(crate) mod cap_ceiling;
pub(crate) mod client_type;
pub(crate) mod context;
pub(crate) mod distill_handler;
pub(crate) mod distill_scope;
pub(crate) mod edge_mutation;
pub(crate) mod edge_write;
pub(crate) mod get_edges;
pub(crate) mod graph_read;
pub mod identity;
pub mod knowledge_reuse;
pub mod response;
pub(crate) mod review_aggregates;
mod serde_util;
pub mod tools;

// ADR-004 vnc-018: EdgeRecord re-exported here for #597/#598 consumers.
pub use graph_read::EdgeRecord;
