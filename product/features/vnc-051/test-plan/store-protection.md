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
| Store base itself unreadable (0300) | Base named, `chmod u+rx` (a real directory at its configured path is inside the limit, ADR #6554) |
| **AC-46, D-089:** `vector` of the source, and of another store, links to an unreadable directory outside the store base and `archive` | Refused in both forms; that resolved path and the system error; no `chown`, `chmod`, `sudo` or `busybox`; nothing created |
| Store in the base that links to such a directory | Same |
| `vector` links to an unreadable directory of another store inside the base | Repair with the resolved path |
| **D-098:** the store base is a link to another disk; an unreadable store in it, and the unreadable base itself | Refused in both forms, path and system error, no command. Success twin: same linked base, all readable: snapshot succeeds |
| **D-098:** `archive` is a link to a directory of another user or with mode 0777, for example a stand-in for a system directory | Refused as a link (rule 1), no command, target unchanged |
| **D-116:** `HOME` is a link to a real directory, and `HOME` lies below a linked parent; `archive` with mode 0775, and an unreadable store in a real base | Refused in both forms, path and cause, none of `chown`, `chmod`, `sudo`, `busybox`; nothing created. Twins: same tree with the link-free `HOME`: the command is printed; linked `HOME`, nothing wrong: snapshot succeeds |
| Plain file `<base>/<slug>` | "no store found" |
| Link loop at the source's `unimatrix.db` | Path and system error, no repair |
| **D-076, R-13.11:** link in another store to a name of more than 255 bytes | Refused in both forms, path and system error, no repair, nothing created |

## Repair text (unit and CLI: R-13.2, R-13.6)

- `repair(dir, base, commands)` gives a command only for a directory that, resolved, is or lies under `<HOME>/.unimatrix` or `<HOME>/archive`. Neither of these may be a link (D-089, D-098). If any component of the `HOME` path is a link, there is no command at all (D-116).

| `dir` | Result |
|---|---|
| Base, `archive`, anything under them; a link that resolves into them; `HOME` path without links | `Some`, resolved path |
| The same directories, with a link as the last component of `HOME`, and as a parent component (D-116); also a `HOME` path with `..` (ADR #6554) | `None` |
| `HOME`; `/etc`; a sibling such as `<HOME>/archive-old` or `<HOME>/.unimatrix2` (compared by component, not by text) | `None` |
| A link inside the base that leads outside | `None` |
| **Base is a link** (another disk, a system directory): the base and any directory in it | `None` |
| **`archive` is a link**: `archive` and any directory below its target | `None` |
| Base is a link, `archive` a real directory with mode 0775 | `Some` for `archive`: one linked limit does not remove the other |

- `Some` text: one directory, host form with `sudo` and container form; no word that suggests deletion.
- Quoting: directory names with a space, `'`, `"`, `$(x)`, newline and an escape character. Run the printed line with **bash** (D-097; `$'...'` is not POSIX `sh`) and a stub `chown`/`chmod` that logs its arguments: exactly one argument, equal to the path. No raw control character reaches the terminal. The busybox shell is covered by container-proof.md, S-12.
- Characters of FR-40 (AC-51, D-132, D-133, D-136, D-138), `test_quote_hides_nothing_and_stays_correct` (unit, engine): each character of every range, in a name that also has `'`, `\`, a digit after it and two spaces. `quote` gives an ASCII `$'...'` word, bash reads the same name back, and `escape` gives octal. Ordinary non-ASCII names and runs of spaces stay as they are (accepted, D-132).
- `escape` (unit, engine): exact output for mixed text; plain text, also with `\` and `'`, unchanged; bytes that are not UTF-8 become octal (D-135).
- `test_printed_commands_survive_hostile_names` also has names with characters of D-132, D-133, D-136 and D-138: the text is ASCII, and the command gets exactly the path.
- Permission refusals name only the missing permissions (D-097): 0500 "write to", 0300 "read", 0600 "search", and no other.
- Reached through a link: the resolved path is printed.
- The `chmod` repairs are executed as printed on the host path (root helper for `sudo`); the next snapshot succeeds.
- Foreign owner without owner bits: `chown -h` followed by the `chmod` of the same row. `-R` occurs in none of these texts.

## `check()` (unit)

Returns the guards "store protection" and "archive permissions". With `caller_refused = true`, "archive permissions" is missing from the list and "store protection" is unchanged, also when the caller has the ID of `owner` (D-090). A target path that cannot be resolved, while nothing else was refused, is a refusal of "store protection" (D-097, D-076): use a name of more than 255 bytes in a fixed `ArchivePaths`. The exception is a caller who cannot search `archive`: "not determined" (server-user.md, row 3; store row `archive` 0600). Reads only: tree equal before and after a call. The same call gives the same names in plan, after creation and before the rename.

## What was written (D-096)

- A guard's own text never says "nothing was written"; the caller adds the outcome, once.
- Refused in the plan, both forms: "nothing was written", and the tree is equal.
- Refused by the second or third check: not "nothing was written". The text says that the `.partial` directory was removed, and it is gone. If the cleanup fails (parent made read-only in the hook), the text names the path that is left, and it exists. Driven through `Env` in `slug_tests.rs`, see `test_guard_runs_after_creation_and_before_rename`.
