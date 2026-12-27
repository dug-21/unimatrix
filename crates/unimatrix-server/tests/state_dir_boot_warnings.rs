//! #1154: whichever process corrects a directory that others could write to has to
//! say so. The correction happens once, mostly before the log is set up.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use tempfile::TempDir;
use unimatrix_engine::project::{ProjectPaths, ensure_data_directory};

/// Stops a server after the directories are set up, so none is left running.
const STOP_BOOT: (&str, &str) = ("UNIMATRIX_LEGACY_TOKEN_ENABLED", "stop-here");

struct Env {
    _tmp: TempDir,
    home: PathBuf,
    paths: ProjectPaths,
}

impl Env {
    /// Every state directory exists and is 0777.
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        let home = tmp.path().to_path_buf();
        let project = home.join("p");
        fs::create_dir(&project).unwrap();
        let base = home.join(".unimatrix");
        let paths = ensure_data_directory(Some(&project), Some(&base)).unwrap();
        let env = Env {
            _tmp: tmp,
            home,
            paths,
        };
        for dir in env.dirs() {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o777)).unwrap();
        }
        env
    }

    fn dirs(&self) -> [&Path; 3] {
        let data_dir = self.paths.data_dir.as_path();
        [data_dir.parent().unwrap(), data_dir, &self.paths.vector_dir]
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_unimatrix"))
            .arg("--project-dir")
            .arg(&self.paths.project_root)
            .args(args)
            .env("HOME", &self.home)
            .env(STOP_BOOT.0, STOP_BOOT.1)
            .env_remove("UNIMATRIX_CONFIG")
            .env_remove("RUST_LOG")
            .stdin(Stdio::null())
            .output()
            .expect("spawn unimatrix")
    }

    /// One warning for each directory, and all of them corrected.
    fn assert_reported(&self, text: &str) {
        for (dir, mode) in self.dirs().into_iter().zip([0o755, 0o700, 0o755]) {
            let line = format!(
                "WARNING: removed group and other write access from {};",
                dir.display()
            );
            assert_eq!(text.matches(&line).count(), 1, "{line}\n{text}");
            let now = fs::metadata(dir).unwrap().permissions().mode() & 0o777;
            assert_eq!(now, mode, "{}", dir.display());
        }
    }
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn server_in_the_foreground_or_on_stdio_warns_on_stderr() {
    for mode in ["--foreground", "--stdio"] {
        let env = Env::new();
        let err = stderr(&env.run(&["serve", mode]));
        assert!(err.contains(STOP_BOOT.0), "boot got past the setup: {err}");
        env.assert_reported(&err);
        let again = stderr(&env.run(&["serve", mode]));
        assert!(!again.contains("WARNING: "), "reported once: {again}");
    }
}

/// The parent makes the correction, `serve --daemon` and the bridge alike.
#[test]
fn a_started_daemon_has_the_warning_in_its_log() {
    for args in [&["serve", "--daemon"][..], &[]] {
        let env = Env::new();
        let o = env.run(args);
        env.assert_reported(&fs::read_to_string(&env.paths.log_path).unwrap());
        env.assert_reported(&stderr(&o));
    }
}

/// `health` keeps correcting modes (ADR #4581), so it has to report it.
#[test]
fn health_warns_on_stderr_and_corrects_the_modes() {
    let env = Env::new();
    let o = env.run(&["health"]);
    assert_eq!(o.status.code(), Some(1), "no server is running");
    assert!(o.stdout.is_empty());
    env.assert_reported(&stderr(&o));
}
