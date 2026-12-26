//! Slug directory lock: server claim at boot and exclusive lock at purge (#1121).

use tracing_test::traced_test;

use super::super::tests::Fixture;
use super::*;

fn slug(s: &str) -> ProjectSlug {
    ProjectSlug::try_from(s).unwrap()
}

fn slugs(names: &[&str]) -> Vec<ProjectSlug> {
    names.iter().map(|n| slug(n)).collect()
}

/// What a purge followed by a register does to the directory.
fn replace_dir(dir: &Path) {
    std::fs::rename(dir, dir.with_extension("old")).unwrap();
    std::fs::create_dir(dir).unwrap();
}

#[test]
fn test_purge_refused_while_served_changes_nothing() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let config = std::fs::read(fx.config_data_dir.join("config.toml")).unwrap();
    let (served, locks) = prepare(&fx.base_dir, &slugs(&["alpha"])).unwrap();
    assert_eq!((served.len(), locks.len()), (1, 1));

    let err = fx
        .registry()
        .delete("alpha", true, Some("alpha"))
        .unwrap_err()
        .to_string();

    for part in [
        "refusing to purge 'alpha'",
        "a running Unimatrix server is serving it",
        "Stop the server, then re-run 'project delete alpha --purge",
        "run 'project delete alpha', restart the server",
    ] {
        assert!(err.contains(part), "missing {part:?}: {err}");
    }
    assert!(fx.slug_db("alpha").exists());
    let after = std::fs::read(fx.config_data_dir.join("config.toml")).unwrap();
    assert_eq!(after, config);

    // The server is gone; a stale PID file must not block the purge.
    drop(locks);
    let pid_file = fx.config_data_dir.join("unimatrix.pid");
    std::fs::write(pid_file, std::process::id().to_string()).unwrap();
    fx.registry().delete("alpha", true, Some("alpha")).unwrap();
    assert!(!fx.slug_dir("alpha").exists());
}

#[test]
fn test_two_servers_share_a_slug_and_either_blocks_purge() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let declared = slugs(&["alpha"]);
    let (_, first) = prepare(&fx.base_dir, &declared).unwrap();
    let (_, second) = prepare(&fx.base_dir, &declared).unwrap();
    let dir = fx.slug_dir("alpha");
    drop(first);
    lock_for_purge(&dir, &declared[0]).unwrap_err();
    drop(second);
    assert!(lock_for_purge(&dir, &declared[0]).unwrap().is_some());
}

#[test]
fn test_claim_for_process_keeps_the_lock_after_return() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let declared = slugs(&["alpha"]);
    assert_eq!(
        claim_for_process(&fx.base_dir, &declared).unwrap(),
        declared
    );
    lock_for_purge(&fx.slug_dir("alpha"), &declared[0]).unwrap_err();
}

#[test]
#[traced_test]
fn test_boot_skips_missing_store_and_serves_the_rest() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    // One slug without a directory, one with a directory but no database.
    std::fs::create_dir(fx.slug_dir("empty")).unwrap();

    let (served, locks) = prepare(&fx.base_dir, &slugs(&["gone", "alpha", "empty"])).unwrap();

    assert_eq!(served, slugs(&["alpha"]));
    assert_eq!(locks.len(), 1, "a skipped slug is not locked");
    assert!(!fx.slug_dir("gone").exists(), "never auto-created");
    assert!(!fx.slug_db("empty").exists(), "never auto-created");
    assert!(logs_contain("ERROR"));
    assert!(logs_contain(
        "project 'gone' is in [[projects]] but has no store"
    ));
    assert!(logs_contain(
        "project 'empty' is in [[projects]] but has no store"
    ));
}

#[test]
fn test_boot_fails_when_no_store_exists_volume_remedy_first() {
    let fx = Fixture::new();
    let err = prepare(&fx.base_dir, &slugs(&["one", "two"]))
        .unwrap_err()
        .to_string();
    assert!(err.contains("'one'") && err.contains("'two'"), "{err}");
    let at = |part: &str| err.find(part).unwrap_or_else(|| panic!("{part:?}: {err}"));
    let volume = at("check that the data volume is mounted");
    assert!(volume < at("project delete one"));
    assert!(volume < at("project register one"));
    at("docker run --rm -v");
}

#[test]
fn test_boot_with_no_projects_declared_succeeds() {
    let fx = Fixture::new();
    let (served, locks) = prepare(&fx.base_dir, &[]).unwrap();
    assert!(served.is_empty() && locks.is_empty());
}

#[test]
#[traced_test]
fn test_boot_skips_slug_locked_by_a_purge() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    fx.registry().register("beta").unwrap();
    let purge = lock_for_purge(&fx.slug_dir("alpha"), &slug("alpha")).unwrap();
    assert!(purge.is_some());

    let (served, _locks) = prepare(&fx.base_dir, &slugs(&["alpha", "beta"])).unwrap();

    assert_eq!(served, slugs(&["beta"]));
    assert!(logs_contain("project 'alpha' is locked by a running"));
    let err = prepare(&fx.base_dir, &slugs(&["alpha"])).unwrap_err();
    assert!(err.to_string().contains("none of the declared"), "{err}");
}

#[test]
fn test_boot_unreadable_slug_dir_is_fatal() {
    use std::os::unix::fs::PermissionsExt;
    if crate::test_support::skip_if_root("test_boot_unreadable_slug_dir_is_fatal") {
        return;
    }
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    fx.registry().register("beta").unwrap();
    let chmod = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(fx.slug_dir("beta"), mode).unwrap();
    };
    chmod(0o000);
    let result = prepare(&fx.base_dir, &slugs(&["alpha", "beta"]));
    chmod(0o700);
    let err = result.unwrap_err().to_string();
    assert!(
        err.contains("cannot access the store of project 'beta'"),
        "{err}"
    );
}

#[test]
fn test_claim_retries_once_when_dir_replaced_before_lock() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("alpha");
    std::fs::create_dir(&dir).unwrap();
    let calls = std::cell::Cell::new(0);

    let claim = claim_shared(&dir, &|| {
        if calls.replace(calls.get() + 1) == 0 {
            replace_dir(&dir);
        }
    })
    .unwrap();

    let Claim::Held(file) = claim else {
        panic!("{claim:?}");
    };
    assert_eq!(calls.get(), 2);
    assert!(names_same_inode(&file, &dir).unwrap(), "the live directory");
    lock_for_purge(&dir, &slug("alpha")).unwrap_err();
}

#[test]
fn test_claim_gives_up_when_dir_keeps_being_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("alpha");
    std::fs::create_dir(&dir).unwrap();
    let claim = claim_shared(&dir, &|| {
        let _ = std::fs::remove_dir(dir.with_extension("old"));
        replace_dir(&dir);
    });
    assert!(matches!(claim, Ok(Claim::Busy)), "{claim:?}");
}

#[test]
fn test_purge_refuses_when_dir_replaced_before_lock() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("alpha");
    std::fs::create_dir(&dir).unwrap();
    let err = lock_exclusive(&dir, &slug("alpha"), &|| replace_dir(&dir))
        .unwrap_err()
        .to_string();
    assert!(err.contains("was replaced"), "{err}");
}
