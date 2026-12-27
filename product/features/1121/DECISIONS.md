# Decision Register — bugfix-1121 (bundles #1122, #1123, #1131)

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Session scope | One bugfix session for #1121, #1122, #1123, #1131 in worktree `.claude/worktrees/bugfix-1121`, branch `bugfix/1121-purge-safety` | human | — | Requested at kickoff |
| D-H01 | diagnosis | Approve diagnosis + design (F1–F10, purge order) | Approved | human | — | H1/H2/H4 checkpoint |
| D-H02 | diagnosis | Container purge procedure change (purge refused while served; delete→restart→purge) | Accept; document + release notes | human | — | — |
| D-H03 | diagnosis | Boot with missing store | Skip with ERROR if ≥1 project loads; fail if none | human | — | — |
| D-H04 | diagnosis | Plain delete removes stanza | Yes; message that slug is served until restart | human | — | — |
| D-H05 | diagnosis | Refuse all 16-hex slugs | Yes, in register and purge only | human | — | — |
| D-H06 | diagnosis | Close #1113 in this PR | Yes; umask test covers register and delete | human | — | — |
| D-H07 | diagnosis | F10 (local reader can hold slug lock, blocking purge) | Accept | human | — | Requires existing local read access; blocks purge only |
| D-H08 | diagnosis | Product-review additions 1–4 | Include all four | human | — | — |
| D-H09 | diagnosis | Follow-ups | File /health skipped-slugs and register/import slug-lock issues; label goal:personal-cloud on #1121/#1122/#1123/#1131 | human | — | — |
| D-H10 | diagnosis | Base | Rebase onto latest origin/main (37413850) before fixes; re-verify diagnosis against #1099 vector changes | human | — | — |
| D-H11 | fix | #1113 owner comment: model dir `{data_dir}/.cache` world-writable under umask 0000 | Add model download permissions fix to this PR; close #1113 | human | #1113 issuecomment-8067479190 | Same root cause; model-swap risk |
| D-H12 | fix | Pre-existing world-writable model cache (ensure_model/ensure_nli_model skip existing files) | (a) Detect at load and WARN naming remedy (delete cache, re-download; chmod alone insufficient); document in docs + release notes | human | D-H11 | Covers already-exposed hosts; contract change = one WARN line |
| D-H13 | fix | `project register` under umask 0000 creates ~/.unimatrix, {slug}/, vector/ dirs 0777; as root, store dirs + unimatrix.db stay root-owned | Fix in this PR: create/enforce dirs without group/world write; hand ownership to data-dir owner when run as root; tests; re-run gates + T1 | human | D-H11 | Otherwise #1113 config fix bypassable by file replacement |
| D-H14 | fix | `import --slug` (and other creation paths) write files with umask 0000 | (a) Binary ORs 022 into umask at startup. Constraint: manual edits of per-project config.toml by the primary user (e.g. non-standard categories) must remain possible — no CLI path exists today | human | D-H13 | Closes umask gaps at the source; manual project config edit is the only current path |
| D-H15 | fix | F1 (D-H01) 0600 config.toml blocks D-H14 hand-edit constraint (docker cp round-trip, different host UID read) | Revises D-H01/F1: both config.toml files written 0644, same owner rule; tokens.json stays 0600 | human | D-H01, D-H14 | Keeps #1113 fixed (no other-write); restores hand-edit path |
| D-H16 | pr-review | Security finding 2 (chmod paths follow symlinks; root model-download chmod'd dir outside cache) | Fix in this rework | human | PR #1153 security review | Same code as finding 1 fix |
| D-H17 | pr-review | Security finding 3 (pre-existing 0666 store files from old import not corrected/reported; contradicts ADR #6246) | Fix in this rework: detect/warn or tighten on load, consistent with D-H12 | human | ADR #6246, D-H12 | Restores ADR invariant |
| D-H18 | pr-review | Hard link in hf-hub cache to a private file still passes finding-1 guard | Accept; record as known limit in ADR | human | — | Cannot reach 0700 data dir; fs.protected_hardlinks=1; link-count check would refuse hard-linked cache copies |
| D-019 | gate | T1 run 52004967031 red on 5a663f03: windows/node24 wiring-e2e "home containing a space" (cannot reach stub); branch changes nothing under packages/, scripts/, .github/ | Rerun failed job for evidence; gate = fully green T1 on final HEAD; red run kept in gate report unclassified; recurrence escalates; no quarantine | uni-zero-bugfix | uni-primary-authority Authority Matrix (H8 excludes rerun; classification left to human) | Rerun is evidence, not waiver |
| D-H19 | pr-review | Boot silently corrects 0777 ~/.unimatrix and {data_dir}/vector to 0755 with no WARN (operator never learns of exposure) | Accept as known limit (ADR #6256); file follow-up issue | human | ADR #6256 | Fix needs logging moved past tracing setup in oversized main.rs |
| D-020 | merge | Source for D-019 (independence check) | D-019 unchanged; source is ADR-014 (#6228) — rerun non-evidential run, latest attempt per job, pre-existing needs human. Final HEAD 4cf1f03a has its own T1 PASS (run 52015063288) | uni-zero-bugfix | ADR #6228, D-019 | Independence check: CONCUR, cite #6228 |
| D-H20 | merge | Merge PR #1153 | Merge | human | — | H6 |
