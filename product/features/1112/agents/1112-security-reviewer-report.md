# Security Review: 1112-security-reviewer

PR #1176 at a5ab4be9. Issues #1112, #1117, #1154.

## Risk Level: low

## Summary
No blocking findings. The change removes a lock file that root and the server's user had to share, stops credential commands from creating state for a wrong `--project-dir`, and makes silent mode corrections visible. Three low findings, all non-blocking.

## Findings

### 1. Documented `sudo chown` follows symlinks in a directory the server's user controls
- **Severity**: low
- **Location**: docs/client-setup.md:263 (bind mount); same form at :256 (container)
- **Description**: The host command runs as root on `tokens.lock` and `tokens.json`. Whoever controls the server's user (UID 65532) can replace either with a symlink, and `chown` then gives that user the link's target on the host. The `tokens.lock` form is already on main; this PR adds `tokens.json`. ADR #6322 rejects a root chown in the binary for the same reason. In the busybox form the target is limited to the container and the volume.
- **Recommendation**: Use `chown -h` in both commands.
- **Blocking**: no

### 2. `client-bundle` reports an inaccessible data directory as missing
- **Severity**: low
- **Location**: crates/unimatrix-server/src/client_bundle/mod.rs:199 (`!data_dir.is_dir()`)
- **Description**: `is_dir()` is false on any stat error. With `~/.unimatrix` unsearchable, the command says "no data directory at ..." and suggests starting the server or registering a project (reproduced). `rotate-host-token` reports "Permission denied" in the same state. It fails closed; only the advice is wrong.
- **Recommendation**: Use `fs::metadata` and report `PermissionDenied` separately, as `existing_token_file` does.
- **Blocking**: no

### 3. `--revoke` with a closed stderr exits 101 after the revoke succeeded
- **Severity**: low (not introduced here)
- **Location**: crates/unimatrix-server/src/client_bundle/tokens_cli.rs, `run_revoke` (`eprintln!`)
- **Description**: Reproduced: exit 101, token revoked. A script sees a failure, and a retry fails with "token already revoked". By reading, `rotate-host-token` does the same after it has rotated. No credential is left active.
- **Recommendation**: Ignore stderr write errors after the change is committed, as `emit_for` now does. Suitable for #1163 or #1166.
- **Blocking**: no

### Accepted risks checked against the code
- **Lock held by another process** (ADR #6322): it blocks `--revoke` and `rotate-host-token` for as long as it is held; each attempt fails after 30 s with nothing changed (reproduced with a shared lock). The error names two causes but not an unrelated process that holds the directory open.
- **0.12.x and newer commands at once** (D-010): a revoke can be lost. Documented.
- **Network filesystems** (ADR #6322): untested. The switch from a file lock to a directory lock can change behaviour there. Not verified here.

## OWASP Checks

| Check | Result |
|---|---|
| Injection | No new shell or SQL. `init.js` passes an argument array to `spawnSync`, no shell. The project directory in the revoke command is shell-quoted |
| Access control | Owner check still runs before the lock and any write. No auth, token-mode or trust change |
| Input validation | None removed. A missing data directory or token file is refused before anything is created |
| Path traversal / links | `tokens.lock` is never opened. `deny_others_write` is unchanged. The data directory is still set to 0700 through a symlink, as before (ADR #6320) |
| Deserialization | `tokens.json` parsing unchanged |
| Error handling | New errors carry paths and labels, no secret or hash. A closed stdout now returns an error with the revoke command instead of a panic |
| Dependencies | No manifest or lockfile change |
| Secrets | None in the diff. GitGuardian passes |

## Blast Radius Assessment
- **Worst case**: `lock_dir` fails to exclude two writers. The later rename of `tokens.json` then drops the other change, and a revoked token becomes active again without an error. Evidence against: 12 parallel mints all persisted; the tests cover exclusion, waiting, and a symlinked directory.
- **Other failures are safe**: a lock error or timeout returns an error before any write.
- `ensure_data_directory` is shared by server boot, bridge, `health`, `import`, `export` and others. Paths, order and modes match main; only the reporting is new.
- **Purge self-deadlock**: ruled out. Purge holds the slug directory's lock while it locks each table's directory, but the slug guard refuses a slug directory that contains `tokens.json` or a 16-hex name.

## Regression Risk
Low.
- `client-bundle` now refuses a missing data directory; `project register` creates it first.
- Commands that touch the data directory can print `WARNING:` on stderr. Stdout is unchanged.
- `init` failure text now comes from the binary's stderr or exit status.
- The diff stays within the three issues and the recorded decisions.

## Verification
- Read the full diff, the diagnosis comments on the issues, and the changed functions with their callers and lock users.
- Ran the existing debug build (built after the last `crates` commit) in a temporary HOME: full-disk stdout, closed stdout and stderr, held lock, 12 parallel mints, unsearchable base.
- T1 run 52060689075 succeeded on a5ab4be9. No test suite was run locally.
- Not tested: running as root, containers, network filesystems, mixed versions.

## PR Comments
- Posted 1 comment on PR #1176
- Blocking findings: no

## Unimatrix entries consulted
#6322, #6323, #6320, #6321, #6219, #6263

## Knowledge Stewardship
- Stored: nothing novel to store -- the link risk of a root chown is already covered by #6263 and #6322; the other findings are specific to this PR
