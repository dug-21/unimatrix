//! Cross-cutting infrastructure modules.
//!
//! Contains shared utilities used by both MCP and UDS transports:
//! agent registry, session management, audit logging, validation,
//! content scanning, and other infrastructure concerns.

pub mod audit;
pub mod categories;
pub mod coherence;
pub mod config;
pub mod contradiction;
pub mod daemon;
pub mod embed_handle;
pub mod hash;
pub mod legacy_token_config;
pub mod nli_handle;
pub mod outcome_tags;
pub mod pidfile;
pub mod rayon_pool;
pub mod registry;
pub mod scanning;
pub mod session;
pub mod session_transcript;
pub mod shutdown;
pub mod timeout;
pub mod transcript_activity;
pub mod transcript_hold;
pub mod umask;
pub mod usage_dedup;
pub mod validation;
pub mod vector_boot;

pub use rayon_pool::{RayonError, RayonPool};
