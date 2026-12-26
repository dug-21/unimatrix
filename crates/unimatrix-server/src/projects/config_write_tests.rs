//! Stanza removal, and how `config.toml` is written (#1122, #1113).

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::super::tests::Fixture;
use super::*;

fn config(fx: &Fixture) -> PathBuf {
    fx.config_data_dir.join(CONFIG_FILE)
}

fn read(fx: &Fixture) -> String {
    std::fs::read_to_string(config(fx)).unwrap()
}

fn chmod(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn purge(fx: &Fixture, slug: &str) -> Result<(), ServerError> {
    fx.registry().delete(slug, true, Some(slug))
}

fn routed(fx: &Fixture) -> Vec<String> {
    let rows = fx.registry().scan_registered().unwrap();
    rows.iter().map(|r| r.slug.to_string()).collect()
}

#[test]
fn test_delete_and_purge_remove_only_the_slugs_stanza() {
    for with_purge in [false, true] {
        let fx = Fixture::new();
        std::fs::write(config(&fx), "[http]\ncontent_port = 9443\n").unwrap();
        for slug in ["alpha", "beta", "gamma"] {
            fx.registry().register(slug).unwrap();
        }
        let confirm = with_purge.then_some("beta");
        fx.registry().delete("beta", with_purge, confirm).unwrap();
        assert_eq!(routed(&fx), ["alpha", "gamma"]);
        assert!(read(&fx).contains("content_port = 9443"));
        assert_eq!(fx.slug_db("beta").exists(), !with_purge);
    }
}

#[test]
fn test_removing_last_stanza_drops_the_projects_key() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    fx.registry().delete("alpha", false, None).unwrap();
    assert!(!read(&fx).contains("projects"), "{}", read(&fx));
}

#[test]
fn test_delete_then_register_reattaches_without_config_edit() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    fx.registry().delete("alpha", false, None).unwrap();
    assert!(routed(&fx).is_empty());
    fx.registry().register("alpha").expect("re-attach");
    assert_eq!(routed(&fx), ["alpha"]);
}

#[test]
fn test_leftover_stanza_without_data_is_removed() {
    for (with_purge, confirm) in [(false, None), (true, Some("alpha"))] {
        let fx = Fixture::new();
        fx.set_routing(&["alpha"]);
        fx.registry().delete("alpha", with_purge, confirm).unwrap();
        assert!(routed(&fx).is_empty());
        let again = fx.registry().delete("alpha", with_purge, confirm);
        again.expect_err("nothing left to do");
    }
}

#[test]
fn test_malformed_config_stops_delete_and_purge() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    std::fs::write(config(&fx), "not = = toml").unwrap();
    let results = [
        fx.registry().delete("alpha", false, None),
        purge(&fx, "alpha"),
    ];
    for err in results {
        let err = err.unwrap_err().to_string();
        assert!(err.contains("malformed"), "{err}");
        assert!(err.contains("nothing was changed"), "{err}");
    }
    assert_eq!(read(&fx), "not = = toml");
    assert!(fx.slug_db("alpha").exists());
}

#[test]
fn test_unwritable_config_stops_purge_until_stanza_removed_by_hand() {
    if crate::test_support::skip_if_root("test_unwritable_config_stops_purge") {
        return;
    }
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    chmod(&fx.config_data_dir, 0o500);
    let purged = purge(&fx, "alpha").unwrap_err().to_string();
    let deleted = fx.registry().delete("alpha", false, None);
    chmod(&fx.config_data_dir, 0o700);
    for err in [purged, deleted.unwrap_err().to_string()] {
        assert!(err.contains("by hand, restart the server"), "{err}");
        assert!(err.contains(&config(&fx).display().to_string()), "{err}");
    }
    assert!(fx.slug_db("alpha").exists());

    // The way out the error names. Nothing is written once the stanza is gone.
    fx.set_routing(&["beta"]);
    chmod(&fx.config_data_dir, 0o500);
    let rerun = purge(&fx, "alpha");
    chmod(&fx.config_data_dir, 0o700);
    rerun.expect("no config write needed");
    assert!(!fx.slug_dir("alpha").exists());
}

#[test]
fn test_unreadable_config_is_not_overwritten() {
    if crate::test_support::skip_if_root("test_unreadable_config_is_not_overwritten") {
        return;
    }
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    fx.set_routing(&["alpha", "beta"]);
    let before = read(&fx);
    chmod(&config(&fx), 0o000);
    let registered = fx.registry().register("gamma");
    let deleted = fx.registry().delete("alpha", false, None);
    chmod(&config(&fx), 0o600);
    for err in [registered, deleted] {
        let err = err.unwrap_err().to_string();
        assert!(err.contains("cannot be read"), "{err}");
    }
    assert_eq!(read(&fx), before);
}

#[test]
fn test_config_and_seed_are_written_0600() {
    let fx = Fixture::new();
    std::fs::write(config(&fx), "").unwrap();
    chmod(&config(&fx), 0o666);
    fx.registry().register("alpha").unwrap();
    assert_eq!(mode(&config(&fx)), 0o600);
    assert_eq!(mode(&fx.slug_dir("alpha").join(CONFIG_FILE)), 0o600);
    chmod(&config(&fx), 0o666);
    fx.registry().delete("alpha", false, None).unwrap();
    assert_eq!(mode(&config(&fx)), 0o600);
    let names = std::fs::read_dir(&fx.config_data_dir).unwrap();
    let names: Vec<_> = names.map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, [CONFIG_FILE], "no temp file, no tokens.lock");
}

#[test]
fn test_warning_when_global_config_still_declares_the_slug() {
    let fx = Fixture::new();
    let slug = ProjectSlug::try_from("alpha").unwrap();
    let global = fx.base_dir.join(CONFIG_FILE);
    std::fs::write(&global, "[[projects]]\nslug = \"alpha\"\n").unwrap();
    chmod(&global, 0o600);
    fx.registry().register("alpha").unwrap();
    fx.registry().register("beta").unwrap();

    // While another stanza is left, this file's list hides the global one.
    fx.registry().delete("alpha", false, None).unwrap();
    assert_eq!(fx.registry().still_declared_warning(&slug), None);

    fx.registry().delete("beta", false, None).unwrap();
    let warning = fx.registry().still_declared_warning(&slug).unwrap();
    assert!(warning.contains("still declared"), "{warning}");
    assert!(warning.contains(&global.display().to_string()), "{warning}");
    assert!(warning.contains("UNIMATRIX_CONFIG"), "{warning}");
}

#[test]
fn test_failed_reload_is_reported_and_does_not_fail_delete() {
    let fx = Fixture::new();
    let slug = ProjectSlug::try_from("alpha").unwrap();
    fx.registry().register("alpha").unwrap();
    std::fs::write(fx.base_dir.join(CONFIG_FILE), "not = = toml").unwrap();
    fx.registry().delete("alpha", false, None).unwrap();
    let warning = fx.registry().still_declared_warning(&slug).unwrap();
    assert!(warning.contains("could not check"), "{warning}");
}
