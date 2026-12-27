use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anndists::dist::DistDot;
use hnsw_rs::api::AnnT;
use hnsw_rs::hnswio;
use tracing::warn;
use unimatrix_store::SqlxStore;

use crate::config::VectorConfig;
use crate::data_ids;
use crate::dump_check::{self, Expected};
use crate::error::{Result, VectorError};
use crate::graph_rebuild::GRAPH_REVISION;
use crate::index::{GraphState, VectorIndex};
use crate::metadata::{DUMP_BASENAME, METADATA_FILENAME, Metadata, is_dump_name};

/// The base name given to `hnsw_rs`. It may add `-<digits>` to it.
const TEMP_BASENAME: &str = ".unimatrix.tmp";

/// The files of a dump before they are published. They MUST live in the target directory,
/// so that the renames stay within one filesystem (a cross-device rename fails with EXDEV).
struct Staged {
    graph: PathBuf,
    data: PathBuf,
    meta: PathBuf,
}

impl Staged {
    fn new(dir: &Path) -> Self {
        Staged {
            graph: dir.join(format!(".{DUMP_BASENAME}.hnsw.graph.tmp")),
            data: dir.join(format!(".{DUMP_BASENAME}.hnsw.data.tmp")),
            meta: dir.join(format!(".{METADATA_FILENAME}.tmp")),
        }
    }

    fn contains(&self, path: &Path) -> bool {
        [&self.graph, &self.data, &self.meta].contains(&&path.to_path_buf())
    }

    /// Remove the temp files of this and of earlier saves from `dir`, and nothing else.
    ///
    /// Best effort. Without it every failed save of a loaded index would leave another pair of
    /// files, because `hnsw_rs` then picks a new name (GH #1182).
    fn remove(&self, dir: &Path) {
        let files = match std::fs::read_dir(dir) {
            Ok(files) => files,
            Err(error) => {
                warn!(dir = %dir.display(), %error, "cannot look for temporary index files");
                return;
            }
        };
        for file in files.flatten() {
            let path = file.path();
            if !self.contains(&path) && !is_hnsw_temp(&file.file_name().to_string_lossy()) {
                continue;
            }
            match std::fs::remove_file(&path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    warn!(path = %path.display(), %error, "temporary index file not removed");
                }
                _ => {}
            }
        }
    }
}

/// Whether `hnsw_rs` made this file name from [`TEMP_BASENAME`].
fn is_hnsw_temp(name: &str) -> bool {
    [".hnsw.graph", ".hnsw.data"]
        .iter()
        .filter_map(|extension| name.strip_suffix(extension))
        .any(|stem| is_dump_name(stem, TEMP_BASENAME))
}

impl VectorIndex {
    /// Persist the hnsw_rs index and metadata to disk.
    ///
    /// Creates `.hnsw.graph`, `.hnsw.data`, and `.meta` files in `dir`.
    /// The directory is created if it does not exist.
    ///
    /// The publish is atomic against a SIGKILL mid-dump: the graph/data files
    /// are written to sibling temp files inside `dir` and then `rename`d into
    /// place, with the `.meta` (which claims `point_count`) renamed LAST. A crash
    /// between the renames leaves files that do not match the checksums in the `.meta`,
    /// which `load` rejects (#828).
    ///
    /// The written files are read back and checked like in `load` before they replace the
    /// previous ones. If they do not pass, this returns `Err` and the previous files stay.
    /// Temp files are removed before a save and after a failed one.
    ///
    /// NOTE: power-loss durability (fsync of files + directory before/after
    /// rename) is intentionally OUT OF SCOPE. `rename(2)` is atomic for
    /// observers but not guaranteed durable across a power-loss without fsync;
    /// the bug this guards (GH-824, SIGKILL mid-dump) is fully covered by
    /// temp+rename alone.
    pub fn dump(&self, dir: &Path) -> Result<()> {
        // Maintenance and shutdown can save at the same time, under the same temp names.
        let _saving = self.save_lock.lock().unwrap_or_else(|e| e.into_inner());

        // Create directory if needed, never writable by others whatever the umask (#1113)
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o755);
        builder.create(dir).map_err(|e| {
            VectorError::Persistence(format!("failed to create directory {}: {e}", dir.display()))
        })?;

        let staged = Staged::new(dir);
        staged.remove(dir);
        let published = self
            .stage(dir, &staged)
            .and_then(|point_count| publish(dir, &staged, point_count));
        if published.is_err() {
            staged.remove(dir);
        }
        published
    }

    /// Write and check the temp files. Returns the number of points.
    fn stage(&self, dir: &Path, staged: &Staged) -> Result<usize> {
        // First, to find out whether the directory is writable: if hnsw_rs cannot open a file,
        // it prints to stdout, which carries the MCP protocol under `serve --stdio`.
        std::fs::File::create(&staged.meta).map_err(|e| {
            VectorError::Persistence(format!(
                "failed to create metadata temp {}: {e}",
                staged.meta.display()
            ))
        })?;

        let point_count;
        let outdated;
        let reembed_pending;
        {
            // Everything that describes the files is read under the lock of the graph.
            let graph = self.graph_read();
            outdated = graph.outdated;
            reembed_pending = graph.reembed_pending;
            point_count = graph.hnsw.get_nb_point();
            // hnsw_rs cannot dump an empty index (no entry point): only the metadata is saved.
            if point_count > 0 {
                // hnsw_rs writes `{basename}.hnsw.graph` / `.hnsw.data` directly;
                // it cannot target arbitrary temp names, so dump under a temp
                // basename and rename the produced files. It may return a basename
                // distinct from the one requested (datamap_opt path).
                let failed = |reason: &dyn std::fmt::Display| {
                    VectorError::Persistence(format!(
                        "failed to dump hnsw index to {}: {reason}",
                        dir.display()
                    ))
                };
                // It panics when it cannot open a file. Callers handle only `Err`.
                let dumped = catch_unwind(AssertUnwindSafe(|| {
                    graph.hnsw.file_dump(dir, TEMP_BASENAME)
                }));
                let produced = dumped
                    .map_err(|_| failed(&"hnsw_rs panicked"))?
                    .map_err(|e| failed(&e))?;
                rename(&dir.join(format!("{produced}.hnsw.graph")), &staged.graph)?;
                rename(&dir.join(format!("{produced}.hnsw.data")), &staged.data)?;
            }
        }

        // Read back without the lock, so that stores and searches do not wait for it.
        let checksums = if point_count > 0 {
            let expected = Expected {
                config: self.config(),
                point_count: Some(point_count),
                recompute: false,
            };
            Some(dump_check::check_files(
                &staged.graph,
                &staged.data,
                expected,
            )?)
        } else {
            None
        };
        let metadata = Metadata {
            basename: DUMP_BASENAME.to_string(),
            point_count: Some(point_count),
            dimension: Some(self.config().dimension),
            // Read after the graph, so it is above every ID in the files.
            next_data_id: self.next_data_id_value(),
            graph_revision: if outdated { 0 } else { GRAPH_REVISION },
            checksums,
            reembed_pending,
        };
        std::fs::write(&staged.meta, metadata.render()).map_err(|e| {
            VectorError::Persistence(format!(
                "failed to write metadata temp {}: {e}",
                staged.meta.display()
            ))
        })?;
        Ok(point_count)
    }

    /// Load a previously dumped index from disk.
    ///
    /// Reads the metadata file, checks the graph and data files, loads them with hnsw_rs,
    /// and rebuilds the IdMap from VECTOR_MAP in unimatrix-store.
    ///
    /// Damaged files return `Err` before hnsw_rs reads them, because it can end the
    /// process on them (GH #1119). Files of older versions have no checksums. They are
    /// accepted if structure and contents are consistent, and flagged: see
    /// [`VectorIndex::reembed_pending`].
    ///
    /// Never rebuilds the graph. One written by an older builder is only flagged; see
    /// [`VectorIndex::start_background_rebuild`] and [`VectorIndex::rebuild_blocking`].
    pub async fn load(
        store: Arc<SqlxStore>,
        config: VectorConfig,
        dir: &Path,
    ) -> Result<VectorIndex> {
        let meta_path = dir.join(METADATA_FILENAME);
        let meta_content = std::fs::read_to_string(&meta_path).map_err(|e| {
            VectorError::Persistence(format!(
                "failed to read metadata from {}: {e}",
                meta_path.display()
            ))
        })?;
        let metadata = Metadata::parse(&meta_content)?;

        // Empty index: meta exists but no graph/data files were written.
        if metadata.point_count == Some(0) {
            let index = Self::empty_above(store, config, metadata.next_data_id).await?;
            if metadata.reembed_pending {
                index.request_reembed();
            }
            return Ok(index);
        }

        // Validate dimension
        if let Some(dim) = metadata.dimension.filter(|&d| d != config.dimension) {
            return Err(VectorError::Persistence(format!(
                "dimension mismatch: metadata says {dim}, config says {}",
                config.dimension
            )));
        }

        let basename = &metadata.basename;
        let found = dump_check::check_files(
            &dir.join(format!("{basename}.hnsw.graph")),
            &dir.join(format!("{basename}.hnsw.data")),
            Expected {
                config: &config,
                point_count: metadata.point_count,
                recompute: metadata.checksums.is_none(),
            },
        )?;
        if metadata
            .checksums
            .as_ref()
            .is_some_and(|saved| *saved != found)
        {
            return Err(VectorError::Persistence(format!(
                "index files in {} do not match their checksums",
                dir.display()
            )));
        }

        // Box::leak the HnswIo so the loaded Hnsw can be 'static.
        // hnsw_rs requires load_hnsw's lifetime to be tied to HnswIo ('a: 'b).
        // With default ReloadOptions (no mmap), the Hnsw doesn't actually
        // reference the HnswIo data, but the constraint is enforced statically.
        // The leaked memory is small (paths + metadata only).
        let reloader = Box::leak(Box::new(hnswio::HnswIo::new(dir, basename)));
        let hnsw = reloader.load_hnsw::<f32, DistDot>().map_err(|e| {
            VectorError::Persistence(format!(
                "failed to load hnsw index from {}: {e}",
                dir.display()
            ))
        })?;

        // Count the points of each data ID across ALL LAYERS.
        // hnsw_rs assigns each point to a single, probabilistically chosen level;
        // ~6% live at level >= 1 and appear ONLY in points_by_layer[L], not layer 0.
        // Iterate via IterPoint (IntoIterator for &PointIndexation) exactly as
        // `get_embedding` does — a `get_layer_iterator(0)` scan would wrongly drop
        // the level>=1 points and heal them needlessly. (GH#286, lesson #1712)
        let mut points_by_id: HashMap<u64, usize> = HashMap::new();
        for point in hnsw.get_point_indexation() {
            *points_by_id
                .entry(point.get_origin_id() as u64)
                .or_default() += 1;
        }

        let mappings = store.iter_vector_mappings().await?;
        let mapped_ids = mappings.iter().map(|(_, data_id)| *data_id);
        let next_data_id = data_ids::next_free(
            metadata.next_data_id,
            mapped_ids.chain(points_by_id.keys().copied()),
        )?;

        Ok(VectorIndex::from_parts(
            GraphState {
                hnsw,
                outdated: metadata.graph_revision < GRAPH_REVISION,
                rebuild_error: None,
                reembed_pending: metadata.reembed_pending || metadata.checksums.is_none(),
            },
            store,
            config,
            next_data_id,
            data_ids::unambiguous(mappings, &points_by_id),
        ))
    }
}

/// Graph/data first, meta LAST: see [`VectorIndex::dump`].
fn publish(dir: &Path, staged: &Staged, point_count: usize) -> Result<()> {
    let final_graph = dir.join(format!("{DUMP_BASENAME}.hnsw.graph"));
    let final_data = dir.join(format!("{DUMP_BASENAME}.hnsw.data"));
    if point_count > 0 {
        rename(&staged.graph, &final_graph)?;
        rename(&staged.data, &final_data)?;
    } else {
        // Empty dump (meta-only): remove any stale graph/data left by a
        // prior non-empty dump so the published set is self-consistent —
        // a `point_count=0` meta must never sit beside an orphan graph (F3).
        remove_if_exists(&final_graph)?;
        remove_if_exists(&final_data)?;
    }
    rename(&staged.meta, &dir.join(METADATA_FILENAME))
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    std::fs::rename(from, to)
        .map_err(|e| VectorError::Persistence(format!("failed to write {}: {e}", to.display())))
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

#[cfg(test)]
#[path = "persistence_tests.rs"]
mod tests;
