# nan-032-agent-10-import-flake report

Issue #1143, decision D-041. Class: test fault, same assertion strength. Not committed.

## Reproduced in the real test: yes

Binary: `cargo test -p unimatrix-server --test import_integration --no-run`, unmodified source, x64 host.
Each run: `taskset -c <cores> timeout 120 <binary> --exact test_import_slug_live_pid_hard_errors_no_vector_write`,
looped for 150 s by P parallel workers, with B busy loops (`while :; do :; done`) pinned to the same cores.

| Cores | Busy loops | Workers | Before: pass / fail | After: pass / fail |
|---|---|---|---|---|
| 0-1 | 8 | 8 | 1687 / 91 | 1663 / 0 |
| 0 | 8 | 4 | 589 / 9 | 592 / 0 |
| 0-1 | 0 | 32 | 2511 / 163 | 3628 / 0 |
| Total | | | 4787 / 263 | 5883 / 0 |

All 263 failures are the T1 assertion:

```
thread 'test_import_slug_live_pid_hard_errors_no_vector_write' panicked at crates/unimatrix-server/tests/import_integration.rs:1780:5:
assertion failed: unimatrix_server::infra::pidfile::is_unimatrix_process(pid)
```

## Cause

Temporary diagnostics (removed) in the real test, cores 0-1, 8 busy loops, 8 workers, 100 s: 415 pass, 30 fail.
On failure, the next read of `/proc/<pid>/cmdline` gave:

- 12 of 30: empty;
- 18 of 30: the parent test binary's argv, with `/proc/<pid>/exe` also the parent's.

All 30 became `<tmp>/unimatrix\0120\0` within 1 to 157 ms. The D-041 hypothesis is right but incomplete:
`spawn()` can return before the exec finishes, and the cmdline is then empty or still the parent's.
Waiting only for a non-empty cmdline would not be enough.

## Change

- `spawn_fake_daemon` polls `is_unimatrix_process(pid)` every 5 ms, for at most 30 s; on timeout it panics with the pid and cmdline. The kill-on-drop guard is created before the wait.
- `DaemonGuard` and `spawn_fake_daemon` moved to `crates/unimatrix-server/tests/fake_daemon_common/mod.rs` (as `pipeline_common`). Reason: the in-place fix grew an over-limit file (2344 to 2358 lines), which `size-ratchet-gate` rejects once committed. The file is now 2317 lines.
- Assertions and the test body are unchanged. No production code changed.

## Other callers or copies

None. One caller of `spawn_fake_daemon`. `src/main_tests.rs:408` calls `is_unimatrix_process` on a stale pid, without a spawned daemon.

## Checks

- `import_integration`: 27 passed, 0 failed.
- `just rust-fmt`: PASS. `just rust-clippy`: PASS.
- `just size-ratchet`: warns that the baseline can be tightened for `import_integration.rs` (2317 < 2344); baseline not edited.
- `just size-ratchet-gate` compares committed HEAD, so it has not yet judged this change. Re-run after the commit.
- Not run: full `just rust-test`; any arm64 run of the fix.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #5708 describes this fixture and recommended the immediate check that races
- Read: #5708, #6020
- Stored: corrected #5708 -> #6248 with the exec window and the bounded wait
