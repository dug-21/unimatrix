# vnc-051-agent-12-docs report (C11 docs)

## Files modified (not committed)

- `docs/client-setup.md`: root-owned store paragraph repaired with `chown -hR` only (D-084); new section "Snapshots of a project" before "Host token" with seven smoke-marked blocks (`snapshot`, `dry-run`, `repair-dir`, `repair-mode`, `repair-store`, `delete-snapshot`, `delete-partial`); no `docker cp` in the section.
- `README.md`: backup section and `export`/`import` rows give base `$HOME/.unimatrix`, not `--project-dir`; `snapshot` row covers `--slug`, fixed location, `--out` conflict, `--dry-run`, index warnings, `--out` no longer "(required)".
- `docs/testing/eval-harness.md`: `/tmp/eval` replaced by `$HOME/unimatrix-eval` (mkdir -p -m 700); delete note; Step 1 text on `--out` refusal, failed-run cleanup, index warnings, `--slug`.
- `docs/testing/eval-two-corpus-model.md`, `docs/testing/eval-odometer.md`, `product/test/ass-098/README.md`: shared paths replaced; delete note added.
- `CHANGELOG.md` `[Unreleased]`: Added (`--slug`, `--dry-run`), Changed (`--out` refusal #1194, 0600, index warning), Fixes (#1204, export/import help texts).

## AC checklist

- AC-23 (client-setup, one check per item): items 1-20 of test-plan/docs.md covered. Item 14 done (`chown -hR` only; no `project delete`/`project register` as repair). Item 20 done (no `docker cp` in section).
- AC-24 (README, help): README done. CLI help checked against `unimatrix snapshot --help`; `export`/`import` help texts are in `main.rs` and were not edited (outside allowed files). The help text still says base from `--project-dir` in `main.rs` (see issues).
- AC-25 (eval docs): grep for `/tmp/eval` and `/var/tmp/rqa` over `docs/`, `README.md`, `product/test/ass-098/README.md` returns 0 hits. Each file tells the reader to delete `$SNAP_DIR`.
- AC-26 (CHANGELOG): `[Unreleased]` entries present. PR text (closes #1245, #1194, #1204; refs #1190) is for the PR, not written here.

## Issues

1. Commands in the new client-setup section and in eval docs were not executed. Verification was by reading the implemented texts and `snapshot --help`. The container smoke (`just docker-smoke`) is the executable check.
2. `main.rs` export/import help still says the base is derived from `--project-dir` (AC-24 requires the correction). Outside this agent's edit set; needs the C1 owner.
3. `docs/client-setup.md` snapshot section says the image has no `rm` and uses busybox; `busybox rm` availability is not verified outside the smoke.
4. Repair wording in the section follows spec AC-23 and the printed repair forms (`guards`/`refusals`); exact printed text was not diffed.
5. CHANGELOG `#1204` line describes the error as naming the missing target; exact error text not diffed against `state_dirs.rs`.

## Unimatrix entries consulted

#6521 (ADR-001, archive location, `--project-dir` selects nothing), #6536 (ADR-006, dry run). Briefing returned the others; none bore on docs text.

Unimatrix entries consulted: #6521, #6536

## Knowledge Stewardship

Queried: `context_briefing` (task: C11 docs for snapshot --slug, feature vnc-051); returned #6521 and #6536 as relevant; no `context_get` calls.
Stored: nothing. Documentation agent; no entries written.
