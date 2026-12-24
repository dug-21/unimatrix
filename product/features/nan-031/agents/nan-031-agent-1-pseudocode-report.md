# Agent Report: nan-031-agent-1-pseudocode (uni-pseudocode, Stage 3a)

## Output

`pseudocode/OVERVIEW.md` and one file for each component: C1 `scope-classifier.md`, C2 `workflow-graph.md`, C3 `verdict-contract.md`, C4 `run-readers.md`, C5 `macos-workflow.md`, C6 `provisioning.md`, C7 `platform-declaration.md`, C8 `suite-modes-runner.md`, C9 `uds-test-clock.md`, C10 `pipeline-e2e-setup.md`, C11 `state-test-carry-in.md`.

## Updated after the architect's rulings and D-044 to D-047

| File | Change |
|---|---|
| OVERVIEW | Build order of ARCH 3, no push between steps 2 and 3, languages, owners, open points closed |
| run-readers | Fork exception follows the run's GitHub event; manifest `event` and 40-hex `sha` checked; `t1-runs.js` in two stages; process files owned by C4 |
| verdict-contract | `one-method-guard` prints hits through `escName`; `gh_escape` unchanged |
| workflow-graph, macos-workflow | No workflow-lint selftests; AC-18 checks are one-time Stage 3c commands; registry cells, `latency.json` and the superseded-run rule settled |
| suite-modes-runner | No `c14-opencode` exception |
| provisioning, scope-classifier | Prune after C1; `main` pin test in step 3 |

## Gate 3a rework (iteration 1)

| Finding | Fix |
|---|---|
| F-1 | `esc_path` replaces only control characters, exactly as `escName`; no `printf %q`. Function given in `scope-classifier.md` |
| F-2 | `macos-status` uses the default prune; only `scope` sets `'false'` in `t1-macos.yml` |
| F-3 | Rate tests take the test plan's names (PE-06 to PE-11); pure `missing_model_action(ci_set, model_present)` added |
| F-4 | No source requires a separate reason per case. Three reasons stay; the tester relaxes SC-22 |
| W-4 | UDS clock cases go in `transport-uds.test.js`; no new `local` file |

Found while comparing with the test plans, and fixed here: the macOS cancel reason now uses ARCH 2's words; `TIMEOUT` prints the actual limit; a second `restore()` does nothing. Left to the tester: RR-56, UC-08, PE-10.

## Choices to confirm

- The sources name no owner for `testing/canary-evidence.md`. OVERVIEW assigns it to `uni-tester` in Stage 3c.
- They name no owner for the six process files either. OVERVIEW assigns them to the C4 implementer; `test-plan/run-readers.md` also places them there.
- The two behaviour changes in `classifyJobs` are in step 4, because ARCH 3 makes step 2 a pure move.

## Not verified

- Only `esc_path` was executed: bash 5.2 against the JS rule, 173 names in three locales, no difference; bash 3.2.57 with `gh_escape` stubbed, expected text for every ASCII character and the Unicode cases. No other pseudocode, test, CI or `just` recipe was run.
- `gh_escape` itself on macOS (BSD `sed`) is not checked.
- Assumed GitHub behaviour: job names of skipped matrix jobs (stand-in step 3a shows them), and outputs of a failed scope job reaching the verdict (AC-19 canary shows it).
- The fork evidence path is unproven until a real fork PR (E4).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nan-031 ADRs, nan-025 T1 contract, node:test runner and gh CLI patterns
- Re-read for the rework: #6098, #6099
- Unimatrix entries consulted: #6071, #6072, #6077, #6078, #6086, #6088, #6094, #6098, #6099, #6101, #6103, #6105 in full; #6080, #4774, #4779, #5782, #6033 as search summaries only
- Deviations from established patterns: none
