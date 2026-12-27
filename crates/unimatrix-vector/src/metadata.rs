//! `unimatrix-vector.meta`: `key=value` lines that describe the saved graph and data files.
//! Unknown keys are ignored, so older versions can read newer files.

use std::path::Path;

use crate::data_ids::MAX_DATA_ID;
use crate::dump_check::Checksums;
use crate::error::{Result, VectorError};

pub(crate) const METADATA_FILENAME: &str = "unimatrix-vector.meta";
pub(crate) const DUMP_BASENAME: &str = "unimatrix";

#[derive(Debug)]
pub(crate) struct Metadata {
    pub(crate) basename: String,
    pub(crate) point_count: Option<usize>,
    pub(crate) dimension: Option<usize>,
    pub(crate) next_data_id: u64,
    /// Builder of the graph; 0 when missing or unreadable.
    pub(crate) graph_revision: u32,
    /// `None` for an empty index and for files of older versions.
    pub(crate) checksums: Option<Checksums>,
    /// Every entry still has to be embedded again. It is saved so that a restart, or the
    /// checksums written by a shutdown, cannot cancel the repair.
    pub(crate) reembed_pending: bool,
}

impl Metadata {
    pub(crate) fn parse(contents: &str) -> Result<Self> {
        let mut basename = None;
        let mut point_count = None;
        let mut dimension = None;
        let mut next_data_id = None;
        let mut graph_revision = 0;
        let mut graph_sha256 = None;
        let mut data_sha256 = None;
        let mut reembed_pending = false;

        for (key, value) in contents.lines().filter_map(|line| line.split_once('=')) {
            let (key, value) = (key.trim(), value.trim());
            match key {
                "basename" => basename = Some(parse_basename(value)?),
                "point_count" => point_count = Some(parse_number(key, value)?),
                "dimension" => dimension = Some(parse_number(key, value)?),
                "next_data_id" => next_data_id = Some(parse_number(key, value)?),
                "graph_revision" => graph_revision = value.parse().unwrap_or(0),
                "graph_sha256" => graph_sha256 = Some(parse_sha256(key, value)?),
                "data_sha256" => data_sha256 = Some(parse_sha256(key, value)?),
                "reembed_pending" => reembed_pending = value != "0",
                _ => {}
            }
        }

        let missing = |key| VectorError::Persistence(format!("missing '{key}' in metadata"));
        let next_data_id = next_data_id.ok_or_else(|| missing("next_data_id"))?;
        if next_data_id > MAX_DATA_ID {
            return Err(invalid("next_data_id", "out of range"));
        }
        let checksums = match (graph_sha256, data_sha256) {
            (Some(graph), Some(data)) => Some(Checksums { graph, data }),
            (None, None) => None,
            (Some(_), None) => return Err(missing("data_sha256")),
            (None, Some(_)) => return Err(missing("graph_sha256")),
        };
        Ok(Metadata {
            basename: basename.ok_or_else(|| missing("basename"))?,
            point_count,
            dimension,
            next_data_id,
            graph_revision,
            checksums,
            reembed_pending,
        })
    }

    pub(crate) fn render(&self) -> String {
        let mut text = format!("basename={}\n", self.basename);
        let mut line = |key: &str, value: &dyn std::fmt::Display| {
            text.push_str(&format!("{key}={value}\n"));
        };
        if let Some(point_count) = &self.point_count {
            line("point_count", point_count);
        }
        if let Some(dimension) = &self.dimension {
            line("dimension", dimension);
        }
        line("next_data_id", &self.next_data_id);
        if self.graph_revision > 0 {
            line("graph_revision", &self.graph_revision);
        }
        if let Some(checksums) = &self.checksums {
            line("graph_sha256", &checksums.graph);
            line("data_sha256", &checksums.data);
        }
        if self.reembed_pending {
            line("reembed_pending", &1);
        }
        text
    }
}

/// `next_data_id` from the metadata file in `dir`, even if the rest of it is damaged.
pub(crate) fn read_next_data_id(dir: &Path) -> Option<u64> {
    let bytes = std::fs::read(dir.join(METADATA_FILENAME)).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let value = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == "next_data_id")?
        .1;
    let next = value.trim().parse().ok()?;
    (next <= MAX_DATA_ID).then_some(next)
}

fn invalid(key: &str, reason: impl std::fmt::Display) -> VectorError {
    VectorError::Persistence(format!("invalid {key}: {reason}"))
}

fn parse_number<T: std::str::FromStr<Err: std::fmt::Display>>(key: &str, value: &str) -> Result<T> {
    value.parse().map_err(|e| invalid(key, e))
}

/// Only the names that a version of `dump` has written: the value becomes part of a path.
/// Saves before GH #826 could add `-<digits>`.
fn parse_basename(value: &str) -> Result<String> {
    let known = match value.strip_prefix(DUMP_BASENAME) {
        Some("") => true,
        Some(suffix) => suffix.strip_prefix('-').is_some_and(|digits| {
            !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
        }),
        None => false,
    };
    if known {
        return Ok(value.to_string());
    }
    Err(invalid("basename", "not a name of an index file"))
}

fn parse_sha256(key: &str, value: &str) -> Result<String> {
    let hex = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    if value.len() == 64 && value.bytes().all(hex) {
        return Ok(value.to_string());
    }
    Err(invalid(key, "not a SHA-256 checksum"))
}

#[cfg(test)]
#[path = "metadata_tests.rs"]
mod tests;
