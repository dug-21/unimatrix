//! The single shared slug-store resolution funnel (vnc-048, Component 1).
//!
//! `export`, `import` and `snapshot` resolve a `--slug` target through this ONE funnel so
//! the three reuse invariants (ADR-001) and the pre-open existence gate (ADR-002)
//! are held structurally in a single place:
//!
//! - **One base derivation** — `paths.data_dir.parent()` via the existing fallback
//!   idiom (no `unwrap`/`expect`, C-1). This is the `.unimatrix` base by
//!   construction in all four deploy shapes.
//! - **One join site** — [`super::per_slug_data_dir`], which accepts a
//!   `&ProjectSlug` only (never a raw `&str`, C-2). Traversal is closed
//!   structurally at `ProjectSlug::try_from`.
//! - **One validation edge** — [`super::ProjectRegistry::validate_slug`] (charset +
//!   reserved), run before ANY filesystem or DB access (AC-04).
//!
//! The funnel then applies the **existence gate**: `db_path.try_exists()` strictly
//! before any caller reaches `SqlxStore::open` (C-3, ADR-002). `open` auto-creates
//! and migrates, so it must never be the gate. A miss fails loud naming the
//! fully-resolved absolute path + slug + next action (ADR-006). A store that cannot
//! be examined is reported as that, not as missing (vnc-051 D-048, D-057). The funnel opens
//! no DB, checks no PID, reads no audit log, and mutates no filesystem — the
//! import-only live-PID and non-empty-audit gates layer on top of it in the caller.

use std::io;
use std::path::{Path, PathBuf};

use crate::error::ServerError;
use crate::http::ProjectSlug;
use crate::project::ProjectPaths;

use super::{PROJECT_DB_NAME, PROJECT_VECTOR_DIR, ProjectRegistry, per_slug_data_dir};

/// Resolved per-slug store target paths (vnc-048).
///
/// Derived once by [`find_slug_store`]; callers use `db_path` for
/// `SqlxStore::open` and (import only) `vector_dir` as the HNSW rebuild target
/// (ADR-004). `pid_path` is NOT here — it stays base-scoped on the caller's
/// `ProjectPaths` (ADR-003/004) and must not be tidied into this struct.
#[derive(Debug)]
pub(crate) struct SlugStorePaths {
    /// The per-slug database file: `{base}/<slug>/unimatrix.db` (`PROJECT_DB_NAME`).
    pub db_path: PathBuf,
    /// The per-slug vector index dir: `{base}/<slug>/vector` (`PROJECT_VECTOR_DIR`).
    pub vector_dir: PathBuf,
    /// The store base the slug was joined to: the parent of the caller's `data_dir`.
    pub base: PathBuf,
    /// The validated slug.
    pub slug: ProjectSlug,
}

/// Why [`find_slug_store`] returned no store.
#[derive(Debug)]
pub(crate) enum SlugStoreError {
    /// The slug is invalid, or there is no store for it.
    Refused(ServerError),
    /// The look at the database failed, so it is unknown whether the store exists.
    CannotExamine {
        store: SlugStorePaths,
        error: io::Error,
    },
}

impl From<SlugStoreError> for ServerError {
    fn from(e: SlugStoreError) -> Self {
        match e {
            SlugStoreError::Refused(e) => e,
            SlugStoreError::CannotExamine { store, error } => ServerError::Config(format!(
                "cannot examine {}: {error}",
                store.db_path.display()
            )),
        }
    }
}

/// Resolve the runtime's literal-slug store for `raw_slug` under the base derived
/// from `paths` (vnc-048, ADR-001/002), telling "missing" from "cannot look".
///
/// Ordered contract (the reuse triad + pre-open existence gate):
/// 1. validate `raw_slug` → `ProjectSlug` (charset + reserved) — before any FS/DB.
/// 2. derive `base = paths.data_dir.parent()` via the fallback idiom (NO `unwrap`).
/// 3. join `slug_dir = per_slug_data_dir(base, &slug)` — the ONLY join site.
/// 4. derive `db_path`/`vector_dir` from the canonical name constants.
/// 5. existence gate: `db_path.try_exists()` else fail loud with the absolute path.
///
/// Returns [`SlugStorePaths`] on a store that already exists on disk; never opens
/// the DB and never creates a directory, file, or WAL.
pub(crate) fn find_slug_store(
    paths: &ProjectPaths,
    raw_slug: &str,
) -> Result<SlugStorePaths, SlugStoreError> {
    // ── Step 1: validation edge — before ANY filesystem or DB access (AC-04, C-2) ──
    // `validate_slug` = `ProjectSlug::try_from` (charset) THEN `is_reserved_slug`.
    // On Err the ServerError::Config message already names the rejected raw slug;
    // no filesystem is touched (R-08, R-14).
    let slug = ProjectRegistry::validate_slug(raw_slug).map_err(SlugStoreError::Refused)?;

    // ── Step 2: base derivation — the ONE derivation, NO unwrap (C-1) ──
    // Exact idiom from projects.rs `ProjectRegistry::resolve` / main.rs. `parent()`
    // is the `.unimatrix` base by construction (ensure_data_directory builds
    // data_dir = base.join(hash)). The None branch (data_dir at fs root) falls back
    // to data_dir itself; the existence gate below then fails loud — never unwrap.
    let base = paths
        .data_dir
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| paths.data_dir.clone());

    // ── Step 3: join site — the ONE join, &ProjectSlug only (C-2) ──
    // A raw &str cannot reach here: `per_slug_data_dir` takes `&ProjectSlug`, the
    // proof `slug` passed the validation edge. Traversal closed structurally.
    let slug_dir = per_slug_data_dir(&base, &slug);

    // ── Step 4: derive store paths from the canonical name constants (no literals) ──
    let db_path = slug_dir.join(PROJECT_DB_NAME);
    let vector_dir = slug_dir.join(PROJECT_VECTOR_DIR);

    // ── Step 5: EXISTENCE GATE — strictly before any SqlxStore::open (C-3, AC-03) ──
    // `try_exists()` is a pure read: no store, dir, WAL, or output file is created
    // (R-02, R-14). This is also where a host bind-mount base miss surfaces — the
    // printed absolute path distinguishes a base miss from a typo (ADR-006).
    let store = SlugStorePaths {
        db_path,
        vector_dir,
        base,
        slug,
    };
    match store.db_path.try_exists() {
        Ok(true) => Ok(store),
        Ok(false) => Err(SlugStoreError::Refused(no_store(&store))),
        // A plain file in place of a directory holds no store (D-057).
        Err(e) if e.kind() == io::ErrorKind::NotADirectory => {
            Err(SlugStoreError::Refused(no_store(&store)))
        }
        Err(error) => Err(SlugStoreError::CannotExamine { store, error }),
    }
}

/// [`find_slug_store`] for `export` and `import`: every error is a [`ServerError`]
/// (converts to `Box<dyn Error>` upstream via `?`).
pub(crate) fn resolve_slug_store(
    paths: &ProjectPaths,
    raw_slug: &str,
) -> Result<SlugStorePaths, ServerError> {
    Ok(find_slug_store(paths, raw_slug)?)
}

fn no_store(store: &SlugStorePaths) -> ServerError {
    ServerError::Config(format!(
        "no store found for slug '{slug}' at {abs}: expected the runtime's \
         per-slug store. Run `project register {slug}` and restart. The store base \
         comes from HOME; --project-dir does not select it.",
        slug = store.slug,
        abs = store.db_path.display()
    ))
}

/// Check that the server routes `slug`, using the server's own config result
/// (global, per-project and `UNIMATRIX_CONFIG` layers; #1088). A config that
/// does not load is reported as that, not as a missing project.
pub(crate) fn ensure_routed_slug(
    home: &Path,
    data_dir: &Path,
    slug: &ProjectSlug,
) -> Result<(), ServerError> {
    let routed = crate::infra::config::load_config(home, data_dir)
        .map_err(|e| ServerError::Config(format!("cannot load the server config: {e}")))?
        .projects;
    if routed.contains(slug) {
        return Ok(());
    }
    Err(ServerError::Config(format!(
        "project '{slug}' is not registered in {}; run `unimatrix project register {slug}` \
         first, or check --project-dir (in the container: --project-dir /data)",
        data_dir.display()
    )))
}

#[cfg(test)]
#[path = "slug_store_tests.rs"]
mod tests;
