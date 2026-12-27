//! One-time rebuild of graphs that an older `hnsw_rs` built (bugfix-1099 ADR-001, #6159).
//!
//! Graphs built before `hnsw_rs` 0.3.5 hold points that no search can reach, and loading
//! them with a fixed version does not repair them. `VectorIndex::load` flags such a graph.
//! The rebuild makes a new graph from the vectors the old one holds and swaps it in. Data
//! IDs, the ID map, VECTOR_MAP and the files on disk do not change.

use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread::JoinHandle;
use std::time::Instant;

use hnsw_rs::prelude::PointId;
use tracing::{info, warn};

use crate::error::{Result, VectorError};
use crate::index::{HnswGraph, VectorIndex, new_graph};

/// Version of the graph builder, written to the metadata file as `graph_revision`.
/// Raise it only when existing graphs must be rebuilt.
pub(crate) const GRAPH_REVISION: u32 = 1;

/// Allows one rebuild at a time per process, so that extra memory is set by the largest
/// index and not by the number of projects.
///
/// Never take it while holding an index lock, or on an async worker thread.
static REBUILD_GATE: Mutex<()> = Mutex::new(());

pub(crate) fn lock_gate() -> MutexGuard<'static, ()> {
    REBUILD_GATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// How a rebuild ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// The new graph is in use.
    Swapped,
    /// The graph was not flagged, or a compaction replaced it first.
    NotNeeded,
    /// The index was dropped.
    IndexGone,
    /// The old graph stays in use and flagged.
    Failed,
}

/// The vectors of a flagged graph, copied so that building needs no index lock.
struct CopiedGraph {
    /// Which points of the old graph were copied. Point IDs are unique within a graph.
    seen: HashSet<PointId>,
    /// `(data_id, vector)` in data-ID order.
    points: Vec<(usize, Vec<f32>)>,
}

impl VectorIndex {
    /// Whether the graph came from an older builder and still has to be rebuilt.
    pub fn needs_rebuild(&self) -> bool {
        self.graph_read().outdated
    }

    /// Whether a rebuild is waiting, running or failed, and why the last one failed since the
    /// index was loaded. The text has no entry contents or paths.
    pub fn rebuild_status(&self) -> (bool, Option<String>) {
        let state = self.graph_read();
        (state.outdated, state.rebuild_error.clone())
    }

    /// Record a failure, unless a compaction has replaced the graph meanwhile.
    fn set_rebuild_error(&self, error: String) {
        let mut state = self.graph_write();
        if state.outdated {
            state.rebuild_error = Some(error);
        }
    }

    /// Rebuild a flagged graph on a detached thread. Returns at once.
    ///
    /// The old graph serves searches until the swap. A failed rebuild keeps it and logs a
    /// warning. The thread does not keep the index alive while it waits or builds.
    pub fn start_background_rebuild(self: &Arc<Self>) {
        // Dropping the handle detaches the thread.
        drop(self.spawn_rebuild());
    }

    fn spawn_rebuild(self: &Arc<Self>) -> Option<JoinHandle<Outcome>> {
        if !self.needs_rebuild() {
            return None;
        }
        let index = Arc::downgrade(self);
        let spawned = std::thread::Builder::new()
            .name("hnsw-rebuild".to_string())
            .spawn(move || rebuild_gated(&index));
        spawned
            .inspect_err(|e| {
                warn!(error = %e, "cannot start the vector graph rebuild; keeping the old graph");
                self.set_rebuild_error(format!("cannot start the rebuild thread: {e}"));
            })
            .ok()
    }

    /// Rebuild a flagged graph on this thread, for callers whose results must not depend on
    /// timing. Blocks: do not call it on an async worker thread.
    ///
    /// A failed rebuild keeps the old graph and logs a warning.
    pub fn rebuild_blocking(self: &Arc<Self>) {
        rebuild_gated(&Arc::downgrade(self));
    }

    /// Copy the flagged graph. `None` when it is not flagged.
    fn copy_graph(&self) -> Result<Option<CopiedGraph>> {
        let state = self.graph_read();
        if !state.outdated {
            return Ok(None);
        }
        let mut seen = HashSet::new();
        let points = self.copy_unseen(&state.hnsw, &mut seen)?;
        check_count(state.hnsw.get_nb_point(), points.len())?;
        Ok(Some(CopiedGraph { seen, points }))
    }

    /// Copy every point of `graph` that is not in `seen`, mapped or not, and add it to
    /// `seen`. An insert updates the graph before the ID map, so filtering on the map could
    /// drop an entry that is being stored.
    fn copy_unseen(
        &self,
        graph: &HnswGraph,
        seen: &mut HashSet<PointId>,
    ) -> Result<Vec<(usize, Vec<f32>)>> {
        let mut points = Vec::new();
        // The iterator of hnsw_rs panics on an empty graph.
        if graph.get_nb_point() == 0 {
            return Ok(points);
        }
        for point in graph.get_point_indexation() {
            if seen.insert(point.get_point_id()) {
                let vector = point.get_v();
                self.validate_dimension(vector)?;
                self.validate_embedding(vector)?;
                points.push((point.get_origin_id(), vector.to_vec()));
            }
        }
        points.sort_by_key(|(data_id, _)| *data_id);
        Ok(points)
    }

    /// Add the points inserted since the copy to `rebuilt`, then put it in use.
    fn swap_graph(&self, rebuilt: HnswGraph, mut seen: HashSet<PointId>) -> Result<Outcome> {
        let replaced;
        {
            let mut state = self.graph_write();
            if !state.outdated {
                return Ok(Outcome::NotNeeded);
            }
            for (data_id, vector) in self.copy_unseen(&state.hnsw, &mut seen)? {
                rebuilt.insert_slice((&vector, data_id));
            }
            check_count(state.hnsw.get_nb_point(), rebuilt.get_nb_point())?;
            replaced = std::mem::replace(&mut state.hnsw, rebuilt);
            state.outdated = false;
            state.rebuild_error = None;
        }
        // Free the old graph after the write lock is released.
        drop(replaced);
        Ok(Outcome::Swapped)
    }
}

fn check_count(expected: usize, got: usize) -> Result<()> {
    if expected == got {
        return Ok(());
    }
    Err(VectorError::Persistence(format!(
        "graph rebuild: expected {expected} points, got {got}"
    )))
}

/// Run one rebuild while holding the gate. The gate is released last, after the copied
/// vectors and the replaced graph are freed.
fn rebuild_gated(index: &Weak<VectorIndex>) -> Outcome {
    let _gate = lock_gate();
    let error = match catch_unwind(AssertUnwindSafe(|| rebuild(index))) {
        Ok(Ok(outcome)) => return outcome,
        Ok(Err(e)) => e.to_string(),
        // Not the panic message: it goes to clients through `context_status`.
        Err(_) => "the rebuild panicked; see the server log".to_string(),
    };
    warn!(error, "vector graph rebuild failed; keeping the old graph");
    if let Some(index) = index.upgrade() {
        index.set_rebuild_error(error);
    }
    Outcome::Failed
}

fn rebuild(index: &Weak<VectorIndex>) -> Result<Outcome> {
    let start = Instant::now();
    let (config, copied) = {
        let Some(index) = index.upgrade() else {
            return Ok(Outcome::IndexGone);
        };
        let Some(copied) = index.copy_graph()? else {
            return Ok(Outcome::NotNeeded);
        };
        (index.config().clone(), copied)
    };
    let points = copied.points.len();
    info!(points, "rebuilding the vector graph of an older version");

    // No strong reference from here to the swap: the index can be dropped meanwhile.
    let rebuilt = new_graph(&config);
    for (data_id, vector) in copied.points {
        if index.strong_count() == 0 {
            return Ok(Outcome::IndexGone);
        }
        rebuilt.insert_slice((&vector, data_id));
    }

    let Some(index) = index.upgrade() else {
        return Ok(Outcome::IndexGone);
    };
    let outcome = index.swap_graph(rebuilt, copied.seen)?;
    match outcome {
        Outcome::Swapped => info!(points, elapsed = ?start.elapsed(), "vector graph rebuilt"),
        _ => info!("vector graph was replaced meanwhile; rebuild discarded"),
    }
    Ok(outcome)
}

#[cfg(test)]
#[path = "graph_rebuild_tests.rs"]
mod tests;
