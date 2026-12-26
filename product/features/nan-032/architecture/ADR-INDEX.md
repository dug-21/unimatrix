# ADR Index — nan-032

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List every ADR for this feature:**
`context_lookup({"category": "decision", "topic": "nan-032", "agent_id": "<your agent type>"})`

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 | 6221 | Separate `-arm64` jobs with aliased steps; runner check | Every gating arm64 suite is its own `<id>-arm64` job, Node suites included, sharing the x64 job's `steps` through a YAML alias; `latency` stays one job; every T1 job fails if its runner's architecture is not the registry's | active |
| ADR-002 | 6215 | A run is judged by its job results | None: the human declined it (D-028). The evidence rule stays as in nan-025 ADR-014 #6228: an unfinished run is not evidence, wait or re-run | withdrawn (deprecated, no successor) |
| ADR-003 | 6234 | Which refs save Rust caches | arm64 saves only the release-build Rust cache; `canary/*` branches and fork PRs save no Rust cache | active |
| ADR-004 | 6233 | PR caches deleted at PR close | A `pull_request: closed` workflow with `actions: write` runs base-branch code and deletes a same-repo PR's caches; skipped for fork PRs; no `pull_request_target` | active |

## Corrected during design

| ADR | Was | Now | Reason |
|-----|-----|-----|--------|
| ADR-001 | 6205 (then 6216) | 6221 | Risk strategy R-02: an `-arm64` job on an x64 runner passed unnoticed; runner check added. Alignment W-3: its reach outside T1 stated correctly |
| ADR-002 | 6206 | 6215 | Risk strategy R-05: a stale job list with only `latency` failed was accepted; new conditions and signature |
| ADR-002 | 6215 | — | Design review D-028: withdrawn. Do not implement; number not reused |
| ADR-003 | 6207 | 6234 | D-035: fork PRs save no Rust cache, because the clean-up workflow has no write token there |

## Corrected ADRs of other features

These belong to nan-025 and nan-031 and describe the state once nan-032 merges. The lookup above does not list them.

| ADR | Was | Now | Change |
|-----|-----|-----|--------|
| nan-025 ADR-004 | 6082 (then 6213, 6230) | 6232 | arm64 jobs in the T1 graph; Node 22 and 24, pins at 24; Python before ORT on arm64; `openssl` check with `scope`, `t1-verdict` and `macos-status` exempt (D-031, D-033) |
| nan-025 ADR-005 | 5986 | 6209 | One build job and one server artifact per architecture |
| nan-025 ADR-006 | 6005 (then 6210, 6231) | 6235 | Cache saving exceptions of ADR-003, clean-up at PR close (ADR-004); time limits referred to nan-031 ADR-008 (D-030) |
| nan-025 ADR-014 | 6113 (then 6214) | 6228 | arm64 rows; both fixtures recaptured when the job set changes; states that a waiting or cancelled report-only cell blocks evidence (D-028). Rule for unfinished runs unchanged. Wording shortened to fit the entry size limit |
| nan-031 ADR-001 | 6094 (then 6212) | 6227 | macOS legs 22 and 24, wiring suite on both |
| nan-031 ADR-006 | 6112 (then 6211) | 6225 | Rule unchanged (D-028). Two consequences added: runs are judged by the checkout's registry, and a run waiting for `latency` reads `running` |
| nan-031 ADR-008 | 6077 (then 6208) | 6229 | A run is warm only if both builds are warm (D-029); limit 15 min, or 20 min with the full `negative-proof`, and how a run records that (D-030) |

Checked, unchanged: nan-025 ADR-003 (#6080, T1 triggers; the clean-up workflow is outside T1), nan-025 ADR-010 (#6078, verdict contract), nan-025 ADR-012 (#6020, size limits), nan-031 ADR-004 (#6071, platform modes), nan-031 ADR-007 (#6086, time limits), nan-031 ADR-010 (#6105, stand-in main).

The rows for the corrected entries in `product/features/nan-025/architecture/ADR-INDEX.md` and `product/features/nan-031/architecture/ADR-INDEX.md` still show the old IDs. They resolve through `context_get`.
