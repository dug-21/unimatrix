//! Slug-store resolution funnel: validation, existence gate, error texts.

use super::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// Build a `ProjectPaths` whose `data_dir` is `data_dir` and whose other fields
/// are inert placeholders derived from it. The funnel only reads `.data_dir`.
fn paths_with_data_dir(data_dir: PathBuf) -> ProjectPaths {
    ProjectPaths {
        project_root: PathBuf::from("/nonexistent/project/root"),
        project_hash: "0000000000000000".to_string(),
        db_path: data_dir.join(PROJECT_DB_NAME),
        vector_dir: data_dir.join(PROJECT_VECTOR_DIR),
        pid_path: data_dir.join("unimatrix.pid"),
        socket_path: data_dir.join("unimatrix.sock"),
        mcp_socket_path: data_dir.join("unimatrix-mcp.sock"),
        log_path: data_dir.join("unimatrix.log"),
        data_dir,
        warnings: Vec::new(),
    }
}

/// Snapshot the immediate children of `dir` (empty set if `dir` is absent).
fn children(dir: &Path) -> BTreeSet<PathBuf> {
    match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => BTreeSet::new(),
    }
}

/// Seed a real per-slug store (`base/<slug>/unimatrix.db`) so the existence gate
/// passes; returns the slug dir.
fn seed_store(base: &Path, slug: &str) -> PathBuf {
    let slug_dir = base.join(slug);
    std::fs::create_dir_all(&slug_dir).expect("create slug dir");
    std::fs::write(slug_dir.join(PROJECT_DB_NAME), b"seed").expect("write db");
    slug_dir
}

// ── Base derivation (R-05, C-1, NFR-4) — AC-01 ────────────────────────────

#[test]
fn test_resolve_slug_store_base_is_data_dir_parent() {
    let base = TempDir::new().unwrap();
    // data_dir is a path-hash dir under the base; base == data_dir.parent().
    let data_dir = base.path().join("deadbeefdeadbeef");
    seed_store(base.path(), "alpha");

    let paths = paths_with_data_dir(data_dir);
    let resolved = resolve_slug_store(&paths, "alpha").expect("resolve ok");

    // The resolved db lives under `{base}/<slug>/` — its parent is the slug dir.
    assert_eq!(
        resolved.db_path.parent().unwrap(),
        base.path().join("alpha")
    );
}

#[test]
fn test_resolve_slug_store_parent_none_uses_fallback_no_unwrap() {
    // data_dir with no parent (`.parent() == None`) must NOT panic — the
    // fallback idiom clones data_dir. Root "/" has parent None.
    let paths = paths_with_data_dir(PathBuf::from("/"));
    // Guard: the fallback path is exercised (no panic), and the existence gate
    // then fails loud because no store exists at the resolved path.
    let err = resolve_slug_store(&paths, "alpha").expect_err("missing store errors");
    assert!(matches!(err, ServerError::Config(_)));
}

#[test]
fn test_resolve_slug_store_in_container_shape_derivation() {
    // In-container shape 1: data_dir == /data/.unimatrix/<hash>.
    // No FS at /data in CI — assert the derivation, expect the existence-gate Err.
    let paths = paths_with_data_dir(PathBuf::from("/data/.unimatrix/deadbeefdeadbeef"));
    let err = resolve_slug_store(&paths, "alpha").expect_err("no store in CI");
    let ServerError::Config(msg) = err else {
        panic!("expected ServerError::Config, got {err:?}");
    };
    // Resolved slug dir parent is the .unimatrix base; db_path names it.
    assert!(
        msg.contains("/data/.unimatrix/alpha/unimatrix.db"),
        "message must name the resolved absolute db_path: {msg}"
    );
}

#[test]
fn test_resolve_slug_store_local_dev_shape_derivation() {
    // Local-dev shape 2: data_dir under a ~/.unimatrix-style base.
    let base = TempDir::new().unwrap();
    let unimatrix_base = base.path().join(".unimatrix");
    let data_dir = unimatrix_base.join("deadbeefdeadbeef");
    seed_store(&unimatrix_base, "beta");

    let paths = paths_with_data_dir(data_dir);
    let resolved = resolve_slug_store(&paths, "beta").expect("resolve ok");

    // db_path = `{unimatrix_base}/<slug>/unimatrix.db`; two parents up is the base.
    assert_eq!(
        resolved.db_path.parent().unwrap().parent().unwrap(),
        unimatrix_base
    );
}

// ── Validation edge (R-08, C-2, NFR-8) — AC-04 ────────────────────────────
//
// `per_slug_data_dir` accepts only `&ProjectSlug`; passing a raw `&str` will
// not compile. That is the NFR-8 traversal-closure proof by construction — no
// runtime test can smuggle a raw string into the join site.

#[test]
fn test_resolve_slug_store_rejects_charset_invalid() {
    let base = TempDir::new().unwrap();
    let data_dir = base.path().join("deadbeefdeadbeef");
    let paths = paths_with_data_dir(data_dir);
    let before = children(base.path());

    for raw in ["Foo!", "a_b", "-lead", "UPPER", &"a".repeat(64)] {
        let err = resolve_slug_store(&paths, raw).expect_err("charset reject");
        assert!(matches!(err, ServerError::Config(_)), "raw {raw:?}");
    }
    // Validation is pre-FS: no directory/file created under the base.
    assert_eq!(
        children(base.path()),
        before,
        "no FS side effects on reject"
    );
}

#[test]
fn test_resolve_slug_store_rejects_traversal() {
    let base = TempDir::new().unwrap();
    let data_dir = base.path().join("deadbeefdeadbeef");
    let paths = paths_with_data_dir(data_dir);
    let before = children(base.path());

    for raw in ["../x", "..", "%2e%2e", "/abs", "a/b", "a\\b", "a\0b"] {
        let err = resolve_slug_store(&paths, raw).expect_err("traversal reject");
        assert!(matches!(err, ServerError::Config(_)), "raw {raw:?}");
    }
    // Zero filesystem touch — the raw &str never reached per_slug_data_dir.
    assert_eq!(
        children(base.path()),
        before,
        "no FS side effects on traversal"
    );
}

#[test]
fn test_resolve_slug_store_rejects_reserved() {
    let base = TempDir::new().unwrap();
    let data_dir = base.path().join("deadbeefdeadbeef");
    let paths = paths_with_data_dir(data_dir);
    let before = children(base.path());

    for raw in ["v1", "health", "observe", "tools"] {
        let err = resolve_slug_store(&paths, raw).expect_err("reserved reject");
        assert!(matches!(err, ServerError::Config(_)), "raw {raw:?}");
    }
    assert_eq!(
        children(base.path()),
        before,
        "no FS side effects on reserved"
    );
}

#[test]
fn test_resolve_slug_store_accepts_boundary_lengths() {
    let base = TempDir::new().unwrap();
    let data_dir = base.path().join("deadbeefdeadbeef");
    let paths = paths_with_data_dir(data_dir);

    // 1-byte and 63-byte valid slugs pass validation, then hit the existence
    // gate (no store seeded) → Err, proving validation admitted them.
    for raw in ["a", &"a".repeat(63)] {
        let err = resolve_slug_store(&paths, raw).expect_err("existence gate");
        let ServerError::Config(msg) = err else {
            panic!("expected ServerError::Config, got {err:?}");
        };
        assert!(
            msg.contains("no store found"),
            "raw len {}: {msg}",
            raw.len()
        );
    }
}

// ── Existence gate before open (R-02, C-3) — AC-03 ────────────────────────

#[test]
fn test_resolve_slug_store_missing_db_errors_before_open() {
    let base = TempDir::new().unwrap();
    let data_dir = base.path().join("deadbeefdeadbeef");
    let paths = paths_with_data_dir(data_dir);
    let slug_dir = base.path().join("alpha");
    let before = children(&slug_dir); // empty — slug dir does not exist

    let err = resolve_slug_store(&paths, "alpha").expect_err("missing db errors");
    let ServerError::Config(msg) = err else {
        panic!("expected ServerError::Config, got {err:?}");
    };
    let expected = slug_dir.join(PROJECT_DB_NAME);
    assert!(
        msg.contains(&expected.display().to_string()),
        "message must contain the resolved absolute db_path: {msg}"
    );
    // Nothing created at the slug dir: no db, no vector/, no -wal/-shm.
    assert_eq!(
        children(&slug_dir),
        before,
        "existence gate created nothing"
    );
    assert!(!slug_dir.exists(), "slug dir must not be created");
}

#[test]
fn test_resolve_slug_store_vector_only_dir_is_missing_store() {
    let base = TempDir::new().unwrap();
    let data_dir = base.path().join("deadbeefdeadbeef");
    let paths = paths_with_data_dir(data_dir);
    // vector/ present but unimatrix.db absent — the gate is on the db file.
    let slug_dir = base.path().join("alpha");
    std::fs::create_dir_all(slug_dir.join(PROJECT_VECTOR_DIR)).unwrap();

    let err = resolve_slug_store(&paths, "alpha").expect_err("vector-only is missing");
    assert!(matches!(err, ServerError::Config(_)));
    // The db file was not created by the gate.
    assert!(!slug_dir.join(PROJECT_DB_NAME).exists());
}

// ── Host bind-mount fail-loud corner (R-06, SR-11, C-7) — AC-03 ───────────

#[test]
fn test_resolve_slug_store_host_base_miss_fails_loud_with_resolved_path() {
    // Base derives to a directory where the slug store does NOT exist
    // (simulating host $HOME/.unimatrix ≠ container base). The error names the
    // resolved absolute path actually tried, distinguishing a base miss.
    let host_base = TempDir::new().unwrap();
    let data_dir = host_base.path().join("hosthashhosthash");
    let paths = paths_with_data_dir(data_dir);

    let err = resolve_slug_store(&paths, "alpha").expect_err("host base miss");
    let ServerError::Config(msg) = err else {
        panic!("expected ServerError::Config, got {err:?}");
    };
    let tried = host_base.path().join("alpha").join(PROJECT_DB_NAME);
    assert!(
        msg.contains(&tried.display().to_string()),
        "must name the resolved absolute path tried: {msg}"
    );
}

// ── SlugStorePaths shape ──────────────────────────────────────────────────

#[test]
fn test_slug_store_paths_fields() {
    let base = TempDir::new().unwrap();
    let data_dir = base.path().join("deadbeefdeadbeef");
    let slug_dir = seed_store(base.path(), "gamma");
    let paths = paths_with_data_dir(data_dir);

    let resolved = resolve_slug_store(&paths, "gamma").expect("resolve ok");
    assert_eq!(resolved.db_path, slug_dir.join(PROJECT_DB_NAME));
    assert_eq!(resolved.vector_dir, slug_dir.join(PROJECT_VECTOR_DIR));
    // Concrete constant values (guards against a second literal drifting).
    assert_eq!(resolved.db_path, slug_dir.join("unimatrix.db"));
    assert_eq!(resolved.vector_dir, slug_dir.join("vector"));
}

// ── find_slug_store: "missing" against "cannot look" (vnc-051 D-048, D-057) ──

/// Every path under `dir`, links not followed.
fn tree(dir: &Path) -> BTreeSet<PathBuf> {
    let mut all = children(dir);
    for path in all.clone() {
        if path.is_dir() && !path.is_symlink() {
            all.extend(tree(&path));
        }
    }
    all
}

/// `find_slug_store` for `alpha` under `base`, checking that it creates nothing.
fn find_alpha(base: &Path) -> Result<SlugStorePaths, SlugStoreError> {
    let paths = paths_with_data_dir(base.join("deadbeefdeadbeef"));
    let before = tree(base);
    let found = find_slug_store(&paths, "alpha");
    assert_eq!(
        tree(base),
        before,
        "the lookup created or removed something"
    );
    found
}

#[track_caller]
fn assert_no_store(base: &Path) {
    let Err(SlugStoreError::Refused(refused)) = find_alpha(base) else {
        panic!("expected Refused");
    };
    let paths = paths_with_data_dir(base.join("deadbeefdeadbeef"));
    let resolved = resolve_slug_store(&paths, "alpha").expect_err("same refusal");
    assert_eq!(resolved.to_string(), refused.to_string());

    let msg = refused.to_string();
    let db_path = base.join("alpha").join(PROJECT_DB_NAME);
    for part in [
        "no store found for slug 'alpha'",
        &db_path.display().to_string(),
        "`project register alpha`",
        "comes from HOME",
        "--project-dir does not select it",
    ] {
        assert!(msg.contains(part), "missing {part:?}: {msg}");
    }
    assert!(!msg.contains("check --project-dir"), "{msg}");
}

/// The store cannot be examined; returns the system error.
#[track_caller]
fn assert_cannot_examine(base: &Path) -> io::Error {
    let Err(SlugStoreError::CannotExamine { store, error }) = find_alpha(base) else {
        panic!("expected CannotExamine");
    };
    let db_path = base.join("alpha").join(PROJECT_DB_NAME);
    assert_eq!(store.db_path, db_path);
    assert_eq!(
        store.vector_dir,
        base.join("alpha").join(PROJECT_VECTOR_DIR)
    );
    assert_eq!(store.base, base);
    assert_eq!(store.slug.as_str(), "alpha");

    let paths = paths_with_data_dir(base.join("deadbeefdeadbeef"));
    let msg = resolve_slug_store(&paths, "alpha")
        .expect_err("cannot examine")
        .to_string();
    let expected = format!("cannot examine {}: {error}", db_path.display());
    assert!(msg.contains(&expected), "missing {expected:?}: {msg}");
    for absent in ["no store found", "project register", "chown", "chmod"] {
        assert!(!msg.contains(absent), "contains {absent:?}: {msg}");
    }
    error
}

#[test]
fn test_find_slug_store_present_returns_base_and_slug() {
    let base = TempDir::new().unwrap();
    let slug_dir = seed_store(base.path(), "alpha");

    let store = find_alpha(base.path()).expect("store exists");
    assert_eq!(store.db_path, slug_dir.join(PROJECT_DB_NAME));
    assert_eq!(store.vector_dir, slug_dir.join(PROJECT_VECTOR_DIR));
    assert_eq!(store.base, base.path());
    assert_eq!(store.slug.as_str(), "alpha");
}

#[test]
fn test_find_slug_store_missing_is_refused() {
    let base = TempDir::new().unwrap();
    assert_no_store(base.path());
}

#[test]
fn test_find_slug_store_directory_without_database_is_refused() {
    let base = TempDir::new().unwrap();
    std::fs::create_dir(base.path().join("alpha")).unwrap();
    assert_no_store(base.path());
}

#[test]
fn test_find_slug_store_plain_file_is_refused() {
    let base = TempDir::new().unwrap();
    std::fs::write(base.path().join("alpha"), b"not a directory").unwrap();
    assert_no_store(base.path());
}

#[cfg(unix)]
#[test]
fn test_find_slug_store_dangling_link_is_refused() {
    use std::os::unix::fs::symlink;

    let store_link = TempDir::new().unwrap();
    symlink(
        store_link.path().join("gone"),
        store_link.path().join("alpha"),
    )
    .unwrap();
    assert_no_store(store_link.path());

    let db_link = TempDir::new().unwrap();
    let slug_dir = db_link.path().join("alpha");
    std::fs::create_dir(&slug_dir).unwrap();
    symlink(slug_dir.join("gone.db"), slug_dir.join(PROJECT_DB_NAME)).unwrap();
    assert_no_store(db_link.path());
}

#[cfg(unix)]
#[test]
fn test_find_slug_store_link_loop_cannot_be_examined() {
    let base = TempDir::new().unwrap();
    let slug_dir = base.path().join("alpha");
    std::fs::create_dir(&slug_dir).unwrap();
    let db_path = slug_dir.join(PROJECT_DB_NAME);
    std::os::unix::fs::symlink(&db_path, &db_path).unwrap();

    let error = assert_cannot_examine(base.path());
    assert_eq!(error.raw_os_error(), Some(nix::libc::ELOOP));
}

#[cfg(unix)]
#[test]
fn test_find_slug_store_unreadable_directory_cannot_be_examined() {
    use std::os::unix::fs::PermissionsExt;

    if crate::test_support::skip_if_root(
        "test_find_slug_store_unreadable_directory_cannot_be_examined",
    ) {
        return;
    }
    let base = TempDir::new().unwrap();
    let slug_dir = seed_store(base.path(), "alpha");
    let set_mode = |mode| {
        std::fs::set_permissions(&slug_dir, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    set_mode(0o000);
    let error = std::panic::catch_unwind(|| assert_cannot_examine(base.path()));
    set_mode(0o700); // before any panic, so that the temp dir can be removed

    let error = error.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
}

#[test]
fn test_find_slug_store_invalid_slug_is_refused_with_validation_text() {
    let base = TempDir::new().unwrap();
    let paths = paths_with_data_dir(base.path().join("deadbeefdeadbeef"));
    for raw in ["Foo!", "v1", "../x"] {
        let expected = ProjectRegistry::validate_slug(raw).expect_err("invalid");
        let Err(SlugStoreError::Refused(refused)) = find_slug_store(&paths, raw) else {
            panic!("expected Refused for {raw:?}");
        };
        assert_eq!(refused.to_string(), expected.to_string());
    }
    assert!(children(base.path()).is_empty());
}
