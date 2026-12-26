# Scope Risk Assessment: nan-032

Sources: `SCOPE.md`, `DECISIONS.md` (D-001..D-037, binding), worktree `0cf24de4`. `#NNNN` = Unimatrix entry.

## User-Facing Entry Points & Behavioral Outcomes

| Entry point | Path-independent outcome they must observe |
|---|---|
| Push a code change to a same-repo branch | `t1 / t1-verdict` is green only if every arm64 gating suite passed on that commit; an arm64-only failure turns it red |
| Open or update a fork PR with a code change | Same outcome as a same-repo push |
| Push a docs-only change | No arm64 job runs; the required check is green and reads as a scope-skip, not as a pass of arm64 |
| Read a red required check | The author can tell that arm64 failed, and which suite |
| `just t1-evidence` on HEAD | Each arm64 result is listed separately as arm64; a missing or failed gating arm64 result blocks and is named; a failed arm64 `latency` result does not block, but an unfinished one does: wait or re-run (D-028) |
| Merge while no arm64 runner is available | Merge stays blocked, and the reason is visible; x64 results never stand in for arm64 |
| Download reports from a T1 run | Both architectures' rust-test and infra-smoke reports are present and distinguishable |
| `just ci-selftest` / `just ci-pr` locally | The full CI selftest set runs on Node 24; zero or fewer tests is never a pass |
| Push a code change (macOS workflow), then `just t1-macos-status` | Node 22 and 24 results only, each complete, or `missing`; never a leftover 18/20 entry |
| `npm install` of either package on Node < 22 | npm reports the unsupported engine; on 22 and 24 it does not |
| Read `README.md`, `docs/client-setup.md`, or the next changelog | Node >= 22 is stated; the changelog lists the 18/20 drop as breaking |
| Read `.devcontainer/devcontainer.json` | The Node feature is pinned to 24 (D-018); rebuilding and checking the container is a follow-up outside nan-032 (D-026) |

## Technology Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-01 | Five suites and the Node client sets have no arm64 history. First runs surface defects in sequence, each fix exposing the next (#5788). A product defect blocks nan-032 (D-015) | High | High | Treat the D-020 dry run as discovery: let every suite run even if others fail, and re-run after each fix. Give the plan a stop point for spawned bugfixes |
| SR-02 | Hosted arm64 runner supply is outside our control. Unassigned jobs queue, end `cancelled`, or reach `needs` as `abandoned` (#6062, #6114). D-019 accepts blocked merges | High | Low | Any result other than `success` fails closed. Prove it with an unsatisfiable label (#6128) |
| SR-03 | Runner images drift: preinstalled Python/pip and other tools can vanish (#6062, #1031). Python is only one of them | Med | Med | Set up Python explicitly (AC-06); list every other image-provided tool the arm64 jobs use and have a missing one fail by name |
| SR-04 | Scalar float path and x64-tuned deadlines cause intermittent arm64 failures. No quarantine may be used to reach green (D-015), and one would remove x64 coverage too | High | Med | Repeat timing- and float-sensitive suites in the dry run; decide flake handling before the gate becomes required |
| SR-05 | Several gates have never run on Node 24; `ci-selftest` already breaks there | Med | Med | Run every re-pinned recipe on Node 24 before changing pins, separately from arm64, so failures have one cause |

## Scope Boundary Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-06 | Two changes land together (D-009). A red cell on arm64 with a new Node version has two possible causes, and a revert removes both | Med | Med | Keep them as separable commits, each with registry, workflow and fixture in agreement |
| SR-07 | Product fixes may enter a CI feature as "trivial" defects (D-015) | Med | Med | Apply the D-023 threshold (one shipped file, at most 10 lines, plus its stated conditions) and require a register row for each fix |
| SR-08 | The PR merges by rebase (D-024), so the changelog reads the branch's own commits, not the PR title. AC-20 needs the breaking marker on the Node commit; nothing enforces it, and AC-20 closes only after merge | Med | Med | Put the exact commit subject in the brief, check it in the merge recommendation, and close AC-20 after merge |
| SR-09 | The devcontainer pin (D-018) ships without a rebuild: rebuild and verification are a human follow-up outside nan-032, and no AC requires them (D-026) | Low | High | Check only the pin; until the rebuild, selftests must also work on the current Node 18 container |

## Integration Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-10 | Extra caches exceed the 10 GB limit (D-017: 11.36 GB now, of which 2.02 GB belong to `main`). Evictions make both architectures cold and break the time limit: 15 minutes for ordinary warm runs, 20 for runs with full `negative-proof` (D-030) | High | Med | Decide which arm64 caches are saved. Apply D-035: purge once before AC-12 is measured, delete a PR's caches when it closes, record size and entry count before purge, after purge and after merge. Neither may delete caches of `main` or of an open PR, and the write permission must not reach PR code. Several open PRs can still fill the limit, so measure more than one run |
| SR-11 | Today's cache state covers only the x64 build, so AC-12 could pass on a run whose arm64 build was cold, or fail with no visible cause (OQ-7) | Med | High | Report a run as warm only when both builds are warm (D-029) |
| SR-12 | Registry, `needs`, matrices, fixture and selftests must agree in every commit; merging `main` (#1130, #1136) adds conflicts | Med | Med | Start from current `main` (D-021); recapture the fixture from a real run, as #6228 requires |
| SR-13 | A wrong artifact name could hand an arm64 consumer the x64 binary, or let one upload replace the other | High | Low | Keep `binary-verify` as the first consumer step; require separate artifacts (AC-04, AC-05) |
| SR-14 | The PR rewrites the gate that judges it (#6228) | High | Low | Prove red results with canaries on the real runner (AC-07), and repeat them if CI machinery changes afterwards |

## Path-Divergence Risks

| Risk ID | Entry point | Divergence (path that works vs. path the user invokes) | Recommendation |
|---|---|---|---|
| SR-15 | `just t1-evidence` | The verdict ignores `latency`, but evidence rejects any run that is still in progress. A queued arm64 `latency` cell therefore leaves the verdict green and evidence blocked. #6227 keeps macOS out of T1 for this reason | Accepted (D-028): evidence never passes with an unfinished `latency` cell; wait or re-run. The blocker must say the run is unfinished |
| SR-16 | Same-repo push | arm64 job is green, but suites skip themselves on arm64 (platform or missing-binary guards), so nothing was tested (#5788) | Compare executed and skipped test counts between x64 and arm64 per suite; an unexplained difference blocks |
| SR-17 | Reading the required check | Evidence names the failing cell, but the verdict names only the job id. A Node matrix failure does not show the architecture | Separate `-arm64` job ids (D-027) make the verdict name the architecture |
| SR-18 | Fork PR | All proof comes from same-repo pushes; the fork path uses other triggers and permissions | Confirm the fork path runs the same job graph, and record it as unproven before merge (gap accepted, D-032) |
| SR-19 | `just ci-pr` locally | Passes on an x64 machine with no arm64 coverage, and may be read as proof | Docs and gate text keep `t1-evidence` as the only arm64 proof |
| SR-20 | `just ci-selftest` | An explicit file list can silently miss a new or moved test (#5781) | Fail on an empty list and hold the test count floor (AC-15) |

## Assumptions

- **Background 4, Risks (D-019)**: arm64 runners start within seconds. Based on two release runs; every push now needs 15 more cells. If wrong, all code merges stall.
- **Background 5, AC-12**: arm64 takes about as long as x64. Release data covers build and `cargo test` only, not `infra-smoke`, which is on the critical path.
- **Background 3**: provisioning tools and pinned actions support arm64. Read from manifests and image lists, not from a T1 run.
- **Background 2**: verdict and evidence need no new logic. Holds for names and cells, but not for SR-11 (D-029).
- **Goal 5 (D-008)**: no user depends on Node 18/20. Nothing checks at run time, so such installs only get an npm warning.

## Design Recommendations

1. Keep the evidence rule unchanged for SR-15 (D-028), and document "wait or re-run" for an unfinished arm64 `latency` cell.
2. Make the dry run (D-020) answer SR-01, SR-03, SR-04, SR-10 and SR-16: per-suite result, executed and skipped counts, duration, cache size.
3. Apply D-027 (OQ-6) and D-029 (OQ-7) together, against SR-11 and SR-17.
4. Specify canaries for SR-02, SR-14 and SR-15 with expected markers written in advance (#6128).
5. Specify fail-closed behavior for every non-`success` arm64 gating result, including `abandoned`.
