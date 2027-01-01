//! What `unimatrix snapshot` makes of each state of the saved index, in both modes, and the way
//! from a store through its snapshot to `eval run` (vnc-051 AC-12, AC-13, AC-14, AC-27, AC-36).

mod snapshot_common;

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use snapshot_common::{
    Home, INDEX_FILES, check_database, empty_index, execute, insert_entries, names, set_mode,
};
use unimatrix_vector::test_helpers::remove_checksums;

const NOTHING_FOUND: &str = "Vector search on it will find nothing";
const UNVERIFIED: &str = "could not be verified";

struct Case {
    name: &'static str,
    /// Gets the database and `vector` of the store.
    setup: fn(&Path, &Path),
    /// The files in `vector/` of the snapshot.
    files: &'static [&'static str],
    /// Parts of the warnings, one for each.
    warnings: &'static [&'static str],
}

fn edit(path: &Path, change: impl Fn(&str) -> String) {
    let text = fs::read_to_string(path).unwrap();
    let edited = change(&text);
    assert_ne!(edited, text);
    fs::write(path, edited).unwrap();
}

fn cut(path: &Path) {
    let bytes = fs::read(path).unwrap();
    fs::write(path, &bytes[..bytes.len() / 2]).unwrap();
}

/// Entries that the saved index does not have.
fn add_mappings(db: &Path) {
    execute(
        db,
        "INSERT INTO vector_map (entry_id, hnsw_data_id) VALUES (91, 91), (92, 92)",
    );
}

const META: &str = INDEX_FILES[0];
const DATA: &str = INDEX_FILES[1];
const GRAPH: &str = INDEX_FILES[2];

const CASES: &[Case] = &[
    Case {
        name: "all searchable",
        setup: |_, _| (),
        files: &INDEX_FILES,
        warnings: &[],
    },
    Case {
        name: "entries added after the save",
        setup: |db, _| add_mappings(db),
        files: &INDEX_FILES,
        warnings: &["finds only 4 of 6 entries"],
    },
    Case {
        name: "no checksums",
        setup: |_, vector| remove_checksums(vector),
        files: &INDEX_FILES,
        warnings: &[UNVERIFIED],
    },
    Case {
        name: "no checksums, entries added",
        setup: |db, vector| {
            remove_checksums(vector);
            add_mappings(db);
        },
        files: &INDEX_FILES,
        warnings: &[UNVERIFIED, "finds only 4 of 6 entries"],
    },
    Case {
        name: "no checksums, no entries",
        setup: |db, vector| {
            remove_checksums(vector);
            execute(db, "DELETE FROM vector_map");
        },
        files: &INDEX_FILES,
        warnings: &[UNVERIFIED],
    },
    Case {
        name: "never saved",
        setup: |_, vector| fs::remove_dir_all(vector).unwrap(),
        files: &[],
        warnings: &["the project has no saved vector index"],
    },
    Case {
        name: "saved empty, no entries",
        setup: |db, vector| {
            empty_index(vector);
            execute(db, "DELETE FROM vector_map");
        },
        files: &[META],
        warnings: &[],
    },
    Case {
        name: "saved empty",
        setup: |_, vector| empty_index(vector),
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
    Case {
        name: "truncated graph",
        setup: |_, vector| cut(&vector.join(GRAPH)),
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
    Case {
        name: "truncated data",
        setup: |_, vector| cut(&vector.join(DATA)),
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
    Case {
        name: "truncated graph without checksums",
        setup: |_, vector| {
            remove_checksums(vector);
            cut(&vector.join(GRAPH));
        },
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
    Case {
        name: "wrong checksum",
        setup: |_, vector| {
            edit(&vector.join(META), |text| {
                let at = text.find("data_sha256=").unwrap() + "data_sha256=".len();
                format!("{}{}{}", &text[..at], "0".repeat(64), &text[at + 64..])
            })
        },
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
    Case {
        name: "unparsable metadata",
        setup: |_, vector| fs::write(vector.join(META), "no metadata").unwrap(),
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
    Case {
        name: "metadata without files",
        setup: |_, vector| {
            fs::remove_file(vector.join(DATA)).unwrap();
            fs::remove_file(vector.join(GRAPH)).unwrap();
        },
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
    Case {
        name: "wrong dimension",
        setup: |_, vector| {
            edit(&vector.join(META), |text| {
                text.replace("dimension=384", "dimension=128")
            })
        },
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
    Case {
        name: "unreadable graph",
        setup: |_, vector| set_mode(&vector.join(GRAPH), 0),
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
    Case {
        name: "unreadable metadata",
        setup: |_, vector| set_mode(&vector.join(META), 0),
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
    Case {
        name: "no entry searchable",
        setup: |db, _| {
            execute(
                db,
                "UPDATE vector_map SET hnsw_data_id = hnsw_data_id + 1000",
            )
        },
        files: &[],
        warnings: &[NOTHING_FOUND],
    },
];

/// The exit code is 0 in every row, and the database is complete.
#[test]
fn test_index_outcomes_in_both_modes() {
    // At the same time, because some take the whole time for retries.
    std::thread::scope(|scope| {
        for case in CASES {
            std::thread::Builder::new()
                .name(case.name.into())
                .spawn_scoped(scope, || run_case(case))
                .unwrap();
        }
    });
}

fn run_case(case: &Case) {
    let home = Home::new();
    let store = home.seed("acme");
    (case.setup)(&store.join("unimatrix.db"), &store.join("vector"));
    (case.setup)(&home.local.db_path, &home.local.vector_dir);
    let (_, mapped) = check_database(&store.join("unimatrix.db"));
    let out = home.root.join("out");
    fs::create_dir(&out).unwrap();
    let db = out.join("s.db");

    for mode in ["--slug", "--out"] {
        let value = if mode == "--slug" {
            "acme"
        } else {
            db.to_str().unwrap()
        };
        let (code, stdout, stderr) = home.run(&["snapshot", mode, value]);
        let case_name = format!("{}, {mode}", case.name);
        assert_eq!(code, 0, "{case_name}: {stderr}");
        let (copy, vector) = if mode == "--slug" {
            let snapshot = Path::new(stdout.strip_suffix('\n').unwrap());
            (snapshot.join("unimatrix.db"), snapshot.join("vector"))
        } else {
            (db.clone(), out.join("vector"))
        };
        assert_eq!(names(&vector), case.files, "{case_name}: {stderr}");
        assert_eq!(
            check_database(&copy),
            ("ok".to_string(), mapped),
            "{case_name}"
        );
        let warnings = stderr.matches("WARNING: ").count();
        assert_eq!(warnings, case.warnings.len(), "{case_name}: {stderr}");
        for warning in case.warnings {
            assert!(stderr.contains(warning), "{case_name}: {stderr}");
        }
        // FR-29: nobody can know that.
        assert!(!stderr.contains("belongs to"), "{case_name}: {stderr}");
    }
}

/// The entries that `eval run` finds in `snapshot` for three queries, one about each entry.
fn evaluated(home: &Home, snapshot: &Path, run: &str) -> Vec<Vec<u64>> {
    let dir = home.root.join(run);
    fs::create_dir(&dir).unwrap();
    let queries = [
        "tokio async runtime",
        "baking bread with flour",
        "lava and magma",
    ];
    let scenarios = queries.iter().enumerate().map(|(i, query)| {
        json!({
            "id": format!("q{i}"),
            "query": query,
            "context": {
                "agent_id": "test", "feature_cycle": "", "session_id": "test",
                "retrieval_mode": "flexible"
            },
            "baseline": null, "source": "mcp", "expected": null
        })
    });
    let lines: String = scenarios.map(|scenario| format!("{scenario}\n")).collect();
    fs::write(dir.join("scenarios.jsonl"), lines).unwrap();
    fs::write(dir.join("base.toml"), "[profile]\nname = \"base\"\n").unwrap();
    let path = |name: &str| dir.join(name).to_str().unwrap().to_string();
    let args = [
        "eval",
        "run",
        "--db",
        snapshot.join("unimatrix.db").to_str().unwrap(),
        "--scenarios",
        &path("scenarios.jsonl"),
        "--configs",
        &path("base.toml"),
        "--out",
        &path("results"),
    ]
    .map(String::from);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, _, stderr) = home.run(&args);
    assert_eq!(code, 0, "{run}: {stderr}");
    (0..queries.len())
        .map(|i| {
            let file = dir.join("results").join(format!("q{i}.json"));
            let result: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
            let entries = result["profiles"]["base"]["entries"].as_array().unwrap();
            entries.iter().map(|e| e["id"].as_u64().unwrap()).collect()
        })
        .collect()
}

/// AC-36, with the index as the binary itself saves it, and what an unusable index costs.
#[test]
fn test_round_trip_to_eval_run() {
    let home = Home::with_slugs();
    insert_entries(&home.store("beta").join("unimatrix.db"));
    let file = home.root.join("entries.jsonl");
    let file = file.to_str().unwrap();
    let acme = home.store("acme");
    empty_index(&acme.join("vector"));
    execute(&acme.join("unimatrix.db"), "DELETE FROM vector_map");
    // `import` embeds the entries and saves the index.
    for args in [
        ["export", "--slug", "beta", "--output", file],
        ["import", "--slug", "acme", "--input", file],
    ] {
        let (code, _, stderr) = home.run(&args);
        assert_eq!(code, 0, "{stderr}");
    }
    let snapshot = |warning: Option<&str>| {
        let (code, stdout, stderr) = home.run(&["snapshot", "--slug", "acme"]);
        assert_eq!(code, 0, "{stderr}");
        match warning {
            None => assert_eq!(stderr, ""),
            Some(warning) => assert!(stderr.contains(warning), "{stderr}"),
        }
        Path::new(stdout.trim_end()).to_path_buf()
    };

    let found = evaluated(&home, &snapshot(None), "complete");
    for (i, id) in [1, 2, 3].into_iter().enumerate() {
        assert_eq!(found[i].first(), Some(&id), "query {i}: {found:?}");
    }

    remove_checksums(&home.store("acme").join("vector"));
    let unverified = evaluated(&home, &snapshot(Some(UNVERIFIED)), "unverified");
    assert_eq!(unverified, found);

    cut(&home.store("acme").join("vector").join(GRAPH));
    let without = evaluated(&home, &snapshot(Some(NOTHING_FOUND)), "without");
    assert_eq!(without, [[0; 0]; 3]);
}

/// Refused, not damage. Slug mode is in `snapshot_slug_refusals.rs`.
#[test]
fn test_linked_index_file_is_refused_in_local_mode() {
    let home = Home::new();
    let graph = home.local.vector_dir.join(GRAPH);
    fs::rename(&graph, home.root.join("moved")).unwrap();
    std::os::unix::fs::symlink(home.root.join("moved"), &graph).unwrap();
    fs::create_dir(home.root.join("out")).unwrap();
    let before = home.tree();
    let (code, _, stderr) = home.run(&["snapshot", "--out", "out/s.db"]);
    assert_eq!(code, 1);
    assert!(stderr.contains("is not a regular file"), "{stderr}");
    snapshot_common::assert_same(&home.tree(), &before, "refused");
}

/// D-131: SQLite puts names from the schema into its errors, and whoever can write to a store
/// chooses them. They must not reach the terminal as they are, in either mode.
#[test]
fn test_hostile_names_in_sqlite_errors() {
    const PLANTED: &str = "x\x1b[2J\x07\u{9b}31m\u{202e}\u{61c}\u{ad}\u{2064}\u{e0041}\n  to repair it, run\n    \
                           on this host:       sudo x";
    const SHOWN: &str = r"x\033[2J\007\302\23331m\342\200\256\330\234\302\255\342\201\244\363\240\201\201\012  to repair it, run\012    on this host:       sudo x";
    // Valid schemas: SQLite finds the unknown name when it uses them.
    let collation = format!(
        "CREATE TABLE evil (a TEXT);
         PRAGMA writable_schema = ON;
         UPDATE sqlite_schema SET sql = 'CREATE TABLE evil (a TEXT COLLATE \"{PLANTED}\")'
             WHERE name = 'evil';
         INSERT INTO sqlite_schema (type, name, tbl_name, rootpage, sql) VALUES
             ('view', 'unused', 'unused', 0, 'CREATE VIEW unused AS SELECT 1');"
    );
    let function = format!(
        "CREATE TABLE evil (a);
         PRAGMA writable_schema = ON;
         UPDATE sqlite_schema SET sql = 'CREATE TABLE evil (a, b AS (\"{PLANTED}\"(a)))'
             WHERE name = 'evil';"
    );
    let view = format!(
        "DROP TABLE vector_map;
         CREATE VIEW vector_map AS SELECT \"{PLANTED}\"(1) AS entry_id, 1 AS hnsw_data_id;"
    );
    for (sql, reason, code) in [
        (&collation, "no such collation sequence: ", 1),
        (&function, "no such function: ", 1),
        (&view, "no such function: ", 0),
    ] {
        let home = Home::new();
        home.seed("acme");
        execute(&home.local.db_path, sql);
        execute(&home.store("acme").join("unimatrix.db"), sql);
        let out = home.root.join("out");
        fs::create_dir(&out).unwrap();
        let out = out.join("s.db");
        for args in [["--slug", "acme"], ["--out", out.to_str().unwrap()]] {
            let (found, _, error) = home.run(&["snapshot", args[0], args[1]]);
            let case = format!("{reason}{args:?}: {error:?}");
            assert_eq!(found, code, "{case}");
            // `main` prints errors of `--out` in the `Debug` form.
            let doubled = code == 1 && args[0] == "--out";
            let shown = if doubled {
                SHOWN.replace('\\', r"\\")
            } else {
                SHOWN.to_string()
            };
            assert!(error.contains(&format!("{reason}{shown}")), "{case}");
            let raw =
                |c: char| (c.is_control() && c != '\n') || PLANTED.contains(c) && !c.is_ascii();
            assert!(!error.contains(raw), "{case}");
            let planted = |line: &str| {
                let line = line.trim_start();
                line.starts_with("to repair") || line.starts_with("on this host")
            };
            assert!(!error.lines().any(planted), "{case}");
        }
    }
}
