# Security Review: 1112-security-reviewer-2

Re-review of PR #1176 at 59e30ed7. Issues #1112, #1117, #1154. Scope: D-017.

## Risk Level: low

## Summary
Findings 1 and 2 of the first review are fixed. The last commit introduces no security issue. One low residual on the documented `chown`, non-blocking and not introduced by this commit.

## Status of Prior Findings

| Finding | Status | Evidence |
|---|---|---|
| 1. Documented `chown` follows symlinks | Fixed | `docs/client-setup.md:256` and `:263` use `chown -h`. In a throwaway busybox container as root, a planted `tokens.json` link left its target owned by UID 0; the old form gave it to 65532 |
| 2. Permission error reported as "no data directory" | Fixed | `client_bundle/mod.rs` `require_directory`. With `~/.unimatrix` at mode 000 and a non-root caller, mint, `--list` and `--revoke` print "cannot access the data directory at ...: Permission denied", exit 1, and change nothing |
| 3. `--revoke` exits 101 with stderr closed | Deferred per D-017 | Recorded as a comment on #1166 |

## Findings

### 1. `chown -h` protects only the last path component
- **Severity**: low (not introduced by this commit)
- **Location**: docs/client-setup.md:256, :263
- **Description**: If the server's user replaces `<hash>` or `.unimatrix` with a link, or plants a hard link, root still changes the owner of the file reached. Both reproduced in the container. The directory-link case only reaches files named `tokens.json` or `tokens.lock`. The hard-link case needs the target on the same mount, and `fs.protected_hardlinks=1` normally blocks links to files the user does not own.
- **Recommendation**: Note it on #1165, which covers similar link gaps in `give_path`. No change needed in this PR.
- **Blocking**: no

### 2. Gate evidence predates HEAD
- **Severity**: informational
- **Location**: product/features/1112/reports/gate-bugfix-report.md
- **Description**: The report covers a5ab4be9; 59e30ed7 changes code after it. Its non-blocking note describes finding 2, now fixed. T1 run 52114255425 for 59e30ed7 was queued when checked.
- **Recommendation**: Confirm T1 on 59e30ed7 or the final HEAD before merge.
- **Blocking**: no security block; a merge precondition

## OWASP Checks (last commit)

| Check | Result |
|---|---|
| Injection | No shell, SQL or format-string input added |
| Access control | Unchanged; the owner check still precedes the lock and any write |
| Input validation | None removed. Every stat error still refuses |
| Path traversal / links | No new path input. A dangling or looping link is refused and nothing is created |
| Deserialization | Not touched |
| Error handling | The new error holds the path and the OS error only |
| Dependencies | None changed |
| Secrets | None in the commit |

## Blast Radius Assessment
`require_directory` has one caller, `existing_data_dir`, used only by `client-bundle`. Worst case for a bug there: it refuses a valid directory and blocks mint, `--list` and `--revoke`, so a leaked token could not be revoked with the CLI. It cannot expose a token or write to `tokens.json`. The success condition is the same as before (stat succeeds and it is a directory).

## Regression Risk
Low. Only the message changes, and only for stat errors other than "not found". `rotate-host-token` still reports "no host token" for errors such as a symlink loop or a file in place of `~/.unimatrix`; same as on main, and it fails closed.

## Verification
- Read the full branch diff, the changed Rust source files of the last commit, D-001 to D-017, the root cause analysis on #1112, the prior reviews and the #1112 ADRs.
- `cargo test -p unimatrix-server --lib require_directory`: 1 passed. `--test client_bundle_issue_e2e`: 19 passed.
- Ran the built binary as a non-root user against: unsearchable base, mode-000 data directory, file in place of the data directory or base, missing base, dangling link, symlink loop.
- Not done: full suite, the `sudo` form on a host, the binary as root or in its container.

## PR Comments
- Posted 1 comment on PR #1176
- Blocking findings: no

## Unimatrix entries consulted
#6322, #6323, #6320, #6321, #6263, #6157

## Knowledge Stewardship
- Stored: nothing novel to store -- link risks of a root chown are covered by #6263, documented repair commands by #6157
