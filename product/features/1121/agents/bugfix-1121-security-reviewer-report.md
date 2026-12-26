# Security Review: bugfix-1121-security-reviewer

PR #1153, HEAD e86d2d1c, diff `origin/main...HEAD`.

## Risk Level: medium

## Summary
One blocking regression: the new model installer can copy a private file, such as the server's host token, into a world-readable file. Purge, locking, stanza removal, umask and token handling have no blocking findings. Three low findings are non-blocking.

## Findings

### 1. `install` turns a 0600 file into a 0644 one through a planted hub symlink
- **Severity**: medium (admin credential disclosure; needs a local user who could write to the hub cache)
- **Location**: `crates/unimatrix-embed/src/cache_perms.rs:113` (`install`, source opened at 127), called from `crates/unimatrix-embed/src/download.rs:77-78`
- **Description**: `hf-hub` returns `snapshots/<rev>/<file>` from its cache without a download, and `install` opens that path following symlinks. The old code used `fs::copy`, which keeps the source mode, so a 0600 source stayed 0600. `install` always writes 0644 and, as root, gives the file to the directory's owner.
- **Attack**: on a host whose hub cache was writable by others (the #1113 case), a local user points `snapshots/<rev>/onnx/model.onnx` at `{data_dir}/token`, `tls/` key or `tokens.json`, and removes or empties the cached model if the model cache is writable too. The next download by the server or by `model-download` publishes the content in the 0755 model directory. `secure_tree` skips symlinks, so the planted link survives the tightening, and the WARN does not stop the copy.
- **Reproduced** with the release build in a throwaway HOME and dummy secrets:
  - As the server's user, no root: `token` 0600 inside the 0700 data dir; `model-download` exits 0, logs the WARN, and leaves `model.onnx` 0644 with the token's content. The server calls the same `ensure_model` when it loads the model; that path was read, not run.
  - As root over a HOME owned by uid 1000: a root-only 0600 file became readable by uid 1000.
  - Control: `std::fs::copy`, the call main uses, on the same link gives a 0600 copy. A main build was not run.
- **Recommendation**: before copying, canonicalize the source and require a regular file inside the canonicalized repo directory; refuse if the repo directory is itself a symlink. Do this after the tightening. Test: a snapshot link to a 0600 file outside the repo is refused and nothing is installed.
- **Blocking**: yes

### 2. Mode changes follow symlinks
- **Severity**: low
- **Location**: `cache_perms.rs` `make_private`, `secure_dir`; `crates/unimatrix-engine/src/state_dirs.rs` `deny_others_write`
- **Description**: these use `metadata` and `set_permissions`, which follow links. Reproduced: with the hub repo directory replaced by a link, `model-download` as root set a root-owned directory outside the cache from 0755 to 0700. A link to a system directory would be a denial of service. `state_dirs` follows a link at `{slug}/` or `vector/` in the same way (read, not run), but only removes write bits. Also, `secure` hands over root-owned files without the link-count check that `store_dirs::give_path` has; `fs.protected_hardlinks=1` normally prevents abuse.
- **Recommendation**: skip or refuse symlinks (open with `O_NOFOLLOW`, then `fchmod`), and require one link before a chown. The first part fits with the fix for finding 1.
- **Blocking**: no

### 3. Existing writable files in a store are neither corrected nor reported
- **Severity**: low
- **Location**: `crates/unimatrix-server/src/projects/store_dirs.rs` `ensure`, `secure_at_boot`
- **Description**: only directories are corrected. Index files that an older `import --slug` wrote as 0666 stay 0666, and any local user can still edit them in place in the 0755 directory until the next index dump replaces them. The server parses them at boot. Checked for `register` re-attach; boot was read, not run. ADR-004 (#6246) says state is never group- or world-writable.
- **Recommendation**: also remove group and other write from the files in `{slug}/` and `vector/`, with the same WARN; or record the limit in ADR-004 and the release notes.
- **Blocking**: no

### 4. Lock gaps already accepted
- **Severity**: low
- **Description**: `register` and `import --slug` do not take the slug lock (#1139); a local reader can hold the lock and block purge or make boot skip the slug (D-H07); skipped slugs are not in `/health` (#1138). All are recorded.
- **Blocking**: no

## OWASP checks
| Check | Result |
|---|---|
| Input validation | Slugs go through `validate_slug` in register and delete; delete now also refuses reserved names. No validation removed |
| Path traversal | Slug charset blocks it. The purge guard refuses symlinks, 16-hex names and server directories. A swap to a symlink after the guard removes only the link |
| Injection | No shell, SQL or format strings from untrusted input. The stanza value is a validated slug |
| Access control | Finding 1. Purge fails closed on any lock error; a skipped slug gets 404; a revoke still precedes the destroy |
| Deserialization | No new formats. See finding 3 for index files |
| Error handling | No new panics in production paths. Errors name labels and paths, never token values |
| Dependencies | `tracing` in the embed crate, `tempfile` and `tracing-test` for its tests, all already in `Cargo.lock`; `nix` gains the `fs` feature |
| Secrets | None in the diff. `config.toml` at 0644 holds no secret keys |

## Blast Radius Assessment
Worst case: `remove_dir_all` on a live or wrong directory. The lock is taken before anything is read or changed, checked by inode, and held through the removal; server handles are released only at process exit. Every failure in that path refuses. A server on an older binary holds no lock, so the "restart before any purge" note must reach operators.
The model installer runs in every server that lacks a cached model, which is why finding 1 is not limited to a CLI run.

## Regression Risk
- Container purge now needs a restart first (documented).
- Setups that share `~/.unimatrix` through group write lose it (documented).
- A partly missing volume boots with some projects at 404 instead of failing (D-H03, #1138).
- The umask change affects every file the binary creates; a stricter umask is kept.

## PR Comments
- Posted 1 comment on PR #1153, marked BLOCKING (issuecomment-8101905886); GitHub refused `--request-changes` on an own PR
- Blocking findings: yes (finding 1)

Not done: no test suite was run. Some T1 jobs were still pending on e86d2d1c at review time.

Unimatrix entries consulted: #6218, #6219, #6220, #6226, #6245, #6246 (full); #6155, #6236 (summary)

## Knowledge Stewardship
- Queried: context_briefing, context_get, context_search
- Stored: nothing novel to store -- finding 1 is specific to this PR, seen once
