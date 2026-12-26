//! Fake live `unimatrix` daemon process for integration tests (Linux only).

use std::path::Path;

/// Kills and reaps the fake daemon on drop.
#[derive(Debug)]
pub struct DaemonGuard(std::process::Child);
impl Drop for DaemonGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Copy `sleep` to a file named `unimatrix` and spawn it, so
/// `/proc/<pid>/cmdline` argv[0] has `file_name() == "unimatrix"` — the exact
/// shape `is_unimatrix_process` matches. Returns the pid + a kill-on-drop guard.
/// Returns only once the pid is recognised, so callers never see the exec window.
pub fn spawn_fake_daemon(tmp: &Path) -> (u32, DaemonGuard) {
    use std::os::unix::fs::PermissionsExt;
    let sleep = ["/bin/sleep", "/usr/bin/sleep"]
        .iter()
        .find(|p| Path::new(p).exists())
        .expect("a sleep binary must exist");
    let fake = tmp.join("unimatrix");
    std::fs::copy(sleep, &fake).expect("copy sleep -> unimatrix");
    let mut perm = std::fs::metadata(&fake).unwrap().permissions();
    perm.set_mode(0o755);
    std::fs::set_permissions(&fake, perm).unwrap();
    let child = std::process::Command::new(&fake)
        .arg("120")
        .spawn()
        .expect("spawn fake unimatrix daemon");
    let pid = child.id();
    let guard = DaemonGuard(child);
    // spawn() can return before the kernel finishes the exec: until then
    // /proc/<pid>/cmdline is empty or still the parent's (#1143).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while !unimatrix_server::infra::pidfile::is_unimatrix_process(pid) {
        assert!(
            std::time::Instant::now() < deadline,
            "fake daemon {pid} not recognised as unimatrix within 30s; cmdline: {:?}",
            std::fs::read(format!("/proc/{pid}/cmdline"))
                .map(|b| String::from_utf8_lossy(&b).into_owned())
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    (pid, guard)
}
