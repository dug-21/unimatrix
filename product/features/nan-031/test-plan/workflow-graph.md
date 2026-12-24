# C2 workflow-graph — Test Plan

Covers R-09, R-17, R-19, R-23, R-24, R-25; AC-02, 03, 08, 12, 18, 19. Files: `t1.yml`, `t1-pr.yml`, `t1-jobs.yml`, `t1-registry.json`, `justfile`.

nan-025 ADR-010 (#6078) allows no YAML parser and no workflow-lint selftest. Workflow shape is therefore proven by real runs and one-time CHK commands. Two selftests are mandated by later ADRs: the main-name pin (#6105) and registry modes against the declaration (#6071).

## Contract between workflow, registry and verdict

- WG-01 (R, FB-1): `needs` keys equal the registry; every cell maps to exactly one job; no unmapped `t1 /` job; no macOS cell.
- WG-02 (L, `registry.test.js`): registry `version` is 2; `scope` has mode `scope`; no `macos-*` cell under `jobs`; `macos` has `workflow`, `job`, `cells`, each cell `{os, node, modes, suites}`; every mode is known. Suites are `node-hook-client` and `node-package` on all four versions, `node-wiring-e2e` on 20 and 24, `latency` on 22.
- WG-03 (L): each Node client cell has `modes` equal to `PLATFORM_MODES` for its OS. Controls: a copy with `local` on `windows-latest` fails, and a changed declaration with an unchanged registry fails, each naming the cell (AC-11).
- WG-04 (R): the full-run fixture is recaptured from FB-1 after the graph change. Its job count equals the registry cell count (existing E-1).

## Main-branch name pin (ADR-010)

- WG-05 (L, `scope.test.js`): the expected name is **one** literal in **one** test file. It matches `T1_MAIN` in `change-base.sh`, `T1_MAIN` in `t1-runs.js`, and every use in the `concurrency` blocks of `t1.yml` and `t1-macos.yml`.
- WG-06 (L): on copies, changing any one use fails, including only `group` and only `cancel-in-progress` within a block. A missing or duplicated constant also fails.
- WG-07 (REV): search `scripts/ci/**`, `.github/**` and `justfile` for `main` as a branch. The only other uses are the size ratchet and the `pull_request` triggers.

## Scope job and conditions

- WG-08 (CAN-4): with a crashing classifier the guard step still runs (`if: always()`).
- WG-09 (CHK): every job in `t1-jobs.yml` other than `scope` and `t1-verdict` needs `scope` and has the `code == 'true'` condition, `latency` included. STEP 3 is the real proof.
- WG-10 (CHK): every job in `t1-jobs.yml` and `t1-macos.yml` has `timeout-minutes`, equal to the ARCHITECTURE section 8 table and at most 30. A caller job that only `uses:` a workflow cannot set one; list it as such.
- WG-11 (CHK/REV): no `${{` in a `run:`, no `secrets.`, no `pull_request_target`, no `paths-ignore`; `contents: read` in all four files; steps are `run: just <recipe>`; both scope jobs use `fetch-depth: 0` and pass the same three `T1_*` variables; both uploads set `overwrite: true`.

WG-10 and MW-26 are the AC-18 timeout and step-limit proof (D-046): one-time Stage 3c commands on the merge candidate, with command **and output pasted into RISK-COVERAGE-REPORT.md**. A short `python3` + `yaml` command is enough. Do not commit it or turn it into a selftest. Repeat it if a workflow file changes afterwards. Accepted cost, to be stated in the report: a timeout removed later is not caught. The rest of AC-18 stays automated or real: deadline fixtures RN-05 to RN-09 and MW-23 to MW-25, and hung-file canary CAN-5.

## Budget (AC-12)

- WG-12 (R, FB-2): from the run's `run_started_at` to the `t1-verdict` job's `completed_at`: at most 15 min, `cache` = `warm` in `t1-gates.json`, `negative-proof` really ran (`run=true`). Record scope-job time including queue.
- WG-13 (R): cold runs recorded in a separate table, not judged.

## Main grouping (AC-08)

STEP 5 and STEP 6 only. A branch run cannot prove it. On the feature branch, a newer push still cancels the older run (record one instance if it occurs).

## Recipes

- WG-14 (L): through `just`, exits 1, 2 and 3 of a reader reach the caller unchanged.
- WG-15 (L): `just ci-pr` still runs `one-method-guard` (stub `just`, assert the call list).
- WG-16 (REV): `t1-range.sh` and `ci-machinery.sh` have no recipe, and no workflow calls `t1-range.sh` (FR-10).

## Stand-in review

R-23 byte check, R-24 freshness and R-25 cleanup are in OVERVIEW, Stand-in main.
