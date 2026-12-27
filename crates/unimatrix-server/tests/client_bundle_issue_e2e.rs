//! #1088 — default `client-bundle` and `rotate-host-token` through the built
//! binary: every bundle carries its own slug-bound token, never the host token.
//!
//! Synthetic 64-hex host token only (lesson #4792).

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use sha2::{Digest, Sha256};
use tempfile::TempDir;

use unimatrix_server::client_bundle::{Bundle, decode_bundle};
use unimatrix_server::http::load_or_generate_cert;

const HOST_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const PUBLIC_URL: &str = "https://cloud.example:8443";

/// A provisioned, git-rooted project with `alpha` + `beta` registered.
struct Env {
    _tmp: TempDir,
    home: PathBuf,
    project: PathBuf,
    data_dir: PathBuf,
}

impl Env {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().to_path_buf();
        let project = home.join("proj");
        fs::create_dir_all(project.join(".git")).unwrap();
        let canonical = project.canonicalize().unwrap();
        let digest = Sha256::digest(canonical.to_string_lossy().as_bytes());
        let data_dir = home.join(".unimatrix").join(&format!("{digest:x}")[..16]);
        fs::create_dir_all(&data_dir).unwrap();
        fs::write(data_dir.join("token"), HOST_TOKEN).unwrap();
        load_or_generate_cert(&data_dir, &["localhost".to_string()]).unwrap();
        fs::write(
            data_dir.join("config.toml"),
            "[[projects]]\nslug = \"alpha\"\n\n[[projects]]\nslug = \"beta\"\n",
        )
        .unwrap();
        Env {
            _tmp: tmp,
            home,
            project,
            data_dir,
        }
    }

    fn cmd(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_unimatrix"));
        c.arg("--project-dir")
            .arg(&self.project)
            .args(args)
            .env("HOME", &self.home)
            .env("UNIMATRIX_PUBLIC_URL", PUBLIC_URL)
            .env_remove("UNIMATRIX_CONFIG")
            .env_remove("UNIMATRIX_LEGACY_TOKEN_ENABLED")
            .env_remove("RUST_LOG");
        c
    }

    /// Run under umask 0000, as `docker exec` can; the command must succeed.
    fn run_umask_0000(&self, args: &[&str]) -> String {
        self.run_with_umask("0000", args)
    }

    fn run_with_umask(&self, umask: &str, args: &[&str]) -> String {
        let cmd = self.cmd(args);
        let mut sh = Command::new("sh");
        sh.args(["-c", "umask \"$0\"; exec \"$@\"", umask])
            .arg(cmd.get_program())
            .args(cmd.get_args());
        for (key, value) in cmd.get_envs() {
            match value {
                Some(v) => sh.env(key, v),
                None => sh.env_remove(key),
            };
        }
        sh.env("UNIMATRIX_MODEL_CACHE", self.home.join("shared/models"));
        let o = sh.output().expect("spawn sh");
        assert!(o.status.success(), "{}", stderr(&o));
        stderr(&o)
    }

    fn bundle(&self, args: &[&str]) -> Output {
        let mut all = vec!["client-bundle"];
        all.extend_from_slice(args);
        self.cmd(&all).output().expect("spawn unimatrix")
    }

    fn tokens(&self) -> PathBuf {
        self.data_dir.join("tokens.json")
    }

    fn records(&self) -> Vec<serde_json::Value> {
        let v: serde_json::Value =
            serde_json::from_slice(&fs::read(self.tokens()).unwrap()).unwrap();
        v["tokens"].as_array().unwrap().clone()
    }
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn decoded(o: &Output) -> Bundle {
    assert!(o.status.success(), "{}", stderr(o));
    let stdout = String::from_utf8(o.stdout.clone()).unwrap();
    let blob = stdout.strip_suffix('\n').expect("one line");
    assert!(!blob.contains('\n'), "stdout is the blob only");
    decode_bundle(blob).expect("decode")
}

fn assert_refused(env: &Env, o: &Output, needle: &str) {
    assert_eq!(o.status.code(), Some(1), "{}", stderr(o));
    assert!(o.stdout.is_empty(), "no output on refusal");
    assert!(stderr(o).contains(needle), "{}", stderr(o));
    assert!(!env.tokens().exists(), "no token issued");
}

#[test]
fn default_bundles_are_slug_bound_and_distinct() {
    let env = Env::new();
    let a = decoded(&env.bundle(&["alpha", "--label", "laptop-alpha"]));
    let b = decoded(&env.bundle(&["beta", "--label", "laptop-beta"]));
    assert_ne!(a.token, b.token);
    assert_ne!(a.token, HOST_TOKEN);
    assert_ne!(b.token, HOST_TOKEN);
    let recs = env.records();
    for (rec, slug, bundle) in [(&recs[0], "alpha", &a), (&recs[1], "beta", &b)] {
        assert_eq!(rec["allowed_slugs"], serde_json::json!([slug]));
        assert_eq!(rec["mode"], "admin");
        assert_eq!(rec["label"], format!("laptop-{slug}"));
        let hash = hex::encode(Sha256::digest(hex::decode(&bundle.token).unwrap()));
        assert_eq!(rec["sha256"], hash);
        assert_eq!(bundle.mcp_url, format!("{PUBLIC_URL}/v1/{slug}"));
    }
}

#[test]
fn default_stderr_names_label_and_revoke_command() {
    let env = Env::new();
    let o = env.bundle(&["alpha"]);
    let token = decoded(&o).token;
    let err = stderr(&o);
    assert!(err.starts_with(
        "unimatrix connection bundle (paste into: unimatrix init --bundle <bundle>)\n"
    ));
    assert!(!err.contains(&token) && !err.contains(HOST_TOKEN));
    let label = env.records()[0]["label"].as_str().unwrap().to_string();
    let hex8 = label.strip_prefix("client-").expect("generated label");
    assert!(hex8.len() == 8 && hex8.bytes().all(|c| c.is_ascii_hexdigit()));
    for line in [
        format!("  label       : {label}\n"),
        "  mode        : admin\n".to_string(),
        "  slug        : alpha\n".to_string(),
        format!(
            "  revoke      : unimatrix --project-dir {} client-bundle alpha --revoke {label}\n",
            env.project.display()
        ),
    ] {
        assert!(err.contains(&line), "missing {line:?} in {err}");
    }
    assert!(env.bundle(&["alpha", "--revoke", &label]).status.success());
    assert!(env.records()[0]["revoked_at"].is_u64());
}

#[test]
fn unset_public_url_warning_says_how_to_revoke() {
    let env = Env::new();
    let o = env
        .cmd(&["client-bundle", "alpha", "--label", "x-alpha"])
        .env_remove("UNIMATRIX_PUBLIC_URL")
        .output()
        .unwrap();
    let err = stderr(&o);
    let warning = err.lines().find(|l| l.contains("WARNING")).expect("warns");
    assert!(warning.contains("--revoke x-alpha"), "{warning}");
}

#[test]
fn unregistered_slug_issues_nothing() {
    let env = Env::new();
    let o = env.bundle(&["gamma"]);
    assert_refused(&env, &o, "not registered");
    assert!(stderr(&o).contains("--project-dir"));
}

#[test]
fn config_load_error_is_reported_as_itself() {
    let env = Env::new();
    fs::write(env.data_dir.join("config.toml"), "[[projects\n").unwrap();
    let o = env.bundle(&["alpha"]);
    assert_refused(&env, &o, "cannot load the server config");
    assert!(!stderr(&o).contains("not registered"));
}

/// The server also routes slugs declared through `UNIMATRIX_CONFIG`.
#[test]
fn slug_declared_only_in_unimatrix_config_works() {
    let env = Env::new();
    let extra = env.home.join("extra.toml");
    fs::write(&extra, "[[projects]]\nslug = \"delta\"\n").unwrap();
    fs::remove_file(env.data_dir.join("config.toml")).unwrap();
    assert_refused(&env, &env.bundle(&["delta"]), "not registered");
    let o = env
        .cmd(&["client-bundle", "delta"])
        .env("UNIMATRIX_CONFIG", &extra)
        .output()
        .unwrap();
    assert_eq!(decoded(&o).mcp_url, format!("{PUBLIC_URL}/v1/delta"));
}

fn listing(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    v.sort();
    v
}

/// #1112: the directory a mistyped root run left behind blocked `register` and
/// `delete --purge` for every slug.
#[test]
fn wrong_project_dir_creates_nothing() {
    let env = Env::new();
    let extra = env.home.join("extra.toml");
    fs::write(&extra, "[[projects]]\nslug = \"delta\"\n").unwrap();
    let wrong = env.home.join("wrong");
    fs::create_dir(&wrong).unwrap();
    let base = env.home.join(".unimatrix");
    let before = listing(&base);
    for args in [
        &["rotate-host-token"][..],
        &["client-bundle", "delta", "--trust", "ca"],
        &["client-bundle", "delta", "--list"],
        &["client-bundle", "delta", "--revoke", "x"],
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_unimatrix"))
            .arg("--project-dir")
            .arg(&wrong)
            .args(args)
            .env("HOME", &env.home)
            .env("UNIMATRIX_CONFIG", &extra)
            .output()
            .unwrap();
        assert_refused(&env, &o, "--project-dir");
        assert_eq!(listing(&base), before, "{args:?}");
    }
}

/// The credential commands still correct the modes of an existing data directory.
#[test]
fn credential_commands_tighten_the_data_directory() {
    let env = Env::new();
    for args in [&["rotate-host-token"][..], &["client-bundle", "alpha"]] {
        fs::set_permissions(&env.data_dir, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(env.cmd(args).output().unwrap().status.success());
        let mode = fs::metadata(&env.data_dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "{args:?}");
    }
}

/// The write end of a pipe nobody reads.
fn closed_pipe() -> Stdio {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    writer.into()
}

/// #1112: the token is saved before the bundle is written.
#[test]
fn closed_stdout_reports_the_issued_token_and_its_revoke_command() {
    let env = Env::new();
    let o = env
        .cmd(&["client-bundle", "alpha", "--label", "lost"])
        .stdout(closed_pipe())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(err.contains("token 'lost' was issued but"), "{err}");
    assert!(err.contains("client-bundle alpha --revoke lost"), "{err}");
    assert!(!err.to_lowercase().contains("panic"), "{err}");
    assert!(env.records()[0]["revoked_at"].is_null());
}

#[test]
fn closed_stderr_does_not_fail_a_delivered_bundle() {
    let env = Env::new();
    let o = env
        .cmd(&["client-bundle", "alpha"])
        .stdout(Stdio::piped())
        .stderr(closed_pipe())
        .output()
        .unwrap();
    assert_eq!(decoded(&o).mcp_url, format!("{PUBLIC_URL}/v1/alpha"));
}

/// Issue, revoke and rotate; all must succeed.
fn run_every_credential_command(env: &Env, label: &str) {
    for args in [
        &["client-bundle", "alpha", "--label", label][..],
        &["client-bundle", "alpha", "--revoke", label],
        &["rotate-host-token"],
    ] {
        let o = env.cmd(args).output().unwrap();
        assert!(o.status.success(), "{args:?}: {}", stderr(&o));
    }
}

/// #1117: 0.12.x left a `tokens.lock` the server's user could not open. Whatever is
/// there now is ignored.
#[test]
fn leftover_tokens_lock_is_ignored_and_none_is_created() {
    let env = Env::new();
    let lock = env.data_dir.join("tokens.lock");
    run_every_credential_command(&env, "none");
    assert!(fs::symlink_metadata(&lock).is_err(), "no lock file created");

    let target = env.home.join("link-target");
    let mkfifo = || {
        let status = Command::new("mkfifo").arg(&lock).status().unwrap();
        assert!(status.success());
    };
    let unreadable = || {
        fs::write(&lock, "").unwrap();
        fs::set_permissions(&lock, fs::Permissions::from_mode(0o000)).unwrap();
    };
    let cases: [(&str, &dyn Fn()); 4] = [
        ("directory", &|| fs::create_dir(&lock).unwrap()),
        ("fifo", &mkfifo),
        ("dangling-link", &|| symlink(&target, &lock).unwrap()),
        ("unreadable", &unreadable),
    ];
    let state = || {
        let m = fs::symlink_metadata(&lock).unwrap();
        (m.ino(), m.mode(), m.uid(), m.ctime(), m.ctime_nsec())
    };
    for (name, create) in cases {
        create();
        let before = state();
        run_every_credential_command(&env, name);
        assert_eq!(state(), before, "{name}");
        match name {
            "directory" => fs::remove_dir(&lock).unwrap(),
            _ => fs::remove_file(&lock).unwrap(),
        }
    }
    assert!(!target.exists(), "the link was not followed");
}

/// #1117, D-003: there is no command to edit a config, so it stays editable by hand.
#[test]
fn credential_commands_leave_hand_edited_configs_alone() {
    let env = Env::new();
    let base = env.home.join(".unimatrix");
    let slug_dir = base.join("alpha");
    fs::create_dir(&slug_dir).unwrap();
    fs::write(slug_dir.join("config.toml"), "").unwrap();
    let config = env.data_dir.join("config.toml");
    for (path, mode) in [
        (&env.data_dir, 0o700),
        (&slug_dir, 0o755),
        (&config, 0o644),
        (&slug_dir.join("config.toml"), 0o644),
    ] {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }
    let state = || {
        [&env.data_dir, &slug_dir].map(|dir| {
            [dir.clone(), dir.join("config.toml")].map(|path| {
                let m = fs::metadata(path).unwrap();
                (m.mode(), m.uid(), m.gid())
            })
        })
    };
    let before = state();
    run_every_credential_command(&env, "laptop");
    assert_eq!(state(), before);

    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("\n[[projects]]\nslug = \"gamma\"\n");
    fs::write(&config, text).unwrap();
    let o = env.bundle(&["gamma"]);
    assert_eq!(decoded(&o).mcp_url, format!("{PUBLIC_URL}/v1/gamma"));
}

fn token_file(env: &Env) -> String {
    fs::read_to_string(env.data_dir.join("token")).unwrap()
}

#[test]
fn rotate_host_token_replaces_file_and_prints_no_value() {
    let env = Env::new();
    decoded(&env.bundle(&["alpha"]));
    let scoped = fs::read(env.tokens()).unwrap();
    let o = env.cmd(&["rotate-host-token"]).output().unwrap();
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(o.stdout.is_empty());
    let new = token_file(&env);
    assert_ne!(new, HOST_TOKEN);
    assert_eq!(hex::decode(&new).unwrap().len(), 32);
    let err = stderr(&o);
    let path = env.data_dir.join("token");
    assert!(err.contains(&path.display().to_string()), "{err}");
    assert!(!err.contains(&new) && !err.contains(HOST_TOKEN));
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read(env.tokens()).unwrap(), scoped, "scoped untouched");
}

#[test]
fn rotate_host_token_recovers_malformed_and_fails_when_missing() {
    let env = Env::new();
    let path: &Path = &env.data_dir.join("token");
    fs::write(path, "garbage").unwrap();
    assert!(env.cmd(&["rotate-host-token"]).status().unwrap().success());
    assert_eq!(token_file(&env).len(), 64);
    fs::remove_file(path).unwrap();
    let o = env.cmd(&["rotate-host-token"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty() && stderr(&o).contains("--project-dir"));
    assert!(!path.exists(), "a wrong directory is not provisioned");
}

/// A symlink loop stands in for a permission error: its stat also fails with
/// something other than "not found", and it does so for root too (#1112).
#[test]
fn inaccessible_data_directory_is_not_reported_as_missing() {
    let env = Env::new();
    let base = env.home.join(".unimatrix");
    fs::remove_dir_all(&base).unwrap();
    symlink(&base, &base).unwrap();
    for args in [
        &["client-bundle", "alpha"][..],
        &["client-bundle", "alpha", "--list"],
        &["client-bundle", "alpha", "--revoke", "x"],
    ] {
        let o = env.cmd(args).output().unwrap();
        assert_eq!(o.status.code(), Some(1), "{args:?}");
        assert!(o.stdout.is_empty(), "{args:?}");
        let err = stderr(&o);
        assert!(err.contains("cannot access the data directory"), "{err}");
        assert!(err.contains(&env.data_dir.display().to_string()), "{err}");
        assert!(!err.contains("no data directory"), "{err}");
    }
    assert_eq!(fs::read_link(&base).unwrap(), base, "nothing was created");
}

/// #1113: `docker exec` can run with umask 0000. The server refuses a
/// world-writable config and then starts without HTTP.
#[test]
fn first_command_under_umask_0000_creates_no_writable_directory() {
    let env = Env::new();
    fs::remove_dir_all(env.home.join(".unimatrix")).unwrap();
    env.run_umask_0000(&["project", "register", "gamma"]);
    let base = env.home.join(".unimatrix");
    assert!(base.join("gamma/vector").is_dir());
    assert!(env.data_dir.join("vector").is_dir());
    assert_not_writable_by_others(&base);
}

#[test]
fn register_and_delete_under_umask_0000_write_configs_only_the_owner_can_edit() {
    let env = Env::new();
    let assert_owner_edits = |path: PathBuf| {
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o644, "{}", path.display());
    };
    env.run_umask_0000(&["project", "register", "gamma"]);
    assert_owner_edits(env.data_dir.join("config.toml"));
    assert_owner_edits(env.home.join(".unimatrix/gamma/config.toml"));
    // A writable directory would let others replace the files in it.
    assert_not_writable_by_others(&env.home.join(".unimatrix"));
    env.run_umask_0000(&["project", "delete", "gamma"]);
    assert_owner_edits(env.data_dir.join("config.toml"));
    decoded(&env.bundle(&["alpha"]));
}

/// A stricter umask of the caller is kept.
#[test]
fn register_keeps_a_stricter_umask() {
    let env = Env::new();
    env.run_with_umask("0077", &["project", "register", "gamma"]);
    let db = env.home.join(".unimatrix/gamma/unimatrix.db");
    let mode = fs::metadata(db).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

fn assert_not_writable_by_others(path: &Path) {
    let meta = fs::symlink_metadata(path).unwrap();
    if meta.is_symlink() {
        return;
    }
    let mode = meta.permissions().mode();
    assert_eq!(mode & 0o022, 0, "{} is {mode:o}", path.display());
    if meta.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            assert_not_writable_by_others(&entry.unwrap().path());
        }
    }
}

/// #1113: anyone who can write to a model cache can swap the model the server
/// loads. The hub cache is filled in advance, so nothing is downloaded.
#[test]
fn model_download_under_umask_0000_leaves_no_writable_cache() {
    let env = Env::new();
    let hub = env.home.join(".cache/huggingface/hub");
    let repo = hub.join("models--sentence-transformers--all-MiniLM-L6-v2");
    let snapshot = repo.join("snapshots/c0ffee");
    fs::create_dir_all(repo.join("refs")).unwrap();
    fs::create_dir_all(snapshot.join("onnx")).unwrap();
    fs::write(repo.join("refs/main"), "c0ffee").unwrap();
    fs::write(snapshot.join("onnx/model.onnx"), "onnx").unwrap();
    fs::write(snapshot.join("tokenizer.json"), "{}").unwrap();
    for (path, mode) in [
        (hub.clone(), 0o777),
        (repo.clone(), 0o777),
        (snapshot.clone(), 0o777),
        (snapshot.join("onnx/model.onnx"), 0o666),
    ] {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    let log = env.run_umask_0000(&["model-download"]);
    assert!(log.contains("writable by other users"), "{log}");

    let model = "shared/models/sentence-transformers_all-MiniLM-L6-v2/model.onnx";
    let model = env.home.join(model);
    assert_eq!(fs::read_to_string(&model).unwrap(), "onnx");
    assert_not_writable_by_others(&env.home.join("shared"));
    assert_not_writable_by_others(&hub);
    let mode = fs::metadata(&repo).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o700, "hub files are written with the umask");
}
