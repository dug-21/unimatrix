# nan-032 Pseudocode Overview

GH #1133. Sources: IMPLEMENTATION-BRIEF.md (component map, delivery order), ARCHITECTURE.md (ARCH), SPECIFICATION.md (SPEC). ADRs: #6221, #6234, #6233. #6215 is withdrawn and not implemented.

## Components

| # | File | Tier | Commit(s) |
|---|------|------|-----------|
| C1 T1 job graph | [t1-job-graph.md](t1-job-graph.md) | hard | A (matrices, pins, registry), B (x64 `full-proof` output), C (arm64) |
| C2 Provisioning | [provisioning.md](provisioning.md) | hard | A (Node default), C (rest) |
| C3 Evidence output | [evidence-output.md](evidence-output.md) | hard | B |
| C4 Verdict | [verdict.md](verdict.md) | hard | B |
| C5 macOS workflow | [macos-workflow.md](macos-workflow.md) | hard | A |
| C6 Node floor | [node-floor.md](node-floor.md) | routine | A |
| C7 Local entry points | [local-entry-points.md](local-entry-points.md) | routine | A (`ci-selftest`), C (`ci-pr.sh`) |
| C8 Selftests and fixtures | [selftests-fixtures.md](selftests-fixtures.md) | routine | P, A, B, C with the code each covers; D and E fixtures |
| C9 Proof on real runners | [runner-proof.md](runner-proof.md) | hard | none (throwaway branches) |
| C10 Cache clean-up | [cache-cleanup.md](cache-cleanup.md) | hard | P |

## Delivery sequence

```
P  cache tools + selftests + their gh stub ──> purge ──> dry run
A  Node only: C5, C6, ci-selftest recipe, matrices, pins, provision default, registry (30 cells), full-run fixture
   subject exactly: feat!: require Node.js >= 22, drop Node 18 and 20 (#1133)
B  C3, C4, x64 full-proof output                     (30 cells)
C  C1 arm64, C2 checks and save-if, ci-pr.sh, registry (45 cells), both fixtures synthetic ──> green full run
D  gh-run-view-jobs.json recaptured ──> green ──> base of K1, K2, K4, K5
E  scope-skip-run.json only, from K5 ──> cache usage, two warm full attempts, t1-evidence
```

Constraints: P before purge before dry run. The dry run exists before C. A is green on x64 before C. Every pushed commit has registry = `needs` = matrices = fixture = selftests. No commit other than A has `!:` in its subject. A trivial product fix (D-023) is a commit of its own.

## Data flow

```
t1-registry.json ─┬─> tools-check (GITHUB_JOB -> allowed architectures)      every T1 job, first gate step
                  ├─> t1-verdict (ids == needs keys)
                  ├─> t1-evidence (cells == run jobs)
                  └─> t1-macos (macos.cells -> n<node>_<suite> output names)

rust-cache.cache-hit ─> t1-provision output rust-cache-hit ─> build / build-arm64 output cache-hit ─┐
negative-proof-scope run ─> negative-proof[-arm64] output full-proof ───────────────────────────────┤
                                                        T1_NEEDS ─> t1-verdict ─> t1-gates.json ─> durationLine
build[-arm64] ─> artifact t1-server-linux-<runner.arch> ─> consumers of the same architecture

PR closed ─> pr-cache-clean.yml (env PR_*) ─> just ci-cache-pr-close ─> planPrClose ─> Actions cache API
developer ─> just ci-cache-purge [apply] ─> planPurge ─> Actions cache API
```

## Shared types

```
Cell          {os: string, node: string|null, modes?: string[], suites?: string[]}   registry, version 2 (unchanged)
Job           {id, mode: scope|gating|warn|report-only, cells: Cell[]}                registry (unchanged)
CacheState    'warm' | 'cold' | 'unknown'
t1-gates.json {version: 2, outcome, sha, run_id, event, scope, cache: CacheState,
               cache_builds: {build: CacheState, 'build-arm64': CacheState},
               full_proof: true|false|null, gates}
Cache         {id: number, ref: string, key: string, size_in_bytes: number}
OpenPr        {number: number, head_ref: string, head_repo: string|null}
```

Architecture of a cell: `os` ending in `-arm` is `arm64`, any other is `x64`. This rule lives only in `tools-check.js`.

Exit codes keep the gate-lib contract: 0 PASS, 1 FAIL, 2 ERROR, 3 SCOPE-SKIP (readers). The last stdout line is the `T1-GATE` marker. All untrusted text goes through `lib.oneLine` or `lib.escName`.

## Main compared with the design base (0cf24de4 -> 37413850)

`git diff --stat 0cf24de4 HEAD -- . ':!product'` shows Rust sources, `Cargo.*`, `quarantine.json` and `rust-size-baseline.json` only. **No file that C1 to C8 or C10 edits has changed**, so ARCHITECTURE's line references and current-state claims hold. Checked here: registry 22 ids and 36 cells; `ci-selftest` file list 362 pass, 0 skipped, on Node 18.20.8.

Effects on the proof work only:
- `quarantine.json` lost the entries for #1072, #1077 and #1078; three remain (#757, #833, #1073). The AC-19 diff must use the delivery base, not 0cf24de4. These un-quarantined HNSW tests run on arm64 for the first time in the dry run.
- #1130 adds the x64-written graph fixture `graph-hnsw-0.3.3`, read by `unimatrix-vector` tests, and rewrites `pipeline_seed_rate.rs`. Both have no arm64 history: name them in the `rust-test` dry-run record.

## Names introduced here

ARCHITECTURE section 12 does not name the internal helpers of `tools-check.js` (`allowedArchs`, `runnerCheck`, `opensslApplies`) or `ci-cache.js` (I/O functions). The names in the component files are module-internal proposals; only `runnerCheck` and `opensslApplies` are exported, for selftests.
