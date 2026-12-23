//! Log line for a refused host token (#1088).
//!
//! Hook clients ignore a 401, so a client still holding a pre-upgrade bundle
//! loses its telemetry silently. The server log is where an operator finds it.

use std::collections::HashSet;
use std::sync::Mutex;

use crate::http::router::{ProjectKey, ProjectSlug, parse_project_key};

/// Distinct slugs logged per process. The slug comes from the request path.
const MAX_LOGGED_SLUGS: usize = 64;

/// Logs each slug at most once per process.
#[derive(Debug, Default)]
pub(super) struct RefusalLog {
    seen: Mutex<HashSet<ProjectSlug>>,
}

impl RefusalLog {
    /// Record a host-token refusal for the project addressed by `path`.
    pub(super) fn record(&self, path: &str) {
        let Ok(ProjectKey::Slug(slug)) = parse_project_key(path) else {
            return;
        };
        if self.first_seen(&slug) {
            tracing::warn!(
                "host token refused for project '{slug}'. A client still presents it, usually \
                 from a bundle issued before the upgrade. Re-attach it with a bundle from \
                 `unimatrix client-bundle {slug}`"
            );
        }
    }

    fn first_seen(&self, slug: &ProjectSlug) -> bool {
        let mut seen = self.seen.lock().unwrap_or_else(|p| p.into_inner());
        seen.len() < MAX_LOGGED_SLUGS && seen.insert(slug.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_test::traced_test;

    #[test]
    #[traced_test]
    fn refusal_logged_once_per_slug() {
        let log = RefusalLog::default();
        for path in [
            "/v1/refusal-a/mcp",
            "/v1/refusal-a/observe",
            "/v1/refusal-b/mcp",
            "/not-a-project",
        ] {
            log.record(path);
        }
        logs_assert(|lines: &[&str]| {
            let n = |s: &str| lines.iter().filter(|l| l.contains(s)).count();
            match (n("project 'refusal-a'"), n("project 'refusal-b'")) {
                (1, 1) if n("host token refused") == 2 => Ok(()),
                other => Err(format!("unexpected refusal lines: {other:?}")),
            }
        });
    }

    #[test]
    fn refusal_set_is_capped() {
        let log = RefusalLog::default();
        let slug = |i: usize| ProjectSlug::try_from(format!("p-{i}").as_str()).unwrap();
        for i in 0..MAX_LOGGED_SLUGS {
            assert!(log.first_seen(&slug(i)));
        }
        assert!(!log.first_seen(&slug(MAX_LOGGED_SLUGS)));
        assert_eq!(log.seen.lock().unwrap().len(), MAX_LOGGED_SLUGS);
    }
}
