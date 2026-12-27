//! HNSW graph lines of the `context_status` output.

use serde::Serialize;

use super::status::StatusReport;

/// Whether the graph of an older version still has to be replaced (#1134).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct GraphRebuildStatus {
    /// A rebuild is waiting, running or failed.
    #[serde(rename = "graph_rebuild_pending")]
    pub pending: bool,
    /// Why the last rebuild failed. Only present while `pending`.
    #[serde(
        rename = "graph_rebuild_error",
        skip_serializing_if = "Option::is_none"
    )]
    pub error: Option<String>,
}

impl From<(bool, Option<String>)> for GraphRebuildStatus {
    fn from((pending, error): (bool, Option<String>)) -> Self {
        GraphRebuildStatus { pending, error }
    }
}

impl GraphRebuildStatus {
    /// `None` when no rebuild is needed.
    fn describe(&self) -> Option<String> {
        match (&self.error, self.pending) {
            (_, false) => None,
            (None, true) => Some("pending".to_string()),
            (Some(error), true) => Some(format!(
                "failed, old graph in use until the next compaction or restart: {error}"
            )),
        }
    }
}

/// Lines of the summary format, each after a line break. Only what needs attention.
pub(super) fn summary_lines(report: &StatusReport) -> String {
    let mut text = String::new();
    if report.graph_stale_ratio > 0.0 {
        text.push_str(&format!(
            "\nGraph stale ratio: {:.2}%",
            report.graph_stale_ratio * 100.0
        ));
    }
    if report.graph_compacted {
        text.push_str("\nGraph compacted: yes");
    }
    if let Some(rebuild) = report.graph_rebuild.describe() {
        text.push_str(&format!("\nGraph rebuild: {rebuild}"));
    }
    text
}

/// Lines of the markdown format.
pub(super) fn markdown_lines(report: &StatusReport) -> String {
    let rebuild = report.graph_rebuild.describe();
    format!(
        "Graph stale ratio: {:.2}%\nGraph compacted: {}\nGraph rebuild: {}\n",
        report.graph_stale_ratio * 100.0,
        if report.graph_compacted { "yes" } else { "no" },
        rebuild.as_deref().unwrap_or("not needed"),
    )
}

#[cfg(test)]
#[path = "graph_state_tests.rs"]
mod tests;
