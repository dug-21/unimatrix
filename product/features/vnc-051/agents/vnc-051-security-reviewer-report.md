# Security Review: vnc-051-security-reviewer

PR #1247, commit c9a052c9 (last code change 14887a6f), against origin/main ac711b71.

## Risk Level: low

## Summary
No blocking findings. Four low findings, two of them about text shown to an operator who may act as root. Slug validation, the switch from root, store protection, private file creation and cleanup do what the ADRs say.

## Findings

### 1. A planted link target is printed unescaped
- **Severity**: low
- **Location**: `crates/unimatrix-engine/src/state_dirs.rs:51`, returned unquoted by `crates/unimatrix-server/src/snapshot/plan.rs:191`
- **Description**: `missing_link_target` formats the link target with `Path::display()`. In slug mode `Failure` prints it raw, and the dry run prints it on stdout. Every other path in these refusals goes through `quote()`, which exists to stop this. Reproduced with the release binary: a dangling `<store>/vector` whose target name holds ESC, BEL and newlines put terminal sequences and a fake "to repair it, run / sudo ..." block into the message. Whoever can write to the store can do this, and root may read the message.
- **Recommendation**: in slug mode build the text with `quote()`; for example, let the engine return the target path and format it in the server. Add a test with control characters in the target.
- **Blocking**: no

### 2. Owners-differ text points the operator at any file a linked database names
- **Severity**: low
- **Location**: `crates/unimatrix-server/src/snapshot/refusals.rs:297`
- **Description**: if `unimatrix.db` is a link to a file outside the store, the refusal ends with "check its owner too". Reproduced with a link to `/etc/shadow`: no command names that file, but the text suggests its owner is part of the problem. The person who can plant the link gains if the operator changes that owner.
- **Recommendation**: say that the link may be wrong and that the target's owner should be changed only if it really is this project's database.
- **Blocking**: no

### 3. Printed host repairs can be redirected after they are printed
- **Severity**: low
- **Location**: `crates/unimatrix-server/src/snapshot/refusals.rs:82`; `docs/client-setup.md`, "Refusals and repairs"
- **Description**: the path is checked for links when the command is printed, not when it runs. `chown -h` protects only the last component. If the server's user replaces `archive` or `.unimatrix` with a link in between, `sudo chown -h` or `-hR` acts behind that link. `chown -hR` on a tree that user controls also reaches planted hard links where `fs.protected_hardlinks=0`. This is the class of #6335 and GH #1165. In the busybox form the effect stays in that container and volume. Not reproduced; derived from how the commands resolve paths. D-035 accepts the link race for the snapshot's own writes, not for these commands.
- **Recommendation**: prefer the container form in the docs, and say to stop the server and run the command directly after the refusal. Or record the gap next to D-035.
- **Blocking**: no

### 4. Index metadata is read without a size limit
- **Severity**: low
- **Location**: `crates/unimatrix-server/src/snapshot/index_source.rs:116`
- **Description**: `read_text` reads all of `unimatrix-vector.meta` into memory, in the dry run too, and again on every poll. A very large file can exhaust memory. Its writer must already control the store, and the server's own loader does the same, so this adds little.
- **Recommendation**: limit the read, for example to 64 KiB, and treat more as damage.
- **Blocking**: no

### Note: unrelated change in the diff
`product/research/ass-112/SCOPE.md` (commit ec594988) is not part of this feature. It changes that scope to "SIGNED OFF by the human". D-092 knows about the commit, but merging this PR publishes it. Confirm that this is intended.

## OWASP Checks

| Area | Result |
|---|---|
| Path traversal | `../x`, `/etc`, `a/b` and an empty slug refused before any filesystem access. The metadata `basename` allows only `unimatrix` or `unimatrix-<digits>` |
| Injection | `VACUUM INTO ?` is bound and gets an absolute path. Paths in printed commands are quoted. No new shell call in production code |
| Access control | Root drops groups, gid and uid, in that order, before the first write and the first database open; a failed switch refuses. Checked with sudo: new entries belong to the store owner, 0700 and 0600. A database linked to a file of root is refused |
| Links and races | Index files opened with O_NOFOLLOW and O_NONBLOCK, then checked with fstat. Outputs are created exclusively. A linked index file and another store that leads into the archive were refused |
| Deserialization | The graph and data checks moved into `saved_index::verify` with the same rules and order; `load` uses it |
| Error handling | No new `unwrap` or panic on untrusted input seen in the production code of the snapshot modules |
| Dependencies | No change to any Cargo manifest, lock file or package file. CI and the dev container install `strace` through apt, unpinned |
| Secrets | No hardcoded credentials. The smoke script sends its token through stdin |

## Blast Radius Assessment
- Worst case: a hole in the store protection lets a snapshot write into a live store. Exclusive creation and the non-replacing rename mean that it would add files rather than overwrite an existing database or index.
- Worst case for privileges: a wrong user after the switch. The owner must match both the database and the store base, so the likely failure is a refusal.
- Disclosure: a snapshot holds the full query history. Files are 0600 and directories 0700, but nothing prunes them, and they stay after `project delete --purge`. The docs say so.
- Disk: the space check is no reservation (ADR-005). Parallel snapshots can still fill the disk of the live stores.

## Regression Risk
- `VectorIndex::load` is the most sensitive shared code: a fault there affects server start for every project. The change is a move of the same checks, plus one map of points per ID.
- `snapshot --out` now refuses an existing output file and too little free space. Scripts that reuse an output path will fail. This is intended and in the CHANGELOG.
- `export` and `import` report a store that cannot be examined as that, not as missing. They still fail before opening anything.
- `just rust-test` now needs `strace` and passwordless sudo. The `release.yml` change is proven only at a tag (D-099).
- All T1 jobs that ran for 14887a6f passed. Later commits change only files under `product/features`.

Accepted gaps D-035, D-068, D-111 and D-117 were read and are not raised again.

## Method
Production code, scripts, CI and docs in the diff were read, and the new snapshot modules in full. The test files and the smoke cases file were not reviewed line by line, and no test suite was run. The probes above used the release binary built from 14887a6f in a temporary HOME.

## PR Comments
- Posted 1 comment on PR #1247
- Blocking findings: no

## Unimatrix entries consulted
#6554, #6552, #6543, #6335, #6541 (read in full)

## Knowledge Stewardship
- Stored: nothing novel to store -- finding 1 is covered by pattern #6541, finding 3 by lesson #6335
