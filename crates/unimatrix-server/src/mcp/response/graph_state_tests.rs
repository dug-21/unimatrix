//! Tests of `graph_state.rs`, declared there via `#[path]`.

use rmcp::model::CallToolResult;

use super::*;
use crate::mcp::response::{ResponseFormat, format_status_report};

fn text(result: &CallToolResult) -> String {
    result.content[0].as_text().expect("text").text.clone()
}

/// The text of all three formats: summary, markdown, JSON.
fn render(pending: bool, error: Option<&str>) -> [String; 3] {
    let report = StatusReport {
        graph_rebuild: (pending, error.map(str::to_string)).into(),
        ..StatusReport::default()
    };
    [
        ResponseFormat::Summary,
        ResponseFormat::Markdown,
        ResponseFormat::Json,
    ]
    .map(|format| text(&format_status_report(&report, format)))
}

/// The line about the rebuild, if there is one.
fn line(text: &str) -> Option<&str> {
    text.lines().find(|line| line.starts_with("Graph rebuild:"))
}

#[test]
fn test_no_rebuild_needed() {
    let [summary, markdown, json] = render(false, None);
    assert_eq!(line(&summary), None);
    assert_eq!(line(&markdown), Some("Graph rebuild: not needed"));
    assert!(markdown.contains("Graph compacted: no\nGraph rebuild: not needed\n"));
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["graph_rebuild_pending"], false);
    assert!(json.get("graph_rebuild_error").is_none());
}

#[test]
fn test_rebuild_pending() {
    let [summary, markdown, json] = render(true, None);
    assert_eq!(line(&summary), Some("Graph rebuild: pending"));
    assert_eq!(line(&markdown), Some("Graph rebuild: pending"));
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["graph_rebuild_pending"], true);
    assert!(
        json.get("graph_rebuild_error").is_none(),
        "absent, not null"
    );
}

#[test]
fn test_rebuild_failed() {
    let [summary, markdown, json] = render(true, Some("expected 3 points, got 2"));
    let expected = "Graph rebuild: failed, old graph in use until the next compaction or \
                    restart: expected 3 points, got 2";
    assert_eq!(line(&summary), Some(expected));
    assert_eq!(line(&markdown), Some(expected));
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["graph_rebuild_pending"], true);
    assert_eq!(json["graph_rebuild_error"], "expected 3 points, got 2");
}
