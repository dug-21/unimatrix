//! Names and directories that `register` and purge refuse (#1123).

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::super::tests::Fixture;
use super::*;

const HASH: &str = "0123456789abcdef";

/// Every path below `dir` with its contents (directories have none).
fn tree(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(tree(&path));
            out.insert(path, None);
        } else {
            out.insert(path.clone(), Some(std::fs::read(&path).unwrap()));
        }
    }
    out
}

fn fill(dir: &Path, files: &[&str]) {
    for file in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }
}

fn purge(fx: &Fixture, slug: &str) -> Result<(), ServerError> {
    fx.registry().delete(slug, true, Some(slug))
}

/// Both commands refuse `slug` with `reason`, and nothing changes.
fn assert_refused(fx: &Fixture, slug: &str, reason: &str) {
    let before = (tree(&fx.base_dir), tree(&fx.config_data_dir));
    for err in [purge(fx, slug), fx.registry().register(slug)] {
        let err = err.expect_err(slug).to_string();
        assert!(err.contains(reason), "{slug}: {err}");
    }
    assert_eq!((tree(&fx.base_dir), tree(&fx.config_data_dir)), before);
}

#[test]
fn test_server_data_dir_hash_refused() {
    let fx = Fixture::new();
    let server = ["token", "tokens.json", "tls/key.pem", "config.toml"];
    fill(&fx.slug_dir(HASH), &server);
    // A stopped local data directory can look exactly like a slug store.
    fill(&fx.slug_dir("deadbeefdeadbeef"), &["unimatrix.db"]);
    assert_refused(&fx, HASH, "16 hex characters");
    assert_refused(&fx, "deadbeefdeadbeef", "16 hex characters");
}

#[test]
fn test_near_hash_names_still_register() {
    let fx = Fixture::new();
    for ok in ["0123456789abcde", "0123456789abcdef0", "0123456789abcdeg"] {
        fx.registry().register(ok).unwrap();
        purge(&fx, ok).unwrap();
    }
}

#[test]
fn test_server_credentials_dir_refused() {
    for file in ["token", "tokens.json", "tls/key.pem"] {
        let fx = Fixture::new();
        fill(&fx.slug_dir("alpha"), &["unimatrix.db", file]);
        assert_refused(&fx, "alpha", "holds a server's own files");
    }
}

#[test]
fn test_non_store_dir_refused() {
    let fx = Fixture::new();
    fill(&fx.slug_dir("bin"), &["unimatrix"]);
    fill(&fx.slug_dir("pkg"), &["node_modules/x.js"]);
    assert_refused(&fx, "bin", "does not look like a project store");
    assert_refused(&fx, "pkg", "does not look like a project store");
}

#[test]
fn test_symlink_and_file_refused() {
    let fx = Fixture::new();
    fill(&fx.slug_dir("real"), &["unimatrix.db"]);
    std::os::unix::fs::symlink(fx.slug_dir("real"), fx.slug_dir("link")).unwrap();
    std::fs::write(fx.slug_dir("file"), "x").unwrap();
    assert_refused(&fx, "link", "is a symlink or a file");
    assert_refused(&fx, "file", "is a symlink or a file");
}

#[test]
fn test_reserved_name_refused() {
    let fx = Fixture::new();
    fill(&fx.slug_dir("tools"), &["unimatrix.db"]);
    assert_refused(&fx, "tools", "is reserved");
}

#[test]
fn test_purge_leftover_store_dir_without_db() {
    for left in [
        "unimatrix.db-wal",
        "unimatrix.db.v8-backup",
        "vector/unimatrix.hnsw.data",
        "config.toml",
    ] {
        let fx = Fixture::new();
        fill(&fx.slug_dir("alpha"), &[left]);
        purge(&fx, "alpha").unwrap_or_else(|e| panic!("{left}: {e}"));
        assert!(!fx.slug_dir("alpha").exists(), "{left}");
    }
    let fx = Fixture::new();
    std::fs::create_dir(fx.slug_dir("alpha")).unwrap();
    purge(&fx, "alpha").expect("empty directory");
}

#[test]
fn test_register_accepts_empty_dir_and_pre_placed_config() {
    let fx = Fixture::new();
    std::fs::create_dir(fx.slug_dir("alpha")).unwrap();
    std::fs::create_dir(fx.slug_dir("beta")).unwrap();
    std::fs::write(fx.slug_dir("beta").join("config.toml"), "").unwrap();
    fx.registry().register("alpha").unwrap();
    fx.registry().register("beta").unwrap();
}

#[test]
fn test_plain_delete_undoes_a_registered_hash() {
    let fx = Fixture::new();
    fill(&fx.slug_dir(HASH), &["token", "unimatrix.db"]);
    fx.set_routing(&[HASH, "beta"]);
    let before = tree(&fx.base_dir);
    fx.registry().delete(HASH, false, None).unwrap();
    assert_eq!(tree(&fx.base_dir), before);
    let config = std::fs::read_to_string(fx.config_data_dir.join("config.toml")).unwrap();
    assert!(
        !config.contains(HASH) && config.contains("beta"),
        "{config}"
    );
}
