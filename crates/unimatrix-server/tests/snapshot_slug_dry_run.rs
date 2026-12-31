//! The output of `unimatrix snapshot --slug --dry-run`, and that neither form changes a store
//! (vnc-051), through the built binary.

mod snapshot_common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use snapshot_common::{
    Home, Outcome, archive_with, assert_checks, assert_same, assert_succeeds, execute, mode,
    refused_alike, set_basename, set_mode, tree, without_times,
};

fn dry_run(home: &Home) -> Outcome {
    let before = home.tree();
    let outcome = home.run(&["snapshot", "--slug", "acme", "--dry-run"]);
    assert_same(&home.tree(), &before, "dry run");
    outcome
}

/// AC-31, AC-32 and AC-35, with the archive absent and present.
#[test]
fn test_dry_run_output() {
    let home = Home::with_slugs();
    let shown = |path: &Path| path.display().to_string();
    for existing in [false, true] {
        if existing {
            archive_with(&home, 0o700, None);
        }
        let (code, plan, error) = dry_run(&home);
        assert_eq!((code, error.as_str()), (0, ""), "{plan}");
        let plan = without_times(&plan);
        let archive = shown(&home.archive);
        let create_archive = if existing {
            String::new()
        } else {
            format!("  create {archive} (0700)\n")
        };
        let expected = format!(
            "Dry run: nothing was written.\n  \
             source store:  {}\n  \
             archive:       {archive}\n  \
             snapshot:      {archive}/acme/<time>  (a real run uses its own timestamp)\n\
             Actions:\n\
             {create_archive}  create {archive}/acme (0700)\n  \
             copy the saved index to vector/\n  \
             copy the database to unimatrix.db (0600)\n  \
             rename <time>.partial to <time>\n\
             Checks:\n  \
             ok       slug and store\n  \
             ok       caller is the server's user\n  \
             ok       vector directory\n  \
             ok       index files are regular files\n  \
             ok       store protection\n  \
             ok       archive permissions\n  \
             ok       free space\n\
             Not checked: whether the database can be opened, whether the index is complete,\n\
             whether the target is writable.\n",
            shown(&home.store("acme"))
        );
        assert_eq!(plan, expected);
    }
    // The control: a real run does open the database, which creates these (D-025).
    let sidecar = home.store("acme").join("unimatrix.db-shm");
    assert!(!sidecar.exists());
    assert_succeeds(&home, "acme");
    assert!(sidecar.exists());
}

/// Damage is found by the real run only: it is no refusal.
#[test]
fn test_dry_run_not_checked() {
    let home = Home::with_slugs();
    let store = home.store("acme");
    fs::write(store.join("vector/unimatrix.hnsw.graph"), "cut").unwrap();
    fs::write(store.join("unimatrix.db"), vec![b'x'; 8192]).unwrap();
    let (code, plan, error) = dry_run(&home);
    assert_eq!((code, error.as_str()), (0, ""), "{plan}");
    let (code, _, error) = home.run(&["snapshot", "--slug", "acme"]);
    assert_eq!(code, 1, "{error}");
    assert!(error.contains(store.to_str().unwrap()), "{error}");
    assert!(error.contains(".partial' was removed"), "{error}");
    assert!(!home.archive.exists());
}

/// The first one, in the order of ADR-006, is the error.
#[test]
fn test_dry_run_prints_all_refusals() {
    let home = Home::with_slugs();
    set_basename(&home, "unimatrix", "../x");
    symlink(&home.archive, home.store("linked")).unwrap();
    archive_with(&home, 0o500, None);
    let (plan, error) = refused_alike(&home, &["snapshot", "--slug", "acme"]);
    let expected = ["ok", "ok", "ok", "refused", "refused", "refused", "ok"];
    assert_checks(&plan, expected);
    assert!(error.contains("outside the index directory"), "{error}");
    for later in ["/linked'", "cannot write to"] {
        assert!(plan.contains(later) && !error.contains(later), "{error}");
    }
}

#[test]
fn test_dry_run_not_determined() {
    const NOT: &str = "not determined";
    let home = Home::with_slugs();
    for slug in ["v1", "gamma"] {
        let (plan, _) = refused_alike(&home, &["snapshot", "--slug", slug]);
        assert_checks(&plan, ["refused", NOT, NOT, NOT, NOT, NOT, NOT]);
        for line in ["source store:  ", "archive:       ", "snapshot:      "] {
            assert!(plan.contains(&format!("  {line}{NOT}")), "{plan}");
        }
        assert!(!plan.contains("Actions"), "{plan}");
    }
    // The caller check needs only the store base.
    set_mode(&home.store("acme"), 0);
    let (plan, _) = refused_alike(&home, &["snapshot", "--slug", "acme"]);
    assert_checks(&plan, ["refused", "ok", NOT, NOT, NOT, NOT, NOT]);
    set_mode(&home.store("acme"), 0o700);
    // D-093: nothing below `archive` can be looked at.
    archive_with(&home, 0o600, Some(0o700));
    let (plan, _) = refused_alike(&home, &["snapshot", "--slug", "acme"]);
    assert_checks(&plan, ["ok", "ok", "ok", "ok", NOT, "refused", NOT]);
}

/// D-087: a plain file in place of `vector` is damage, not a missing index and not a refusal.
#[test]
fn test_vector_as_plain_file() {
    let home = Home::with_slugs();
    let vector = home.store("acme").join("vector");
    fs::remove_dir_all(&vector).unwrap();
    fs::write(&vector, "file").unwrap();
    let (code, plan, error) = dry_run(&home);
    assert_eq!((code, error.as_str()), (0, ""), "{plan}");
    assert_checks(&plan, ["ok"; 7]);

    let (code, stdout, error) = home.run(&["snapshot", "--slug", "acme"]);
    assert_eq!(code, 0, "{error}");
    let snapshot = Path::new(stdout.trim_end());
    assert!(
        error.contains("the snapshot has no vector index"),
        "{error}"
    );
    assert_eq!(snapshot_common::names(&snapshot.join("vector")), [""; 0]);
    let database = snapshot_common::check_database(&snapshot.join("unimatrix.db"));
    assert_eq!(database, ("ok".to_string(), 4));
    assert_eq!(fs::read(&vector).unwrap(), b"file");
}

/// AC-11 and R-04: also stores with unusual modes and an older schema version.
#[test]
fn test_stores_are_unchanged() {
    let home = Home::with_slugs();
    let store = home.store("acme");
    let db = store.join("unimatrix.db");
    let version = "SELECT CAST(value AS TEXT) FROM counters WHERE name = 'schema_version'";
    execute(
        &db,
        "UPDATE counters SET value = 7 WHERE name = 'schema_version'",
    );
    set_mode(&store, 0o2750);
    set_mode(&db, 0o640);
    set_mode(&store.join("vector"), 0o711);
    let stores = || {
        let mut stores = tree(&home.base);
        stores.retain(|(path, ..)| {
            let name = path.file_name().unwrap().to_str().unwrap();
            !(path.starts_with(&store) && (name.ends_with("-wal") || name.ends_with("-shm")))
        });
        stores
    };
    let before = stores();

    let (code, stdout, error) = home.run(&["snapshot", "--slug", "acme"]);
    assert_eq!(code, 0, "{error}");
    let copy = Path::new(stdout.trim_end()).join("unimatrix.db");
    assert!(stores() == before, "after success");
    assert_eq!(snapshot_common::query(&copy, version), "7");
    assert_eq!(snapshot_common::query(&db, version), "7");

    let limit = "trap '' XFSZ; ulimit -f 64";
    let (code, _, error) = home.run_after(limit, &home.root, &["snapshot", "--slug", "acme"]);
    assert_eq!(code, 1, "{error}");
    assert!(error.contains("VACUUM INTO"), "{error}");
    assert!(stores() == before, "after a failure");

    set_mode(&home.archive, 0o777);
    let (code, ..) = home.run(&["snapshot", "--slug", "acme"]);
    assert_eq!((code, mode(&home.archive)), (1, 0o777));
    assert!(stores() == before, "after a refusal");
    assert!(!home.local.data_dir.exists());
}
