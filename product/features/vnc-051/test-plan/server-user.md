# Test Plan: C8 server-user

Files: `http/state_owner_tests.rs`, `tests/snapshot_slug_refusals.rs` (AC-49), image cases in container-proof.md. Risk: R-05 (Critical). ACs: 21, 43, 44, 49. The switch is never called in the test process.

## `StateOwner::of_path` (unit)

File, directory, link to a file (owner of the target; use a link to a root-owned file such as `/etc/passwd`: uid 0 while the link belongs to the caller), dangling link (`NotFound`), link loop (error).

## `check_caller` (unit, pure)

| database | base | euid | Result |
|---|---|---|---|
| S | S | S | `Ok(S)` |
| S | S | 0 | `Ok(S)` |
| S | S | X | `NotServerUser { S }` |
| X | S | 0 | `OwnersDiffer { X, S }` |
| X | S | S | `OwnersDiffer { X, S }` |
| 0 | 0 | 0 | `Ok(0)` |
| 0 | 0 | S | `NotServerUser { 0 }` |
| S | 0 | 0 | `OwnersDiffer { S, 0 }` |
| S | 0 | S | See note |

S is the server's user, X another user. Same uid with another gid: decide by the ADR's word "user", which is the uid.

Note: FR-16 refuses only *root* when the owners differ and the caller owns the database. ARCHITECTURE.md step 2 agrees ("a caller that is neither root nor the owner is refused"). So `S, base 0, euid S` is accepted by this check, which is also what the hint "run without `-u 0`" needs. A later guard may still refuse.

## Refusal texts (unit)

- `NotServerUser`: names the required uid.
- `OwnersDiffer`: both owners, `chown -hR <base uid>:<gid> '<store directory>'` in both forms, path resolved.
- Base owned by root: no `chown`; suggests running without `-u 0` (D-068).
- Linked `unimatrix.db` with a target **outside** the store directory: also names the target and says that the command does not change it; no command contains the target (D-068).
- Same case, hint about the target (D-123): link to a file outside the store such as `/etc/shadow`. The text says that the link may be wrong, and that the owner of the target is to be changed only if it really is this project's database. It does not tell the operator to check or change that owner without this condition. Same with a base owned by root and with no command printed (linked store base, linked `HOME`).
- Linked `unimatrix.db` with a target **inside** the same store directory: no such statement, because `chown -hR` reaches the file (D-095), and no hint of D-123. Proof in the image: S-08 (e).
- Store directory is a link to a directory outside the store base and `archive`: both owners, no `chown` (D-089). Twin: link to a directory inside the base: `chown -hR` with the resolved path. Image: S-08 (d).
- Store base is a link (D-098): both owners, no `chown`. The text does not say that the store is outside the store base, unless it is; it must be true, as in D-095.
- `HOME` path contains a link, last component and parent component (D-116): both owners, no `chown`, and no false statement about where the store is. Twin: link-free `HOME`: `chown -hR`.

## `assume` in a child process (R-05.3, .6)

Child of the test binary under `as_root`, switches to uid and gid of the caller:

- `/proc/self/status`: real, effective, saved and filesystem uid and gid are the target's; `Groups` holds no group of root.
- `setuid(0)` afterwards fails.
- Called as the user itself: nothing changes and the result is `Ok`.
- Without CAP_SETUID (`setpriv --bounding-set -setuid`, or `docker run --cap-drop SETUID -u 0`): `Err`; for the command, tree unchanged. A failed switch counts as a refused caller (D-093): in the dry run the caller is refused and "archive permissions" is "not determined".

## AC-49: root and a store base that cannot be examined (CLI as root, strace)

`test_root_without_known_owner_does_not_switch`:

1. `HOME/.unimatrix` is a link to itself. Run `strace -f -e trace=setuid,setgid,setgroups,setreuid,setregid,setresuid,setresgid,setfsuid,setfsgid` around the binary, through `as_root`, for the real run and for `--dry-run`.
2. Exit 1; path and system error; no `chown`, `chmod`, `project register`; `HOME` tree equal.
3. The trace holds none of these calls.
4. **Positive control** in the same test: the same command on a normal store of the caller. The trace holds `setgroups`, `setgid`/`setresgid`, `setuid`/`setresuid` in this order, before the first `mkdir` and the first open of `unimatrix.db`. Without it, a wrong filter would let step 3 pass.

Without root or `strace` the test **fails**, never skips. Local: `sudo -n` and `/usr/bin/strace` are present. T1: provisioned by D-088, see OVERVIEW.md, Prerequisites.

Normal user, same tree: same refusal, no caller refusal (D-070).

## Refused caller in the dry run (AC-32, D-090, D-093; CLI)

`test_refused_caller_skips_permission_checks`. The tree can be searched and read by everyone, so that only the permission checks depend on the caller: `HOME`, base, all stores and their `vector` 0755, metadata file 0644, `archive` 0555 of the test user, no `archive/<slug>`. The directory above `HOME` is 0755 too. A foreign user may not reach `target/` on a hosted runner, so the test copies the binary into the tree's parent.

Unless the row says otherwise, `unimatrix.db`, base, stores and `archive` belong to the test user. Each row builds its own tree.

| # | Caller | Setup | "store protection" and free space | "archive permissions" |
|---|---|---|---|---|
| 1 | Foreign user, through `as_root` and `setpriv --reuid 12345 --regid 12345 --clear-groups` | `archive` 0555 | `ok` | not determined |
| 2 | Root | `unimatrix.db` **and `archive`** (0555) owned by root, base by the test user | `ok` | not determined |
| 3 | Foreign user | `archive` 0700, the mode the command creates | not determined | not determined |
| 4 | Twin of 1: the test user | `archive` 0555 | `ok` | **refused**, `chmod u+rwx` |
| 5 | Twin of 1: the test user | `archive` 0755 | `ok` | `ok` |

- Row 2: after `OwnersDiffer` the archive is judged by the owner of the database (uid 0), so an `archive` of the test user would be refused by rule 2 of ADR-002 ("others can write"). The IDs of caller and database owner match here: code that compares user IDs instead of using the result of `check_caller` runs the permission checks as root, which pass, and prints `ok` instead of "not determined".
- Rows 1 to 3: "slug and store" `ok`, caller refused, exit 1 in both forms, the caller's refusal is the reason on stderr. Tree unchanged.
- Row 3: a caller who cannot search `archive` cannot look at `archive/<slug>`, so neither the store rules nor the free space can be determined (FR-32: "what cannot be determined is shown as such"). It must not appear as `ok` or as a second refusal.
- If a store is 0700, the foreign user cannot examine the source store. That is the case of "Stand-in owner" below, where everything after the caller is "not determined".

## Stand-in owner (R-05.9)

CLI as root, link loop at `unimatrix.db` in a base of the caller: the trace shows the switch to the base's owner (D-065), and the command is refused with path and system error, tree unchanged. A foreign user (`setpriv --reuid`) gets `NotServerUser`, and "slug and store" is "not determined" in the dry run. Real-image cases: container-proof.md.
