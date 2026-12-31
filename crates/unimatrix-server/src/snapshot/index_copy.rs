//! The index copy of a snapshot (vnc-051 C6, ADR-004).
//!
//! The source belongs to a server that may be saving it: three renames without a lock, the
//! metadata last. So a copy is checked like in `VectorIndex::load` before it gets its final
//! names, and is made again if the source changes. Without a good copy `vector/` stays empty and
//! the reason becomes a warning. A failed read is damage of the source; a failed write is an
//! error of the snapshot.
//!
//! The checks do not show that the index belongs to the database. No text may claim it (#1190).

use std::error::Error;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tracing::info;
use unimatrix_vector::{SavedIndex, VectorConfig, saved_basename};

use super::files::Created;
use super::guards::quote;
pub(super) use super::index_source::find_files;
use super::index_source::{
    CopyError, SourceSet, cannot_read, cannot_write, copy_stream, index_names, inspect, open_source,
};
use super::{VECTOR_META_FILENAME, exists};

/// When to look at the source again, and when to stop.
#[derive(Debug, Clone)]
pub(super) struct RetryPolicy {
    pub every: Duration,
    /// Give up on a damaged index after this time without a change.
    pub settled_after: Duration,
    /// Make no further attempt after this time. The first attempt and the database copy do not
    /// count.
    pub give_up_after: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        RetryPolicy {
            every: Duration::from_millis(500),
            settled_after: Duration::from_secs(1),
            give_up_after: Duration::from_secs(10),
        }
    }
}

/// What the snapshot has in `vector/`. It is empty except for `Kept`.
#[derive(Debug, PartialEq)]
pub(super) enum IndexOutcome {
    Kept {
        /// False for an index that an older version saved without checksums.
        verified: bool,
        /// Entries that vector search can find, of the `listed` ones in `vector_map`.
        searchable: usize,
        listed: usize,
    },
    /// With the reason.
    Unusable(String),
    /// The project never saved an index.
    NoIndex,
}

impl IndexOutcome {
    /// Tell the operator what vector search on the snapshot will miss. Not with `tracing`: this
    /// command has no log subscriber. A closed `err` is no reason to fail.
    pub(super) fn warn(&self, err: &mut dyn Write) {
        match self {
            IndexOutcome::Kept {
                verified,
                searchable,
                listed,
            } => {
                if !verified {
                    let _ = writeln!(
                        err,
                        "WARNING: the saved index has no checksums (an older version saved it), \
                         so it could not be verified"
                    );
                }
                if searchable < listed {
                    let _ = writeln!(
                        err,
                        "WARNING: vector search on this snapshot finds only {searchable} of \
                         {listed} entries. Restart the server, which saves its index, and take a \
                         new snapshot"
                    );
                }
            }
            IndexOutcome::Unusable(reason) => {
                let _ = writeln!(
                    err,
                    "WARNING: the snapshot has no vector index: {reason}. Vector search on it \
                     will find nothing"
                );
            }
            IndexOutcome::NoIndex => {
                let _ = writeln!(
                    err,
                    "WARNING: the project has no saved vector index. Vector search on this \
                     snapshot will find nothing"
                );
            }
        }
    }
}

#[derive(Debug)]
enum State {
    Copied { saved: SavedIndex, from: SourceSet },
    NoIndex,
    Unusable(String),
}

/// Copies the index before the database ([`IndexCopy::copy`]) and compares the two afterwards
/// ([`IndexCopy::compare`]). In this order one compaction at any moment is repaired by copying
/// only the index again.
#[derive(Debug)]
pub(super) struct IndexCopy<'a> {
    source: &'a Path,
    target: &'a Path,
    retry: &'a RetryPolicy,
    /// Time in waits and repeated attempts of both phases.
    spent: Duration,
    attempted: bool,
    /// What this copy has in `target` now.
    present: Vec<PathBuf>,
    state: State,
}

impl<'a> IndexCopy<'a> {
    /// `target` must be an empty directory of this run.
    pub(super) fn new(source: &'a Path, target: &'a Path, retry: &'a RetryPolicy) -> Self {
        IndexCopy {
            source,
            target,
            retry,
            spent: Duration::ZERO,
            attempted: false,
            present: Vec::new(),
            state: State::NoIndex,
        }
    }

    /// Phase 1. After an error the caller removes what is in `created`.
    pub(super) fn copy(&mut self, created: &mut Created) -> Result<(), Box<dyn Error>> {
        if !find_files(self.source)?.is_empty() {
            self.state = self.copy_until_good(created)?;
        }
        Ok(())
    }

    /// Whether `compare` needs the mappings.
    pub(super) fn has_copy(&self) -> bool {
        matches!(self.state, State::Copied { .. })
    }

    /// Phase 2. `mappings` are the pairs of entry ID and data ID in the database copy, or why
    /// they cannot be read. They are required if there is a copy.
    pub(super) fn compare(
        mut self,
        mappings: Option<Result<Vec<(u64, u64)>, sqlx::Error>>,
        created: &mut Created,
    ) -> Result<IndexOutcome, Box<dyn Error>> {
        let mut state = std::mem::replace(&mut self.state, State::NoIndex);
        loop {
            let (saved, from) = match state {
                State::NoIndex => return Ok(IndexOutcome::NoIndex),
                State::Unusable(reason) => return Ok(IndexOutcome::Unusable(reason)),
                State::Copied { saved, from } => (saved, from),
            };
            let mappings = match &mappings {
                Some(Ok(mappings)) => mappings,
                Some(Err(e)) => {
                    self.remove_copy(created)?;
                    return Ok(IndexOutcome::Unusable(format!(
                        "cannot read vector_map from the database copy: {e}"
                    )));
                }
                None => return Err("vector_map of the database copy was not read".into()),
            };
            let listed = mappings.len();
            let searchable = saved.searchable(mappings.clone());
            if listed == 0 || searchable > 0 {
                info!(searchable, listed, "vector index copied into snapshot");
                return Ok(IndexOutcome::Kept {
                    verified: saved.verified(),
                    searchable,
                    listed,
                });
            }
            // The files are good, but a compaction writes its new IDs to the database before it
            // saves them. So wait for the whole time, also without a change.
            let changed = self.wait_for_change(&from, false)?;
            self.remove_copy(created)?;
            if !changed {
                return Ok(IndexOutcome::Unusable(format!(
                    "none of the {listed} entries can be found in the saved index"
                )));
            }
            state = self.copy_until_good(created)?;
        }
    }

    /// `Copied` or `Unusable`; for the latter `target` is empty.
    fn copy_until_good(&mut self, created: &mut Created) -> Result<State, Box<dyn Error>> {
        loop {
            let start = Instant::now();
            let from = self.read_source()?;
            let result = self.attempt(&from, created);
            if self.attempted {
                self.spent += start.elapsed();
            }
            self.attempted = true;
            match result {
                Ok(saved) => return Ok(State::Copied { saved, from }),
                Err(CopyError::Fatal(e)) => return Err(e),
                Err(CopyError::Damage(reason)) => {
                    self.remove_copy(created)?;
                    if !self.wait_for_change(&from, true)? {
                        return Ok(State::Unusable(reason));
                    }
                }
            }
        }
    }

    /// Wait until the source differs from `from`. False if it is time to give up.
    fn wait_for_change(
        &mut self,
        from: &SourceSet,
        stop_when_settled: bool,
    ) -> Result<bool, Box<dyn Error>> {
        let mut quiet = Duration::ZERO;
        loop {
            let left = self.retry.give_up_after.saturating_sub(self.spent);
            if left.is_zero() || (stop_when_settled && quiet >= self.retry.settled_after) {
                return Ok(false);
            }
            let start = Instant::now();
            std::thread::sleep(self.retry.every.min(left));
            let changed = self.read_source()? != *from;
            self.spent += start.elapsed();
            quiet += start.elapsed();
            if changed {
                return Ok(true);
            }
        }
    }

    fn read_source(&self) -> Result<SourceSet, String> {
        Ok(inspect(self.source)?.unwrap_or_else(|| SourceSet {
            metadata: Err("the index metadata is gone".to_string()),
            files: Vec::new(),
        }))
    }

    /// Copy the files under temporary names, and give them their final names if they are good.
    fn attempt(
        &mut self,
        from: &SourceSet,
        created: &mut Created,
    ) -> Result<SavedIndex, CopyError> {
        let text = from.metadata.as_ref().map_err(|e| damage(e))?;
        let names = index_names(&saved_basename(text).map_err(|e| damage(&e))?);
        let temps = names.each_ref().map(|name| self.temp(name));
        for (name, temp) in names.iter().zip(&temps) {
            if from.files.iter().any(|file| file.name == *name) {
                self.copy_file(name, temp, created)?;
            }
        }

        let [graph, data] = &temps;
        let saved = SavedIndex::check(text, graph, data, &VectorConfig::default())
            .map_err(|e| CopyError::Damage(self.name_source(e.to_string(), &names)))?;
        // Without checksums a mix of two saves can pass the check.
        if !saved.verified() {
            let now = self.read_source().map_err(|e| CopyError::Fatal(e.into()))?;
            if now != *from {
                return Err(damage(&"the index files changed while they were copied"));
            }
        }
        if saved.points() == 0 {
            // `load` does not read them: they are left from an earlier save.
            for temp in &temps {
                self.remove(temp, created).map_err(CopyError::Fatal)?;
            }
        }

        let meta_temp = self.temp(VECTOR_META_FILENAME);
        self.create(&meta_temp, created)?
            .write_all(text.as_bytes())
            .map_err(|e| cannot_write(&meta_temp, &e))?;
        for name in [&names[0], &names[1], VECTOR_META_FILENAME] {
            self.publish(name, created)?;
        }
        Ok(saved)
    }

    fn temp(&self, name: &str) -> PathBuf {
        self.target.join(format!(".{name}.snapshot.tmp"))
    }

    /// The check names the temporary copies, which are gone when the operator reads the text.
    fn name_source(&self, mut text: String, names: &[String]) -> String {
        for name in names {
            let source = self.source.join(name).display().to_string();
            text = text.replace(&self.temp(name).display().to_string(), &source);
        }
        let target = self.target.display().to_string();
        text.replace(&target, &self.source.display().to_string())
    }

    fn create(&mut self, path: &Path, created: &mut Created) -> Result<File, CopyError> {
        let file = created.file(path).map_err(|e| cannot_write(path, &e))?;
        self.present.push(path.to_path_buf());
        Ok(file)
    }

    fn copy_file(&mut self, name: &str, to: &Path, created: &mut Created) -> Result<(), CopyError> {
        let from = self.source.join(name);
        let mut source = open_source(&from)?;
        let mut copy = self.create(to, created)?;
        copy_stream(&mut source, &mut copy).map_err(|e| match e {
            CopyError::Damage(e) => cannot_read(&from, &e),
            CopyError::Fatal(e) => cannot_write(to, &e),
        })
    }

    /// Give the temporary copy of `name` its final name, if there is one.
    fn publish(&mut self, name: &str, created: &mut Created) -> Result<(), CopyError> {
        let (temp, path) = (self.temp(name), self.target.join(name));
        if let Some(present) = self.present.iter_mut().find(|present| **present == temp) {
            created
                .rename(&temp, &path)
                .map_err(|e| cannot_write(&path, &e))?;
            *present = path;
        }
        Ok(())
    }

    fn remove(&mut self, path: &Path, created: &mut Created) -> Result<(), Box<dyn Error>> {
        if let Some(index) = self.present.iter().position(|present| present == path) {
            created
                .remove(path)
                .map_err(|e| format!("cannot remove {}: {e}", quote(path)))?;
            self.present.remove(index);
        }
        Ok(())
    }

    /// Empty `target` before another attempt, so that it never holds two copies (D-051). Newest
    /// first, so the metadata goes before the files it describes.
    fn remove_copy(&mut self, created: &mut Created) -> Result<(), Box<dyn Error>> {
        while let Some(path) = self.present.last().cloned() {
            self.remove(&path, created)?;
        }
        Ok(())
    }
}

fn damage(reason: &dyn std::fmt::Display) -> CopyError {
    CopyError::Damage(reason.to_string())
}

/// The names of the index files in `src_vector_dir` that the snapshot needs, metadata last.
///
/// Empty when there is no metadata file: the live index is empty or has never been dumped.
/// Graph and data files are absent for an empty index. Anything that is not a regular file is
/// an error, because a link could lead to a file outside the directory (GH #1183).
pub(super) fn find_vector_files(
    src_vector_dir: &Path,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let is_present = |name: &str| -> Result<bool, Box<dyn std::error::Error>> {
        let path = src_vector_dir.join(name);
        if !exists(&path)? {
            return Ok(false);
        }
        if !std::fs::symlink_metadata(&path)?.is_file() {
            return Err(format!("vector file '{}' is not a regular file", path.display()).into());
        }
        Ok(true)
    };

    if !is_present(VECTOR_META_FILENAME)? {
        return Ok(Vec::new());
    }
    let meta_src = src_vector_dir.join(VECTOR_META_FILENAME);
    let in_metadata = |e: &dyn std::fmt::Display| {
        format!(
            "failed to read vector metadata '{}': {e}",
            meta_src.display()
        )
    };
    let metadata = std::fs::read_to_string(&meta_src).map_err(|e| in_metadata(&e))?;
    let basename = saved_basename(&metadata).map_err(|e| in_metadata(&e))?;

    let mut names = Vec::new();
    for name in [
        format!("{basename}.hnsw.graph"),
        format!("{basename}.hnsw.data"),
    ] {
        if is_present(&name)? {
            names.push(name);
        }
    }
    names.push(VECTOR_META_FILENAME.to_string());
    Ok(names)
}

/// Copy the files `names` from `src_vector_dir` into `dst_vector_dir`.
pub(super) fn copy_vector_files(
    src_vector_dir: &Path,
    names: &[String],
    dst_vector_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    if names.is_empty() {
        return Ok(());
    }

    for name in names {
        let src = src_vector_dir.join(name);
        let dst = dst_vector_dir.join(name);
        // Never write to `dst` itself: `fs::copy` empties a file that is copied onto itself,
        // and it writes through links.
        let temp = dst_vector_dir.join(format!(".{name}.snapshot.tmp"));
        let copied = remove_if_exists(&temp)
            .and_then(|()| std::fs::copy(&src, &temp))
            .and_then(|_| std::fs::rename(&temp, &dst));
        if let Err(e) = copied {
            let _ = std::fs::remove_file(&temp);
            return Err(format!(
                "failed to copy vector file '{}' to '{}': {e}",
                src.display(),
                dst.display()
            )
            .into());
        }
    }

    info!(
        src = %src_vector_dir.display(),
        dst = %dst_vector_dir.display(),
        "vector files copied into snapshot"
    );

    Ok(())
}

fn remove_if_exists(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "index_copy_tests.rs"]
mod tests;
