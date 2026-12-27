//! Client tokens across the project lifecycle (#1089): purge ends them, a fresh
//! register refuses while any are active, a plain delete keeps them.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::tests::{Fixture, write_entry};
use super::*;
use crate::http::state_owner::StateWriter;
use crate::http::token_table::tests::{tok, write_table};
use crate::http::token_table::{TOKENS_FILE, TokenTable};

/// Two data dirs of other `--project-dir` values under the same base.
const HASH_A: &str = "aaaaaaaaaaaaaaaa";
const HASH_B: &str = "bbbbbbbbbbbbbbbb";

fn other_dir(fx: &Fixture, hash: &str) -> PathBuf {
    let dir = fx.base_dir.join(hash);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn accepted(dir: &Path, token: u8) -> bool {
    TokenTable::open(dir).lookup_ct(&tok(token)).is_some()
}

fn purge(fx: &Fixture, slug: &str) -> Result<(), ServerError> {
    fx.registry().delete(slug, true, Some(slug))
}

fn chmod(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn test_purge_then_register_rejects_old_token_accepts_others() {
    let fx = Fixture::new();
    let own = fx.config_data_dir.clone();
    fx.registry().register("alpha").unwrap();
    write_table(
        &own,
        &[
            ("old", tok(1), "admin", &["alpha"], false),
            ("beta", tok(2), "admin", &["beta"], false),
        ],
    );
    assert!(accepted(&own, 1), "control: valid before the purge");

    purge(&fx, "alpha").unwrap();
    assert!(!accepted(&own, 1), "purge ends the token");
    fx.registry().register("alpha").unwrap();

    assert!(!accepted(&own, 1), "old token stays dead");
    assert!(accepted(&own, 2), "beta token unaffected");
    let slug = ProjectSlug::try_from("alpha").unwrap();
    let new = TokenTable::open(&own)
        .mint("new", crate::http::principal::TokenMode::Admin, &slug)
        .unwrap();
    assert!(TokenTable::open(&own).lookup_ct(&new).is_some());
}

#[test]
fn test_purge_revokes_in_tables_of_other_project_dirs() {
    let fx = Fixture::new();
    let (a, b) = (other_dir(&fx, HASH_A), other_dir(&fx, HASH_B));
    fx.registry().register("alpha").unwrap();
    write_table(&a, &[("one", tok(1), "admin", &["alpha"], false)]);
    write_table(&b, &[("two", tok(2), "admin", &["beta"], false)]);

    // Purge would fail if it wanted these locks: neither directory has a match.
    let held = [&b, &fx.config_data_dir].map(|dir| StateWriter::acquire(dir).unwrap());
    purge(&fx, "alpha").unwrap();
    drop(held);

    assert!(!accepted(&a, 1));
    assert!(accepted(&b, 2));
}

#[test]
fn test_purge_multi_slug_token_revoked_and_other_slugs_named() {
    let fx = Fixture::new();
    let a = other_dir(&fx, HASH_A);
    fx.registry().register("alpha").unwrap();
    write_table(&a, &[("multi", tok(1), "read", &["alpha", "beta"], false)]);
    let slug = ProjectSlug::try_from("alpha").unwrap();
    let view = TokenTable::open(&a).list_for(&slug).remove(0);
    assert_eq!(
        delete::revoked_line(&view, &slug),
        "revoked client token 'multi' (it also loses access to: beta)"
    );
    purge(&fx, "alpha").unwrap();
    assert!(!accepted(&a, 1));
}

#[test]
fn test_purge_without_confirm_keeps_tokens() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let a = other_dir(&fx, HASH_A);
    write_table(&a, &[("one", tok(1), "read", &["alpha"], false)]);
    fx.registry().delete("alpha", true, None).unwrap_err();
    assert!(accepted(&a, 1));
}

#[test]
fn test_purge_corrupt_table_in_other_dir_changes_nothing() {
    let fx = Fixture::new();
    let (a, b) = (other_dir(&fx, HASH_A), other_dir(&fx, HASH_B));
    fx.registry().register("alpha").unwrap();
    write_entry(&fx.slug_db("alpha"), "entry-1");
    write_table(&a, &[("one", tok(1), "read", &["alpha"], false)]);
    std::fs::write(b.join(TOKENS_FILE), "{not json").unwrap();

    let err = purge(&fx, "alpha").unwrap_err().to_string();

    let named = b.join(TOKENS_FILE).display().to_string();
    assert!(err.contains(&named), "names the table: {err}");
    assert!(accepted(&a, 1), "nothing revoked");
    assert!(fx.slug_db("alpha").exists(), "nothing destroyed");

    std::fs::remove_file(b.join(TOKENS_FILE)).unwrap();
    purge(&fx, "alpha").expect("control: repaired table lets the purge run");
    assert!(!accepted(&a, 1));
}

#[test]
fn test_unreadable_data_dir_stops_purge_and_register() {
    if crate::test_support::skip_if_root("test_unreadable_data_dir_stops_purge_and_register") {
        return;
    }
    let fx = Fixture::new();
    let a = other_dir(&fx, HASH_A);
    fx.registry().register("alpha").unwrap();
    chmod(&a, 0o000);
    let purged = purge(&fx, "alpha");
    let registered = fx.registry().register("beta");
    chmod(&a, 0o700);
    for err in [purged.unwrap_err(), registered.unwrap_err()] {
        assert!(err.to_string().contains(HASH_A), "{err}");
    }
    assert!(fx.slug_db("alpha").exists());
    assert!(!fx.slug_dir("beta").exists());
}

#[test]
fn test_purge_revoke_failure_reports_progress_and_keeps_data() {
    if crate::test_support::skip_if_root("test_purge_revoke_failure_reports_progress") {
        return;
    }
    let fx = Fixture::new();
    let (a, b) = (other_dir(&fx, HASH_A), other_dir(&fx, HASH_B));
    fx.registry().register("alpha").unwrap();
    write_table(&a, &[("one", tok(1), "read", &["alpha"], false)]);
    write_table(&b, &[("two", tok(2), "read", &["alpha"], false)]);
    chmod(&b, 0o500); // the lock file cannot be created

    let err = purge(&fx, "alpha").unwrap_err().to_string();
    chmod(&b, 0o700);

    assert!(err.contains(HASH_B), "{err}");
    assert!(err.contains("no project data was destroyed"), "{err}");
    assert!(err.contains("already revoked: one"), "{err}");
    assert!(err.contains("stanza is already removed"), "{err}");
    assert!(fx.registry().scan_registered().unwrap().is_empty());
    assert!(fx.slug_db("alpha").exists());

    purge(&fx, "alpha").expect("re-run completes");
    assert!(!accepted(&b, 2) && !fx.slug_dir("alpha").exists());
}

#[test]
fn test_revoke_reports_each_table_before_a_later_one_fails() {
    if crate::test_support::skip_if_root("test_revoke_reports_each_table") {
        return;
    }
    // #1131: the re-run cannot name the other slugs of a token already revoked.
    let fx = Fixture::new();
    let (a, b) = (other_dir(&fx, HASH_A), other_dir(&fx, HASH_B));
    let multi: &[&str] = &["alpha", "beta", "gamma"];
    write_table(&a, &[("multi", tok(1), "read", multi, false)]);
    write_table(&b, &[("solo", tok(2), "read", &["alpha"], false)]);
    let slug = ProjectSlug::try_from("alpha").unwrap();
    let tables = slug_tokens::find_active(&fx.base_dir, &fx.config_data_dir, &slug).unwrap();
    chmod(&b, 0o500);

    let mut lines = Vec::new();
    let result = slug_tokens::revoke_all(&tables, &slug, &mut |token| {
        lines.push(delete::revoked_line(token, &slug));
    });
    chmod(&b, 0o700);

    result.unwrap_err();
    assert_eq!(
        lines,
        ["revoked client token 'multi' (it also loses access to: beta, gamma)"]
    );
}

#[test]
fn test_purge_while_served_keeps_tokens() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let own = fx.config_data_dir.clone();
    write_table(&own, &[("one", tok(1), "admin", &["alpha"], false)]);
    let before = std::fs::read(own.join(TOKENS_FILE)).unwrap();
    let slug = ProjectSlug::try_from("alpha").unwrap();
    claim_for_process(&fx.base_dir, &[slug]).unwrap();

    purge(&fx, "alpha").unwrap_err();

    assert_eq!(std::fs::read(own.join(TOKENS_FILE)).unwrap(), before);
    assert!(accepted(&own, 1));
}

#[test]
fn test_purge_destroy_failure_after_revoke_can_be_rerun() {
    if crate::test_support::skip_if_root("test_purge_destroy_failure_after_revoke_can_be_rerun") {
        return;
    }
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let a = other_dir(&fx, HASH_A);
    write_table(&a, &[("one", tok(1), "read", &["alpha"], false)]);
    chmod(&fx.slug_dir("alpha"), 0o500);

    let err = purge(&fx, "alpha").unwrap_err().to_string();
    chmod(&fx.slug_dir("alpha"), 0o700);

    assert!(err.contains("tokens are revoked"), "{err}");
    assert!(err.contains("run the purge again"), "{err}");
    assert!(!accepted(&a, 1));
    purge(&fx, "alpha").expect("re-run completes");
    assert!(!fx.slug_dir("alpha").exists());
}

#[test]
fn test_purge_without_data_succeeds_only_when_it_revoked() {
    let fx = Fixture::new();
    let a = other_dir(&fx, HASH_A);
    write_table(&a, &[("one", tok(1), "read", &["alpha"], false)]);
    purge(&fx, "alpha").expect("leftover token revoked");
    assert!(!accepted(&a, 1));
    let err = purge(&fx, "alpha").unwrap_err().to_string();
    assert!(err.contains("no on-disk data to purge"), "{err}");
}

#[test]
fn test_fresh_register_refused_while_token_active() {
    let fx = Fixture::new();
    let a = other_dir(&fx, HASH_A);
    write_table(
        &a,
        &[
            ("one", tok(1), "read", &["alpha"], false),
            ("two", tok(2), "read", &["alpha"], false),
            ("gone", tok(3), "read", &["alpha"], true),
        ],
    );

    let err = fx.registry().register("alpha").unwrap_err().to_string();

    assert!(err.contains("still active: one, two\n"), "{err}");
    let command = "project delete alpha --purge --confirm alpha";
    assert!(err.contains(command), "{err}");
    assert!(!err.contains("WARNING"), "no directory to lose: {err}");
    assert!(!fx.slug_dir("alpha").exists(), "no directory created");
    assert!(
        !fx.config_data_dir.join("config.toml").exists(),
        "no stanza"
    );

    purge(&fx, "alpha").unwrap();
    fx.registry()
        .register("alpha")
        .expect("tombstones do not block");
}

#[test]
fn test_register_leftover_dir_without_db_refused_with_warning() {
    let fx = Fixture::new();
    let a = other_dir(&fx, HASH_A);
    write_table(&a, &[("one", tok(1), "read", &["alpha"], false)]);
    std::fs::create_dir_all(fx.slug_dir("alpha").join(PROJECT_VECTOR_DIR)).unwrap();

    let err = fx.registry().register("alpha").unwrap_err().to_string();

    assert!(err.contains("WARNING"), "{err}");
    assert!(err.contains(&fx.slug_dir("alpha").display().to_string()));
    assert!(!fx.slug_db("alpha").exists());
}

#[test]
fn test_fresh_register_corrupt_table_refused() {
    let fx = Fixture::new();
    std::fs::write(fx.config_data_dir.join(TOKENS_FILE), "{not json").unwrap();
    let err = fx.registry().register("alpha").unwrap_err().to_string();
    assert!(err.contains(TOKENS_FILE), "{err}");
    assert!(!fx.slug_dir("alpha").exists());
}

#[test]
fn test_delete_without_purge_keeps_tokens_across_reregister() {
    let fx = Fixture::new();
    fx.registry().register("alpha").unwrap();
    let own = fx.config_data_dir.clone();
    write_table(&own, &[("one", tok(1), "admin", &["alpha"], false)]);
    fx.registry().delete("alpha", false, None).unwrap();
    fx.registry().register("alpha").expect("re-attach");
    assert!(accepted(&own, 1));
}
