//! Modes and owner of the slug store directories (#1113). The hand-over to
//! another user needs root: the infra suite `test_purge_safety.py` runs it.

use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::PathBuf;

use tracing_test::traced_test;

use super::super::tests::Fixture;
use super::*;
use crate::http::ProjectSlug;

fn chmod(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn store_dirs(fx: &Fixture, slug: &str) -> [PathBuf; 2] {
    let dir = fx.base_dir.join(slug);
    let vector = dir.join(PROJECT_VECTOR_DIR);
    [dir, vector]
}

/// The user running the test, as the owner of a directory it created.
fn me(fx: &Fixture) -> Option<StateOwner> {
    Some(StateOwner::owner_of(&fx.config_data_dir))
}

#[test]
fn test_register_tightens_existing_directories() {
    let fx = Fixture::new();
    // Fresh registration into an empty directory left by someone else.
    std::fs::create_dir(fx.base_dir.join("alpha")).unwrap();
    chmod(&fx.base_dir.join("alpha"), 0o777);
    fx.registry().register("alpha").unwrap();
    for dir in store_dirs(&fx, "alpha") {
        assert_eq!(mode(&dir) & 0o022, 0, "{}", dir.display());
        chmod(&dir, 0o777);
    }
    // Re-attach of a preserved store.
    fx.registry().delete("alpha", false, None).unwrap();
    fx.registry().register("alpha").unwrap();
    for dir in store_dirs(&fx, "alpha") {
        assert_eq!(mode(&dir), 0o755, "{}", dir.display());
    }
}

/// `register` stops early for a registered project, so the server corrects it.
#[traced_test]
#[test]
fn test_boot_tightens_directories_of_registered_projects() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let [dir, vector] = store_dirs(&fx, "alpha");
    let all = [fx.base_dir.clone(), dir, vector];
    let claim = || {
        let slug = ProjectSlug::try_from("alpha").unwrap();
        super::super::claim_for_process(&fx.base_dir, &[slug]).unwrap()
    };
    claim();
    assert!(!logs_contain("or replaced files"));
    for dir in &all {
        chmod(dir, 0o777);
    }
    assert_eq!(claim().len(), 1);
    for dir in &all {
        assert_eq!(mode(dir), 0o755, "{}", dir.display());
    }
    assert!(logs_contain("or replaced files"));
}

fn claim(fx: &Fixture) {
    let slug = ProjectSlug::try_from("alpha").unwrap();
    super::super::claim_for_process(&fx.base_dir, &[slug]).unwrap();
}

/// D-H17: an older `import --slug` under umask 0000 left index files 0666.
#[traced_test]
#[test]
fn test_writable_store_files_are_tightened_at_boot_and_on_reattach() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let [dir, vector] = store_dirs(&fx, "alpha");
    let files = [fx.slug_db("alpha"), vector.join("unimatrix.hnsw.data")];
    std::fs::write(&files[1], "index").unwrap();
    let config = dir.join(PROJECT_CONFIG_NAME);
    let loosen = || files.iter().for_each(|f| chmod(f, 0o666));
    let assert_tight = || files.iter().for_each(|f| assert_eq!(mode(f), 0o644));

    loosen();
    chmod(&config, 0o664);
    claim(&fx);
    assert_tight();
    for file in &files {
        assert!(logs_contain(&file.display().to_string()));
    }
    assert_eq!(mode(&config), 0o664, "the owner's file, checked at load");
    std::fs::write(&config, "# edited by hand\n").unwrap();

    loosen();
    fx.registry().delete("alpha", false, None).unwrap();
    fx.registry().register("alpha").unwrap();
    assert_tight();
}

/// A symlink could lead to a file outside the store; a project directory moved to
/// another disk must still be served.
#[traced_test]
#[test]
fn test_boot_changes_no_mode_through_a_symlink() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let [dir, vector] = store_dirs(&fx, "alpha");
    let outside = fx.base_dir.join("outside");
    std::fs::write(&outside, "x").unwrap();
    chmod(&outside, 0o666);
    symlink(&outside, vector.join("planted")).unwrap();
    claim(&fx);
    assert_eq!(mode(&outside), 0o666);

    let moved = fx.base_dir.join("moved");
    std::fs::rename(&dir, &moved).unwrap();
    symlink(&moved, &dir).unwrap();
    let loose = [
        moved.clone(),
        moved.join(PROJECT_VECTOR_DIR),
        moved.join(PROJECT_DB_NAME),
    ];
    loose.iter().for_each(|p| chmod(p, 0o777));
    claim(&fx);
    for path in &loose {
        assert_eq!(mode(path), 0o777, "{}", path.display());
    }
    assert!(logs_contain("leads through a symlink"));
}

#[test]
fn test_give_store_covers_sidecars_and_skips_missing_ones() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let [dir, _] = store_dirs(&fx, "alpha");
    give_store(&dir, me(&fx)).unwrap();
    for sidecar in ["unimatrix.db-wal", "unimatrix.db-shm"] {
        let path = dir.join(sidecar);
        let _ = std::fs::remove_file(&path);
        symlink("/dev/null", &path).unwrap();
        let err = give_store(&dir, me(&fx)).unwrap_err().to_string();
        assert!(err.contains(sidecar), "{err}");
        std::fs::remove_file(&path).unwrap();
    }
}

/// As root, following a link would give away a file outside the store.
#[test]
fn test_give_store_refuses_links() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let [dir, _] = store_dirs(&fx, "alpha");
    let outside = fx.base_dir.join("outside");
    std::fs::hard_link(fx.slug_db("alpha"), &outside).unwrap();
    assert_eq!(std::fs::metadata(&outside).unwrap().nlink(), 2);
    assert!(give_store(&dir, me(&fx)).is_err());
    std::fs::remove_file(fx.slug_db("alpha")).unwrap();
    symlink(&outside, fx.slug_db("alpha")).unwrap();
    assert!(give_store(&dir, me(&fx)).is_err());
}
