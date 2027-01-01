# Test Plan: C11 docs

Risk: R-20. ACs: 23 to 26. Review and grep in Stage 3c. No Rust test reads these files: T1 deletes `docs/testing/**` before every gate (`scripts/ci/noncode-paths.txt`).

## `docs/client-setup.md` (AC-23): one check per item

1. The command, beside the other operator commands; the dry run (AC-24)
2. NFR-07 sensitivity
3. Delete snapshots after use; nothing is pruned; shared disk space
4. Included in `/data` backups
5. Snapshots stay after `project delete --purge`
6. File ownership on a bind mount
7. Index limits; restart the server before an eval baseline (GH #1246)
8. Who may run it (D-039)
9. Free space needed, and the refusal, for `--slug` and `--out` (D-038, D-110)
10. Repair: unreadable directory under the store base (D-036)
11. Repair: archive that others can write to (D-041)
12. Repair: archive that the server's user cannot write to (D-050) or read (D-059)
13. Repair `chown -hR` for different owners (D-064)
14. `chown -hR` on the store directory is the only repair for a root-owned store. `project delete` and `project register` do not appear as a repair (D-084). Existing text that says data and tokens are kept after `project delete` is unchanged (`git diff`)
15. Meaning of "could not be verified" (D-053)
16. `.partial` directories may be deleted when no snapshot is running
17. busybox command that deletes snapshots and `.partial` directories; it names one slug directory, never `/data` or `.unimatrix`
18. An eval baseline for a project with its own `config.toml` needs a matching profile
19. The index comparison does not prove that index and database belong together
20. No `docker cp` in the snapshot section

The repairs in the docs equal the ones the command prints. The docs do not promise a command for every refusal: outside the store base and `archive`, or if one of these is itself a link or the `HOME` path contains one, the error has only path and cause (D-089, D-098, D-116). They say so where the repairs are listed, and recommend a bind mount in place of a link for another disk. The smoke executes the documented commands (container-proof.md, S-12).

## `README.md` and help (AC-24)

README: `--slug`, location, conflict with `--out`, `--dry-run`. Backup section and rows for `export` and `import`: base from `HOME`, not from `--project-dir`. Help texts: tested in cli-dispatch.md.

## Eval docs (AC-25)

```
grep -rn "/tmp/eval\|/var/tmp/rqa" docs/testing/eval-harness.md docs/testing/eval-two-corpus-model.md docs/testing/eval-odometer.md product/test/ass-098/README.md
```

No hit. Then a second search over all of `docs/` and `README.md`, to find copies in other files. Each file tells the reader to delete snapshot directories afterwards. The replacement is a private directory: `"$HOME/unimatrix-eval"` made with `mkdir -p -m 700` as in the pseudocode, or one from `mktemp -d`. The same one in every example, also for `--configs`.

## `CHANGELOG.md` and PR (AC-26)

`[Unreleased]` has the entry for `--slug` and `--dry-run`, and the note that `--out` refuses anything that exists. PR: `Closes #1245`, `#1194`, `#1204`; `Refs #1190` without a closing word.
