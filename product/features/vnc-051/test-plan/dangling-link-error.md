# Test Plan: C10 dangling-link-error (GH #1204)

Files: `unimatrix-engine/src/state_dirs.rs` tests, CLI in `tests/snapshot_slug_cli.rs`. Risk: R-15 (High). ACs: 20, 40. B-10.

## `missing_link_target` (unit)

| Path | Result |
|---|---|
| Missing; real directory; valid link; link to a file | `None` |
| Dangling link, absolute and relative; chain that ends in a missing target | `Some`, text names the path and says that the target is missing |
| Link loop | Not reported as a missing target |

The error kind equals the kind that `create` returned before the change. Read it from the old code first and assert it as a constant.

## `ensure_data_directory` is otherwise unchanged (AC-40, R-15.1)

One test with four states of `vector`; result, created entries and modes are compared with the values before the change:

| `vector` | Result |
|---|---|
| Real directory | `Ok`; only group and other write bits are removed (0777 becomes 0755), the other bits stay |
| Link to a directory | `Ok`, link stays a link |
| Missing | `Ok`, created with 0755 minus the umask (`state_dirs::create`), not 0700. Umask 022 gives 0755. No group or other write bit under any umask |
| Dangling link | `Err` as before; only the text is new; target not created |

The four existing tests in the file pass without a change. A dangling data directory (not `vector`) gives the new text too.

## CLI (AC-20, B-10)

| Command | Store with the dangling `vector` |
|---|---|
| `export`, `health` | Hash store |
| `snapshot --out <path>` | Hash store; nothing at `<path>`, no `vector/` beside it |
| `snapshot --slug <slug>`, both forms | Slug store; tree equal; not read as "no index" |

Each: exit 1, link path and "target" with "missing" in stderr. Success twin: create the target, run again.

## Hostile target name (AC-51, D-122, CLI)

`<store>/vector` is a dangling link whose target name holds ESC, BEL, newlines and a fake `to repair it, run` / `sudo ...` block.

| Form | Assertion |
|---|---|
| `snapshot --slug <slug>` (stderr), `--dry-run` (stdout and stderr) | Exit 1. No control character in the output except the newlines of the text itself. No line starts, after spaces, with the planted text. The target appears once, escaped as `quote()` does (store-protection.md, "Repair text"). Tree unchanged |
| Twin: target with a plain name | Path and target readable, "missing" in the text |

The same for a control character in a link that leads to the missing target through a relative path.

Unit, `test_missing_link_target_escapes_hostile_names`: control characters in the target and in the link's own name, and a target with `'`, in `missing_link_target` and in `create`: both names are printed in the form of `quote()`.

Server start: `serve` with a dangling `vector` fails as before with the new text (`tests/state_dir_boot_warnings.rs` has the pattern for a boot that stops early).
