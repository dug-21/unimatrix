# C1 T1 job graph: test plan

Files: `t1-jobs.yml`, `t1-registry.json`. Risks: R-02, R-13, R-14, R-18, R-23. ACs: 01, 02, 03, 05, 14, 18.

There is no selftest that parses the workflow (#6221). The registry side is L; the workflow side is proven by real runs and one inspection.

## Selftests (`registry.test.js`)

| ID | Case | Assert |
|---|---|---|
| JG-1 | Size | 33 job ids, 45 cells; 14 gating and 1 report-only cells with `os` `ubuntu-22.04-arm` |
| JG-2 | arm64 ids | Exactly the 11 ids of the brief end in `-arm64`; each is `gating`; every cell of them has `os` `ubuntu-22.04-arm`; no other id except `latency` has an arm64 cell (AC-03) |
| JG-3 | Counterparts | Each `-arm64` id without the suffix is a registry id, and its set of `node` values equals that of the counterpart's Linux cells |
| JG-4 | Node values | Every non-null `node` is `22` or `24`; single pins are `24`; `latency` is `22`, three cells (AC-14) |
| WG-03 | Modes | `CLIENT_JOBS` holds the three `-arm64` ids; their cells and the arm64 `latency` cell have `["local","remote"]` |
| WG-03a | Control | A `CLIENT_JOBS` id missing from the registry fails and is named. Today it would be ignored |
| WG-02 | macOS cells | Legs 22 and 24 as in macos-workflow |

## Inspection at Gate 3b (CHK)

For each of the 11 jobs, against its x64 job:
- `steps: *<own x64 id>-steps`, not another suite's alias; no merge key, no alias of a single step.
- Same scope condition, `timeout-minutes` and strategy; `runs-on` or `matrix.os` is `ubuntu-22.04-arm`.
- `needs` is `[scope, build-arm64]` for the six consumers, `[scope]` for the others.
- `t1-verdict.needs` holds all 11; `latency` is not in it.
- Outputs `cache-hit` on both builds; `full-proof` from `steps.scope.outputs.run` on both `negative-proof` jobs.
- `T1_GRAPH: 'true'` once, in the workflow `env`, overridden by no job.
- `persist-credentials: false` in every checkout, permissions still `contents: read`, no secret, no new `${{` inside `run:`, no new action pin.
- `t1-pr.yml` calls the same `t1-jobs.yml` (R-23).
- No use of `t1-server-linux-x64`, `t1-rust-test-junit` or `t1-infra-smoke` without a suffix in workflows, scripts, docs or protocols. Hits in `product/features/nan-025/**` are history.

## Real runs

| Check | Run | Expected |
|---|---|---|
| Alias accepted in a called workflow | DRY | `rust-test` and `rust-test-alias` run the same steps; both `provision` outputs set; both reports exist. **Must pass before commit C**; otherwise stop and return to #6221 |
| Same steps | DEL | Step names and `just` commands in each arm64 log equal the x64 log |
| Cells | DEL | `just t1-evidence` exit 0 with 45 rows. x64 and Windows cells equal those of the base commit, minus the six dropped ones, pins at 24 |
| Artifacts | DEL | `gh run download`: `t1-server-linux-*`, `t1-rust-test-junit-*`, `t1-infra-smoke-*`, each `-X64` and `-ARM64`, non-empty. `file` shows x86-64 and aarch64 ELF |
| Skipped graph | K5 | All 11 jobs and `latency` skipped |

## Edge cases

- `build-arm64` red: only its six consumers are skipped, x64 results are complete (K4).
- An unexpanded skipped matrix job is listed once and maps by id (RR-09 with the new jobs).
