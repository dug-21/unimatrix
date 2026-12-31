#![forbid(unsafe_code)]

mod compaction;
mod config;
mod data_ids;
mod dump_check;
mod error;
mod filter;
mod graph_rebuild;
mod index;
mod metadata;
mod persistence;
mod saved_index;

#[cfg(test)]
mod reachability_tests;
#[cfg(any(test, feature = "test-support"))]
pub mod test_helpers;

pub use compaction::{CompactedGraph, CompactionPermit};
pub use config::VectorConfig;
pub use error::{Result, VectorError};
pub use index::{SearchResult, VectorIndex};
pub use metadata::{names_other_directory, saved_basename};
pub use saved_index::SavedIndex;
