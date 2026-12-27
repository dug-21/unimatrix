# ADR Index — nan-031

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List every ADR for this feature:**
`context_lookup({"category": "decision", "topic": "nan-031", "agent_id": "<your agent type>"})`

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 | 6094 | macOS arm64 in its own workflow | One arm64 job in `t1-macos.yml` with an always-run reporter; never part of the T1 run, so it cannot delay verdict or evidence. One bounded step per Node version; all limits fit the 30 min job limit | active |
| ADR-002 | 6343 | All-or-nothing scope from a fail-safe allowlist | Non-code only if a non-empty cumulative diff is fully allowlisted; any doubt runs everything. CI machinery is always code; an invalid allowlist line means code; guard runs in the scope job. Code that an earlier full run has proven skips every gate too (nan-033) | active (nan-033: #6101 → #6343) |
| ADR-003 | 6117 | Non-code paths removed before every gate | CI deletes allowlisted files first, so a gate that starts needing one by name fails in its own PR; it refuses (exit 2) an allowlist that matches a file under the code roots, and unless `CI=true` and `GITHUB_ACTIONS=true` | active |
| ADR-004 | 6071 | One platform-mode declaration | `lib/platform-modes.js` drives client refusals, test guards and the CI cell check; `shim-entry.js` stays literal, parity-tested | active |
| ADR-005 | 6072 | Suite mode declared in every Node test file | The runner selects by it; the audit checks it against local-only primitives and a reasoned exception table | active |
| ADR-006 | 6345 | `just t1-main-status` | "Is main green?" is answered from the newest full run, never by falling back to an older one, and only if no code changed after it. A shortened run is judged by its source run (nan-033) | active (nan-032: #6112 → #6225; nan-033: #6345) |
| ADR-007 | 6086 | Hung tests bounded per file and per job | Runner kills and names a file after 180 s; an optional deadline stops a whole suite run; every job sets `timeout-minutes`, at most 30 | active |
| ADR-008 | 6077 | Warm or cold run | Warm only if the `build` job's rust-cache reports an exact key hit; otherwise cold or unknown | active |
| ADR-009 | 6170 | Flaky tests controlled in test setup | Test clock for UDS success paths; each vector fixture is built once and its seeds verified in setup; a sampling check per fixture of 3 or more points (2,000 builds with varied filler points, fails at 0.5%) plus a 1,000-point reachability test; no production hook | active |
| ADR-010 | 6105 | Skip and main-push proof on a stand-in main | Proven before merge on a never-merged branch where only the name `main` is substituted; the name is a pinned constant and the product has no base override | active |

## Corrected during design and delivery

| ADR | Was | Now | Reason |
|-----|-----|-----|--------|
| ADR-001 | 6076 (then 6087) | 6094 | DD-4: step limits exceeded the job limit. D-028, D-034: decisions recorded |
| ADR-002 | 6069 (then 6085, 6089, 6097) | 6101 | DD-2, DD-5: allowlist could exempt its own PR; file format undefined. DD-6: claim about the prune narrowed. D-033: accepted residual and its control recorded. D-041: skip path is provable before merge |
| ADR-003 | 6070 (then 6090, 6091, 6099) | 6117 | DD-6: claim about the prune narrowed; check before deleting added. Citation of nan-025 ADR-004 made explicit; D-033 control recorded. D-057: guard also requires `GITHUB_ACTIONS=true` |
| ADR-006 | 6073 (then 6084, 6088) | 6112 | DD-1: green over an untested code commit. Gate 3b W-1: a proven skip also needs an agreeing `t1-gates.json` |
| ADR-007 | 6074 | 6086 | DD-4: suite deadline added |
| ADR-009 | 6075 (then 6092, 6093, 6096, 6098, 6115, 6162) | 6170 | W-2: rebuilds can hide a partial regression; claim corrected. D-036: loss-rate check added; 2-point fixtures never rebuilt. D-038: 5 builds in total. Stage 3c: only the first of two points is always found, the second is lost in 5.9% of builds. bugfix-1099 D-006: `hnsw_rs` 0.3.5 uses a fixed level seed, so rebuild loop removed, check input varied, limit lowered; filler noise 0.2 after the proof run |
| ADR-010 | 6100 (then 6102, 6104) | 6105 | Byte check limited to the substituted files; other uses of the name `main` listed. DD-8: run-grouping proof must fail under the old group. DD-9: repeat rule uses the always-code list |

DD-1 to DD-9 are listed in `RISK-TEST-STRATEGY.md`, W-2 in `ALIGNMENT-REPORT.md`. DD-3 needed no ADR change: nan-025 ADR-010 (#6078) and ADR-014 (#6113) already treat `latency` as report-only.

## Cross-feature corrections made in this pass

These describe the state once nan-031 merges, and say so. Their rows are in `product/features/nan-025/architecture/ADR-INDEX.md`.

| Entry | Action | Reason |
|-------|--------|--------|
| #6064 → #6082 (nan-025 ADR-004) | corrected | Intel macOS cells never shipped; macOS is arm64 and leaves the T1 graph (D-004, D-008, D-015, D-016). CODEOWNERS wording corrected |
| #6015 → #6078 (nan-025 ADR-010) | amended | Exit 3 and SCOPE-SKIP marker; closed verdict table; manifest and registry v2 (D-024) |
| #6048 → #6079 → #6095 → #6103 → #6113 (nan-025 ADR-014) | amended | Scope-skip handling in `t1-evidence`; macOS outside evidence; `CI machinery` line (D-033); skip fixture captured before merge (D-041); `t1-gates.json` must agree on full runs too (D-049); fork-PR SHA exception (D-047) |
| #6022 → #6080 (nan-025 ADR-003) | amended | `main` grouped by SHA; `t1-macos.yml` added |
| #6047 → #6081 (nan-025 ADR-011) | amended | Shared base logic; a non-ancestor `before` now runs the proof |
