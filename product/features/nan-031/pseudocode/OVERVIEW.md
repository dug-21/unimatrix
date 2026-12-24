# nan-031 Pseudocode: Overview

Binding order on conflict: DECISIONS.md > ADRs (Unimatrix) > ARCHITECTURE.md > SPECIFICATION.md > this pseudocode. "ARCH n" is an ARCHITECTURE section.

## Components, files, language, steps

"Step" is the build order of ARCH 3.

| ID | File | Step | Language | Owns |
|---|---|---|---|---|
| C6 | provisioning.md | 1 (pin, then cache output); 2 (prune, after C1) | YAML, shell | `t1-provision/action.yml`, `scripts/ci/noncode-prune.sh` |
| C7 | platform-declaration.md | 1 | JS | `lib/platform-modes.js`, 7 callers, parity tests |
| C9 | uds-test-clock.md | 1 | JS | `test/helpers/uds-clock.js`, its use in UDS suites |
| C10 | pipeline-e2e-setup.md | 1 | Rust | `crates/unimatrix-server/tests/pipeline_*`, size baseline |
| C11 | state-test-carry-in.md | 1 | JS | `test/hook-client/state.test.js` |
| C1 | scope-classifier.md | 2, after `t1-runs.js` | shell, JS (tests) | `change-base.sh`, `t1-scope.sh`, `noncode-paths.txt`, `negative-proof-scope.sh`, `scope.test.js`, `ci-pr.sh` row |
| C8 | suite-modes-runner.md | 2, after C7 | JS | `run-hook-client.js`, `suite-modes.js`, `linux-local.js`, mode line in 97 files |
| C2 | workflow-graph.md | 3 | YAML, JSON, just | `t1.yml`, `t1-pr.yml`, `t1-jobs.yml`, `t1-registry.json`, `justfile`, evidence fixture |
| C3 | verdict-contract.md | 3 | JS, shell | `t1-verdict.js`, `gate-lib.{js,sh}`, `one-method-guard.js` |
| C5 | macos-workflow.md | 3 | YAML, JS, shell | `t1-macos.yml`, `t1-macos.js`, `t1-macos-leg.sh` |
| C4 | run-readers.md | 2 (`t1-runs.js`, first); 4 (rest) | JS, shell, Markdown | `t1-runs.js`, `t1-evidence.js`, `t1-main-status.js`, `t1-range.sh`, `ci-machinery.sh`, six process files |

## Build order

1. C6 pin, then C6 cache output; C11, C9, C10, C7. Independent.
2. `t1-runs.js`: pure move of `select` and `classifyJobs`, plus `T1_MAIN`. Then C1. Then the C6 prune and C8.
3. C2 + C3 + C5 as **one change with one owner**, including `t1-registry.json` and the evidence fixture. The test that pins the four `main` places lands here, when all four exist. The fixture is adjusted by hand and labelled synthetic.
4. The rest of C4, including `runKind`, `t1-main-status` and the process files. Same PR as the gate.
5. Push, capture the real full-run fixture, commit, push again. The skip fixture is captured in stand-in step 3a.

**Do not push between steps 2 and 3.** Until step 3 moves it, `one-method-guard` runs in `ci-selftest`, after the prune has deleted files it reads, and exits 2.

The `justfile` is touched by several components. Each file lists its recipes; add a recipe with the script it runs (`t1-prune-noncode` in step 2).

## Work outside the code components

| Work | Owner | Rule |
|---|---|---|
| Six process files | C4 implementer, step 4 | Copy the text of the brief, "Process File Edits", verbatim (D-042) |
| `testing/canary-evidence.md` | `uni-tester`, Stage 3c | Expected marker written before each push; run IDs and observed markers after |

## Data flow

```
event env (T1_EVENT, T1_REF, T1_BEFORE)
  -> change_base -> CB_KIND/CB_BASE/CB_REASON
  -> classify_range (ALWAYS_CODE, then allowlist) -> t1-scope outputs code/base/reason
one-method-guard -> output guard
scope outputs -> job `if` on every gate; -> needs -> t1-verdict
t1-provision rust-cache-hit -> build output cache-hit -> needs -> t1-verdict -> t1-gates.json (artifact t1-gates)
t1-evidence: ci-machinery.sh line; run list; job list -> runKind; full -> classifyJobs; skip -> t1-gates.json + local t1-scope
t1-main-status: run list on T1_MAIN; runKind; t1-range.sh
t1-macos.yml: scope -> macos-remote legs -> macos-status -> t1-macos-status.json -> just t1-macos-status
lib/platform-modes.js -> client callers, linux-local.js, suite runner, registry `modes` check
```

## Shared types

- **`CB_KIND`**: `base` (`CB_BASE` is a commit), `none` (dispatch), `unresolved` (`CB_REASON` says why).
- **`t1-registry.json` v2**: `{version:2, jobs:[{id, mode, cells:[{os, node, modes?}]}], macos:{workflow, job, cells}}`; `mode` is `scope`, `gating`, `warn` or `report-only`.
- **`t1-gates.json` v2**: `{version:2, outcome:"full"|"scope-skip"|"fail", sha, run_id, event, scope:{result, code, base, reason, guard}, cache:"warm"|"cold"|"unknown", gates:[{name, result, mode}]}`.
- **`t1-macos-status.json`**: `{version:1, macos_run_id, attempt, sha, event, ref, finished_at, scope:"code"|"non-code"|"unknown", outcome:"passed"|"failed"|"missing", reason, legs:[{node, suite, outcome:"success"|"failure"|"not-run"}]}`.
- **Exit contract**: 0 PASS/WARN, 1 FAIL, 2 ERROR, 3 SCOPE-SKIP (readers `t1-evidence` and `t1-macos-status` only). Last stdout line is the `T1-GATE` marker.

## Rules for every component

1. **File names are untrusted.** Pass them NUL-separated. Print them only through `esc_path` (bash) or `escName` (JS), which turn control characters into visible text and then apply `gh_escape`. `gh_escape` alone does not stop a newline from forging a marker. Never write a name to `$GITHUB_OUTPUT`.
2. Selftests spawning a script delete `GITHUB_OUTPUT`, `GITHUB_STEP_SUMMARY`, `GITHUB_ENV`, `T1_EVENT`, `T1_REF`, `T1_BEFORE`, `T1_DEADLINE_EPOCH_MS` from the child env. In CI these are set and would leak into the real job.
3. Test fixtures take the main branch name from `T1_MAIN` (`t1-runs.js`), never a literal. Only the pinning test holds the literal.
4. `change-base.sh`, `noncode-prune.sh`, `t1-macos-leg.sh`: bash 3.2. No `mapfile`, no associative arrays, and no `"${a[@]}"` on a possibly empty array under `set -u`.
5. No `${{` inside `run:`; each step is `run: just <recipe>`.
6. Internal helpers named here but not in ARCH 11 (`classify_range`, `missing_entries`, and similar) are private to the feature, not new contracts.

## Open points

None. Settled in ARCHITECTURE and DECISIONS D-044 to D-047. Unproven until a real fork PR: the fork evidence path (D-047, E4).
