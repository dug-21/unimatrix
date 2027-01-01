# C11 docs

No code. Each item is one checkable statement (AC-23 to AC-26).

## `docs/client-setup.md`

New section "### Snapshots of a project" with the operator commands, after "Tokens and `project delete`". Use the page's placeholders `<container>`, `<volume>`, `<slug>`. The commands must run as written (D-079); put an HTML comment `<!-- smoke:NAME -->` directly above each fenced block that the smoke extracts (`container-proof.md`).

| Block | Command |
|---|---|
| `snapshot` | `docker exec <container> unimatrix --project-dir /data snapshot --slug <slug>` |
| `dry-run` | the same with `--dry-run` |
| `repair-dir` | `docker run --rm -v <volume>:/data busybox chown -h 65532:65532 '<directory>'` |
| `repair-mode` | `... busybox chmod go-w '<directory>'`; name the `u+rx` and `u+rwx` forms in the text |
| `repair-store` | `... busybox chown -hR 65532:65532 /data/.unimatrix/<slug>` |
| `delete-snapshot` | `... busybox rm -r /data/archive/<slug>/<timestamp>` |
| `delete-partial` | `... busybox sh -c 'rm -r /data/archive/<slug>/*.partial'` |

Statements:

1. Location, one directory per run, path on stdout; `--project-dir` selects nothing; workstation: `~/archive/<slug>/`.
2. Sensitive: agent IDs, session IDs, full query history. Delete after use.
3. Nothing prunes the archive; it shares the disk with the live stores.
4. Snapshots are part of `/data` backups and remain after `project delete --purge`.
5. Bind mount: files belong to the server's user (UID 65532).
6. Who may run it: the server's user, or root, which continues as that user; others are refused.
7. Space for one full copy (database, WAL, index); refused if there is less or it cannot be determined.
8. Dry run: what it checks and does not check.
9. The command prints a repair only for the store base, `archive` and what is under them; for a directory elsewhere, reached through a link, it gives the path and the system error, and the operator decides (D-089). The same applies to everything behind a store base or `archive` that is itself a link (D-098), and to every directory if the path of `HOME` contains a link, for example `/home` -> `/usr/home` (D-116). Recommend a bind mount instead of a link for another disk (D-101), or `HOME` set to the path without links. Repairs: unreadable directory under `/data/.unimatrix`; archive writable by others; archive the server's user cannot write or read; `HOME` (the error names it, no command); different owners. The command prints the exact line; `<mount>` in it is the volume or host path.
10. Root-owned store: `chown -hR` on the store directory is the only repair given (D-084). `project delete` and `project register` are not mentioned as a repair.
11. Index: last saved state. Restart the server before a snapshot for an eval baseline (GH #1246). Meaning of the warnings: fewer entries searchable, could not be verified, no index.
12. The comparison does not prove that index and database belong together.
13. `.partial` directories are interrupted runs; delete them only when no snapshot is running.
14. An eval baseline for a project with its own `config.toml` needs a matching profile; the snapshot does not contain that file.
15. No `docker cp` instruction for snapshots.

Existing text to change (D-084): the paragraph "If `project register` was run as root with an older version ..." gives `project delete` plus `project register` as the repair of a root-owned store. Keep the symptom and the statement that data and client tokens are kept. Replace the two commands by `chown -hR` on the store directory and `docker start <container>`, as in block `repair-store`. Other text that says `project delete` keeps the data stays.

## `README.md`

- Backup section: the base is `$HOME/.unimatrix`, not derived from `--project-dir`. Also the line "check the slug and `--project-dir`" below the export example.
- Rows `export` and `import`: same correction.
- Row `snapshot`: `--slug`, fixed location, excludes `--out`, `--dry-run` (slug only); `--out` refuses anything that exists at the path; index warnings. `--out` is no longer "(required)": one of the two is.

## Eval docs

- `eval-harness.md`, `eval-two-corpus-model.md`: replace `/tmp/eval`; `eval-odometer.md`, `product/test/ass-098/README.md`: replace `/var/tmp/rqa`. Use a private parent, for example `"$HOME/unimatrix-eval"` made with `mkdir -p -m 700`, in every example, also `--configs` paths.
- Each file tells the reader to delete the snapshot directory afterwards.
- `eval-harness.md` Step 1: `--out` needs free space for one full copy (database, WAL, index) in its directory, and is refused if there is less or it cannot be determined; another directory is the way out (D-110). `--out` refuses existing paths; a failed run cleans up after itself, so "delete that directory and start again" goes. A damaged or partly searchable index gives a warning. Mention `--slug` for server projects.

## `CHANGELOG.md` `[Unreleased]`

- Added: `snapshot --slug` with `--dry-run` (#1245).
- Changed: `snapshot --out` refuses anything that exists at that path (#1194), and a directory without free space for one full copy (D-110); files are 0600; an unusable index gives a warning and an empty `vector/`.
- Fixed: dangling `vector` link is named in the error (#1204); `export --slug`/`import --slug` texts.

PR text: closes #1245, #1194, #1204; refs #1190.

## Checks

`/tmp/eval` and `/var/tmp/rqa` have no hits in the four files; no `docker cp` in the snapshot section; each statement above is present. `project register` does not appear in the repair of a root-owned store.
