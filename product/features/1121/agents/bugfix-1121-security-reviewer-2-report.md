# Security Review: bugfix-1121-security-reviewer-2

PR #1153, HEAD 5a663f03, diff `origin/main...HEAD`. Fresh context; no context from the fix sessions. This is a re-review after the rework that followed the first security review (which ran at e86d2d1c).

## Risk Level: low–medium

## Summary
No blocking findings at this HEAD. The one BLOCKING finding from the prior review — the model installer publishing a 0600 file as 0644 through a planted hub symlink — is resolved (ad6c7695), and the two low findings from that review are also fixed (195a425d). Remaining items are accepted limits or tracked follow-ups.

## Prior Findings — Status at 5a663f03

### 1. install follows a symlink to a private file (was BLOCKING) — FIXED
- **Location**: `crates/unimatrix-embed/src/cache_perms.rs` (`install` → `open_inside`, `refuse_symlink`)
- **Fix**: the source is routed through `open_inside`, which `canonicalize()`s it, requires the resolved path to `starts_with(repo.canonicalize())` and to be a regular file, then re-checks `same_file` against the opened handle (defeats a post-check swap). `refuse_symlink` rejects a repo directory that is itself a symlink. A planted `snapshots/<rev>/<file>` link to `{data_dir}/token` or a key now resolves outside the repo and is refused; hf-hub's legitimate `snapshots`→`blobs` links stay inside the repo and pass.
- **Tests**: `test_hub_link_to_a_file_outside_the_repo_is_refused`, `test_hub_repo_that_is_a_symlink_is_refused` — both exercise the embedding and NLI models and assert nothing is installed.
- **Blocking**: no (resolved)

### 2. Mode changes follow symlinks — FIXED
- **Location**: `cache_perms.rs` (`chmod`, `secure`, `secure_dir`, `make_private`), `crates/unimatrix-engine/src/state_dirs.rs` (`deny_others_write`), `crates/unimatrix-server/src/projects/store_dirs.rs` (`give_path`)
- **Fix**: `chmod` refuses `is_symlink()`, opens a handle and `same_file`-checks before `set_permissions`. `secure`/`secure_dir`/`make_private` operate on `symlink_metadata` and skip links. `state_dirs::deny_others_write` returns `BehindLink` without touching a symlink target. `give_path` opens with `O_NOFOLLOW | O_NONBLOCK` and requires `nlink == 1` before a chown.
- **Test**: `test_mode_changes_do_not_follow_symlinks`.
- **Blocking**: no (resolved)

### 3. Existing writable store files not corrected — FIXED
- **Location**: `store_dirs.rs` (`secure_files`, called from `ensure` and `secure_store_at_boot`)
- **Fix**: group/other write is now stripped from the files in `{slug}/` and `{slug}/vector/` (not only the directories), skipping `config.toml`, with a WARN, at boot and on register re-attach. Restores the ADR-004 (#6256) invariant that state is never group- or world-writable.
- **Blocking**: no (resolved)

## Accepted / Tracked (non-blocking)
- **Hard link in the hub cache to a private file** still passes the install guard (it is a regular file inside the repo). Recorded as an accepted limit in ADR-003 (#6257, D-H18); relies on `fs.protected_hardlinks=1` and the 0700 data dir being unreachable by a cross-link. Verified `protected_hardlinks=1` on this host.
- **Lock gaps**: `register` / `import --slug` take no slug lock (#1139); a local reader can hold the lock and block purge or cause a boot skip (D-H07); skipped slugs are not surfaced in `/health` (#1138). All recorded.

## OWASP Checks
| Check | Result |
|---|---|
| Input validation | Slugs go through `validate_slug` in register and delete; delete also refuses reserved names and (via the guard) 16-hex names and non-store dirs. No validation removed. |
| Path traversal | Slug charset blocks it. The guard refuses symlinks, 16-hex names and server directories. A swap to a symlink after the guard is caught by the lock inode recheck / `remove_dir_all` acting on the locked inode. |
| Injection | No shell, SQL or format-string sink takes untrusted input. The stanza value is the validated `ProjectSlug` newtype — no TOML metacharacter survives. |
| Access control | Purge fails closed on any lock error; a revoke still precedes the destroy; a skipped slug returns 404. Finding 1 (credential disclosure) is fixed. |
| Deserialization | No new formats. `config.toml` read-modify-write refuses a malformed/unreadable file rather than clobbering it. |
| Error handling | No new panics in production paths. Errors name labels and paths, never token values. |
| Dependencies | `tracing` (embed, prod), `tempfile` + `tracing-test` (embed dev), `nix` gains the `fs` feature. All already resolved in `Cargo.lock`. |
| Secrets | None in the diff. `config.toml` at 0644 holds no secrets (D-H15); `tokens.json` / `token` stay 0600. |

## Blast Radius Assessment
Worst case is `remove_dir_all` on a live or wrong directory. The exclusive flock is taken before anything is read or changed, checked by `(dev, ino)`, and held through the removal; the server's shared locks are released only at process exit (handles are `mem::forget`-ed past the boot pre-pass, covering detached HTTP tasks, the hnsw-rebuild thread, and the shutdown dump). A server on a pre-fix binary holds no lock, so the "restart every server before any purge" note must reach operators (documented). The model installer runs in every server that lacks a cached model, so the finding-1 fix matters beyond the CLI path; the `warn_if_exposed` walk does not follow symlinks, so it is bounded.

## Regression Risk
- Container purge now requires a de-register + restart first (documented).
- Deployments that share `~/.unimatrix` via group write lose that access (documented; ADR-004).
- A partly-missing volume now boots with some projects at 404 instead of failing (ADR-002, #1138).
- The startup umask change affects every file the binary creates; a stricter inherited umask is preserved.

## Verification Notes
- Guard strings (`it is not a regular file inside`, repo-symlink refusal, `leads through a symlink`) present in both the debug and release binaries under `target/`.
- `model-download` control run in a throwaway HOME with a world-writable hub cache and legitimate blobs: exits 0, emits the writable-cache WARN, writes `model.onnx` at 0644 — happy path intact.
- Full Rust test suite NOT run here: a timing-sensitive run holds the host, and `t1 / rust-test` + `rust-clippy` were still pending on the PR at review time. The three fixes have committed unit tests (listed above).

## PR Comments
- Posted 1 comment on PR #1153 (issuecomment-8102745529). No `--request-changes`: no blocking findings, and GitHub refuses it on an own PR regardless.
- Blocking findings: no.

Unimatrix entries consulted: #6256, #6219, #6218, #6257 (full); #6220, #6245, #6246, #6236, #6155 (via index/summary).

## Knowledge Stewardship
- Stored: nothing novel to store — the symlink/TOCTOU and umask anti-patterns are already captured in ADR-003/ADR-004 (#6257, #6256) and lessons #6155, #6236; this review confirmed the rework rather than finding a new recurring class.
