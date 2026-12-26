use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use anndists::dist::DistDot;
use hnsw_rs::api::AnnT;
use hnsw_rs::hnswio;
use tracing::warn;
use unimatrix_store::SqlxStore;

use crate::config::VectorConfig;
use crate::error::{Result, VectorError};
use crate::graph_rebuild::GRAPH_REVISION;
use crate::index::{GraphState, VectorIndex};

const METADATA_FILENAME: &str = "unimatrix-vector.meta";
const DUMP_BASENAME: &str = "unimatrix";

impl VectorIndex {
    /// Persist the hnsw_rs index and metadata to disk.
    ///
    /// Creates `.hnsw.graph`, `.hnsw.data`, and `.meta` files in `dir`.
    /// The directory is created if it does not exist.
    ///
    /// The publish is atomic against a SIGKILL mid-dump: the graph/data files
    /// are written to sibling temp files inside `dir` and then `rename`d into
    /// place, with the `.meta` (which claims `point_count`) renamed LAST. A
    /// crash at any point therefore never leaves a `.meta` overclaiming a
    /// missing/torn graph — an observer sees either the prior dump or the new
    /// complete one.
    ///
    /// NOTE: power-loss durability (fsync of files + directory before/after
    /// rename) is intentionally OUT OF SCOPE. `rename(2)` is atomic for
    /// observers but not guaranteed durable across a power-loss without fsync;
    /// the bug this guards (GH-824, SIGKILL mid-dump) is fully covered by
    /// temp+rename alone.
    pub fn dump(&self, dir: &Path) -> Result<()> {
        // Create directory if needed, never writable by others whatever the umask (#1113)
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o755);
        builder.create(dir).map_err(|e| {
            VectorError::Persistence(format!("failed to create directory {}: {e}", dir.display()))
        })?;

        // Dump hnsw_rs index to SIBLING temp files inside `dir` (read lock).
        // Temp files MUST live in `dir` so the rename below is intra-filesystem
        // (a cross-device rename fails with EXDEV).
        let point_count;
        let actual_basename;
        let outdated;
        let temp_graph = dir.join(format!(".{DUMP_BASENAME}.hnsw.graph.tmp"));
        let temp_data = dir.join(format!(".{DUMP_BASENAME}.hnsw.data.tmp"));
        {
            let graph = self.graph_read();
            let hnsw = &graph.hnsw;
            // Read under the same lock as the graph, so the marker matches the files.
            outdated = graph.outdated;
            point_count = hnsw.get_nb_point();

            if point_count > 0 {
                // hnsw_rs writes `{basename}.hnsw.graph` / `.hnsw.data` directly;
                // it cannot target arbitrary temp names, so dump under a temp
                // basename and rename the produced files into their final names.
                let temp_basename = format!(".{DUMP_BASENAME}.tmp");
                let produced = hnsw.file_dump(dir, &temp_basename).map_err(|e| {
                    VectorError::Persistence(format!(
                        "failed to dump hnsw index to {}: {e}",
                        dir.display()
                    ))
                })?;
                // hnsw_rs may return a basename distinct from the one requested
                // (datamap_opt path); the produced files use `{produced}.hnsw.*`.
                let produced_graph = dir.join(format!("{produced}.hnsw.graph"));
                let produced_data = dir.join(format!("{produced}.hnsw.data"));
                std::fs::rename(&produced_graph, &temp_graph).map_err(|e| {
                    VectorError::Persistence(format!(
                        "failed to stage graph temp {}: {e}",
                        temp_graph.display()
                    ))
                })?;
                std::fs::rename(&produced_data, &temp_data).map_err(|e| {
                    VectorError::Persistence(format!(
                        "failed to stage data temp {}: {e}",
                        temp_data.display()
                    ))
                })?;
                // Final published basename is the stable DUMP_BASENAME.
                actual_basename = DUMP_BASENAME.to_string();
            } else {
                // hnsw_rs cannot dump an empty index (no entry point).
                // The published set is meta-only.
                actual_basename = DUMP_BASENAME.to_string();
            }
        }

        let next = self.next_data_id_value();
        let final_graph = dir.join(format!("{actual_basename}.hnsw.graph"));
        let final_data = dir.join(format!("{actual_basename}.hnsw.data"));
        let meta_path = dir.join(METADATA_FILENAME);
        let temp_meta = dir.join(format!(".{METADATA_FILENAME}.tmp"));

        let mut meta_content = format!(
            "basename={actual_basename}\npoint_count={point_count}\ndimension={}\nnext_data_id={next}\n",
            self.config().dimension,
        );
        if !outdated {
            meta_content.push_str(&format!("graph_revision={GRAPH_REVISION}\n"));
        }
        std::fs::write(&temp_meta, meta_content).map_err(|e| {
            VectorError::Persistence(format!(
                "failed to write metadata temp {}: {e}",
                temp_meta.display()
            ))
        })?;

        // Publish. Graph/data first, meta LAST: a crash before the meta rename
        // leaves the prior (consistent) meta in place over the prior graph.
        if point_count > 0 {
            std::fs::rename(&temp_graph, &final_graph).map_err(|e| {
                VectorError::Persistence(format!(
                    "failed to publish graph {}: {e}",
                    final_graph.display()
                ))
            })?;
            std::fs::rename(&temp_data, &final_data).map_err(|e| {
                VectorError::Persistence(format!(
                    "failed to publish data {}: {e}",
                    final_data.display()
                ))
            })?;
        } else {
            // Empty dump (meta-only): remove any stale graph/data left by a
            // prior non-empty dump so the published set is self-consistent —
            // a `point_count=0` meta must never sit beside an orphan graph (F3).
            remove_if_exists(&final_graph)?;
            remove_if_exists(&final_data)?;
        }

        std::fs::rename(&temp_meta, &meta_path).map_err(|e| {
            VectorError::Persistence(format!(
                "failed to publish metadata {}: {e}",
                meta_path.display()
            ))
        })?;

        Ok(())
    }

    /// Load a previously dumped index from disk.
    ///
    /// Reads the metadata file, loads hnsw_rs graph and data files,
    /// and rebuilds the IdMap from VECTOR_MAP in unimatrix-store.
    ///
    /// Never rebuilds the graph. One written by an older builder is only flagged; see
    /// [`VectorIndex::start_background_rebuild`] and [`VectorIndex::rebuild_blocking`].
    pub async fn load(
        store: Arc<SqlxStore>,
        config: VectorConfig,
        dir: &Path,
    ) -> Result<VectorIndex> {
        // Read and parse metadata file
        let meta_path = dir.join(METADATA_FILENAME);
        let meta_content = std::fs::read_to_string(&meta_path).map_err(|e| {
            VectorError::Persistence(format!(
                "failed to read metadata from {}: {e}",
                meta_path.display()
            ))
        })?;

        let Metadata {
            basename,
            point_count,
            dimension,
            next_data_id,
            graph_revision,
        } = parse_metadata(&meta_content)?;

        // Empty index: meta exists but no graph/data files were written.
        // Return a fresh index instead of failing on missing files.
        if point_count == Some(0) {
            return VectorIndex::new(store, config);
        }

        // Validate dimension
        if let Some(dim) = dimension.filter(|&d| d != config.dimension) {
            return Err(VectorError::Persistence(format!(
                "dimension mismatch: metadata says {dim}, config says {}",
                config.dimension
            )));
        }

        // Load hnsw_rs index
        let graph_path = dir.join(format!("{basename}.hnsw.graph"));
        let data_path = dir.join(format!("{basename}.hnsw.data"));

        if !graph_path.exists() {
            return Err(VectorError::Persistence(format!(
                "graph file not found: {}",
                graph_path.display()
            )));
        }
        if !data_path.exists() {
            return Err(VectorError::Persistence(format!(
                "data file not found: {}",
                data_path.display()
            )));
        }

        // Box::leak the HnswIo so the loaded Hnsw can be 'static.
        // hnsw_rs requires load_hnsw's lifetime to be tied to HnswIo ('a: 'b).
        // With default ReloadOptions (no mmap), the Hnsw doesn't actually
        // reference the HnswIo data, but the constraint is enforced statically.
        // The leaked memory is small (paths + metadata only).
        let reloader = Box::leak(Box::new(hnswio::HnswIo::new(dir, &basename)));
        let hnsw = reloader.load_hnsw::<f32, DistDot>().map_err(|e| {
            VectorError::Persistence(format!(
                "failed to load hnsw index from {}: {e}",
                dir.display()
            ))
        })?;

        // Rebuild IdMap from VECTOR_MAP — but ONLY for entries whose data_id is
        // actually present in the graph we just loaded. `vector_map` and the HNSW
        // graph are separate on-disk artifacts; a DB-only copy (unimatrix.db without
        // the HNSW dir) leaves `vector_map` recording N vectors while the loaded
        // graph holds fewer. Rebuilding the IdMap blind (GH#972) makes the
        // IdMap-based `contains()` lie — it returns true for entries with no graph
        // point, which both suppresses the capped self-heal (status.rs Sub-case B
        // keys off `!contains`) and saturates `stale_count()` to 0. Filtering to
        // graph-present data_ids makes `contains()` truthful, so the existing heal
        // repopulates the absent entries while retained mappings stay searchable.
        let mappings = store.iter_vector_mappings().await?;
        let recorded = mappings.len();

        // Enumerate origin_ids present in the loaded graph across ALL LAYERS.
        // hnsw_rs assigns each point to a single, probabilistically chosen level;
        // ~6% live at level >= 1 and appear ONLY in points_by_layer[L], not layer 0.
        // Iterate via IterPoint (IntoIterator for &PointIndexation) exactly as
        // `get_embedding` does — a `get_layer_iterator(0)` scan would wrongly drop
        // the level>=1 points and heal them needlessly. (GH#286, lesson #1712)
        let present_origin_ids: HashSet<u64> = {
            let point_indexation = hnsw.get_point_indexation();
            let mut present = HashSet::new();
            for point in point_indexation {
                present.insert(point.get_origin_id() as u64);
            }
            present
        };

        let filtered: Vec<(u64, u64)> = mappings
            .into_iter()
            .filter(|(_entry_id, data_id)| present_origin_ids.contains(data_id))
            .collect();

        let dropped = recorded - filtered.len();
        if dropped > 0 {
            // Previously invisible divergence (#5718): surface it loudly so a
            // DB-only copy is diagnosable instead of silently degrading retrieval.
            warn!(
                recorded,
                actual = filtered.len(),
                dropped,
                "vector_map records more mappings than the loaded HNSW graph holds \
                 (DB-only copy without the HNSW index dir?); dropping graph-absent \
                 mappings so contains() is truthful and the capped self-heal can repopulate"
            );
        }

        Ok(VectorIndex::from_parts(
            GraphState {
                hnsw,
                outdated: graph_revision < GRAPH_REVISION,
            },
            store,
            config,
            next_data_id,
            filtered,
        ))
    }
}

/// Remove a file if present; absence is not an error. ENOENT is tolerated so
/// the atomic empty-dump cleanup is idempotent across repeated empty dumps.
fn remove_if_exists(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(VectorError::Persistence(format!(
            "failed to remove stale file {}: {e}",
            path.display()
        ))),
    }
}

/// Contents of the metadata file.
#[derive(Debug)]
struct Metadata {
    basename: String,
    point_count: Option<usize>,
    dimension: Option<usize>,
    next_data_id: u64,
    /// Builder of the graph; 0 when missing or unreadable.
    graph_revision: u32,
}

fn parse_metadata(contents: &str) -> Result<Metadata> {
    let mut basename = None;
    let mut point_count = None;
    let mut dimension = None;
    let mut next_data_id = None;
    let mut graph_revision = 0;

    for line in contents.lines() {
        if let Some((key, value)) = line.split_once('=') {
            match key.trim() {
                "basename" => basename = Some(value.trim().to_string()),
                "point_count" => {
                    point_count = Some(value.trim().parse::<usize>().map_err(|e| {
                        VectorError::Persistence(format!("invalid point_count: {e}"))
                    })?);
                }
                "dimension" => {
                    dimension = Some(value.trim().parse::<usize>().map_err(|e| {
                        VectorError::Persistence(format!("invalid dimension: {e}"))
                    })?);
                }
                "next_data_id" => {
                    next_data_id = Some(value.trim().parse::<u64>().map_err(|e| {
                        VectorError::Persistence(format!("invalid next_data_id: {e}"))
                    })?);
                }
                "graph_revision" => graph_revision = value.trim().parse().unwrap_or(0),
                _ => {} // ignore unknown keys for forward compat
            }
        }
    }

    let basename = basename
        .ok_or_else(|| VectorError::Persistence("missing 'basename' in metadata".into()))?;
    let next_data_id = next_data_id
        .ok_or_else(|| VectorError::Persistence("missing 'next_data_id' in metadata".into()))?;

    Ok(Metadata {
        basename,
        point_count,
        dimension,
        next_data_id,
        graph_revision,
    })
}

#[cfg(test)]
#[path = "persistence_tests.rs"]
mod tests;
