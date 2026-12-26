#![forbid(unsafe_code)]

mod config;
mod error;
mod filter;
mod graph_rebuild;
mod index;
mod persistence;

#[cfg(test)]
mod reachability_tests;
#[cfg(any(test, feature = "test-support"))]
pub mod test_helpers;

pub use config::VectorConfig;
pub use error::{Result, VectorError};
pub use index::{SearchResult, VectorIndex};
