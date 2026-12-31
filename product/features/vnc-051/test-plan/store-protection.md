# Test Plan: C3 store-protection

Files: `snapshot/guards_tests.rs`, rows for `tests/snapshot_slug_refusals.rs`. Risks: R-01, R-13. ACs: 10, 45, 46, 50; FR-13 (D-076).

## Resolver `resolve_missing_ok` (unit)

| Input | Result |
|---|---|
| Existing path, no links | Same as `canonicalize` |
| Missing tail of 1 and 3 components | Resolved parent plus literal names |
| Dangling link, relative and absolute | Where the link would lead |
| Chain of two links; `..` in the target; `..` after a link; path through a linked parent | Real target (`..` is applied after resolving the link) |
| Link loop | `Ok(None)` |
| Parent without search permission | `Unreadable { dir }` names that parent |
| Target name of more than 255 bytes | `Unreadable` with the system error |

## Refusal rows (CLI, both forms; stores compared; success twin)

**Links and mounts (AC-10, R-01)**

| Case | Variants |
|---|---|
| (a) `archive`, `archive/<slug>` is a link | To a store, to a harmless directory, dangling |
| (a) not a directory | Plain file |
| (b) target inside a store or the base | `.unimatrix` is a link into `archive` |
| (c) store, or its `vector`, is a link into the target | To `archive`, `archive/<slug>`, `.partial`, final path; target present and missing; relative; chain of two; to an ancestor (`HOME`) |
| (d) store at the target | `unimatrix.db` in `archive/<slug>`, and in `archive`. The mount itself is in container-proof.md |
| (e) file link in a store or in `vector` | Present and missing target |

`.partial` and the final path hold a timestamp, so those variants run in `guards_tests.rs` with a fixed `ArchivePaths`. Same device and inode (rule 4) is tested there too.

Accepted: store base linked to another disk (archive stays in `HOME`); store or `vector` linked to another disk, as source and as neighbour; plain files in the base; link loop in another store. For the loop, a dangerous link in the entry after it is still found (R-01.5).

The accepted gaps of D-035 are not tested as protected.

**Others can write (AC-45, R-13.1)**: 0770, 0775, 0707, 0777, 1777 at both levels refused, `chmod go-w <dir>` in the text, mode unchanged. 0755 and 0700 accepted.

**Not usable by the server's user (AC-45, AC-50, D-059, D-081)**

| Case | Text |
|---|---|
| `archive/<slug>` 0500, 0300; `archive` 0500 without `archive/<slug>`; `archive` 0300 | `chmod u+rwx <dir>` |
| `archive` 0500 with a usable `archive/<slug>` | Accepted |
| `archive` 0600 (no search permission) | `chmod u+rwx <dir>` under "archive permissions"; "store protection" and free space "not determined" (D-093) |
| `HOME` 0300 | Path and missing permission; no `chown`, no `chmod` |
| `HOME` 0555, `archive` missing | Same; the reason names `HOME` |
| `HOME` 0555, usable `archive` | Accepted, snapshot succeeds |

Root-owned and foreign-owned cases: container-proof.md.

**Cannot be examined (AC-46, R-13)**

| Case | Expected |
|---|---|
| Unreadable directory beside the source; another slug is asked for | That path, `chmod u+rx` |
| Unreadable source store | Same; neither "no store found" nor `project register` |
| Unreadable `vector` of the source, and of another store | Same (D-061) |
| Store base itself unreadable (0300) | Base named, `chmod u+rx` (the base is inside the limit, ADR #6537) |
| **AC-46, D-089:** `vector` of the source, and of another store, links to an unreadable directory outside the store base and `archive` | Refused in both forms; that resolved path and the system error; no `chown`, `chmod`, `sudo` or `busybox`; nothing created |
| Store in the base that links to such a directory | Same |
| `vector` links to an unreadable directory of another store inside the base | Repair with the resolved path |
| Plain file `<base>/<slug>` | "no store found" |
| Link loop at the source's `unimatrix.db` | Path and system error, no repair |
| **D-076, R-13.11:** link in another store to a name of more than 255 bytes | Refused in both forms, path and system error, no repair, nothing created |

## Repair text (unit and CLI: R-13.2, R-13.6)

- `repair(dir, base, commands)` returns `None` outside the limit (D-089). `Some`: base, `archive`, anything under them, a link that resolves into them, a base that is itself a link to another disk. `None`: `HOME`, `/etc`, a sibling such as `<HOME>/archive-old` or `<HOME>/.unimatrix2` (compared by component, not by text), a link inside the base that leads outside.
- `Some` text: one directory, host form with `sudo`, container form only for a directory under `HOME`; no word that suggests deletion.
- Quoting: directory names with a space, `'`, `"`, `$(x)`, newline and an escape character. Run the printed line through `sh -c` with a stub `chown`/`chmod` that logs its arguments: exactly one argument, equal to the path. No raw control character reaches the terminal.
- Reached through a link: the resolved path is printed.
- The `chmod` repairs are executed as printed on the host path (root helper for `sudo`); the next snapshot succeeds.
- Foreign owner without owner bits: `chown -h` followed by the `chmod` of the same row. `-R` occurs in none of these texts.

## `check()` (unit)

Returns the guards "store protection" and "archive permissions". With `caller_refused = true`, "archive permissions" is missing from the list and "store protection" is unchanged, also when the caller has the ID of `owner` (D-090). Reads only: tree equal before and after a call. The same call gives the same names in plan, after creation and before the rename.
