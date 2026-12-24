# Scope Risk Assessment: nan-031

Inputs: `SCOPE.md`, `DECISIONS.md` (binding). Bn = SCOPE Background section n.

## User-Facing Entry Points & Behavioral Outcomes

| # | Entry point (how the user/agent invokes it) | Path-independent outcome they must observe |
|---|---|---|
| E1 | PR author opens or pushes a non-code-only PR | No gate job runs; `t1 / t1-verdict` is green with a visible scope-skip reason; the PR is mergeable |
| E2 | PR author pushes any code change: mixed, or a docs-only tip on a code branch | The full graph runs; the verdict reflects its results |
| E3 | PR author pushes docs containing a retired command form | `t1 / t1-verdict` is red and names the file and line |
| E4 | Fork contributor opens a PR | Same outcomes as E1-E3 |
| E5 | Merge or push to `main` | Same scoping; every pushed SHA gets its own completed result; none is displaced by a later push |
| E6 | Maintainer triggers `workflow_dispatch` on any ref | The full graph runs, whatever the diff |
| E7 | Agent runs `just t1-evidence` on a code HEAD | Pass only for a full green run; a scope-skip is never a pass; an unfinished macOS job does not hold it up |
| E8 | Agent runs `just t1-evidence` on a non-code HEAD | Distinct marker and exit code, recognisable as neither pass nor failure |
| E9 | Anyone asks "is `main` green?" | Answer comes from the newest full run; running, cancelled or absent is not reported as green |
| E10 | Reader checks macOS arm64 coverage for a run | Passed, failed or missing is stated; missing never reads as passed |
| E11 | Developer adds a Node test file with no mode, or a wrong mode | A required check fails and names the file |
| E12 | Client user runs a local-mode command on macOS/Windows | Refused as today; remote mode works as today |
| E13 | Developer runs `just t1-scope` or `just ci-pr` locally | Same classification as CI for the same commits, or a fail-safe "code" |

## Technology Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-01 | A green skip is indistinguishable from an unplanned one: failed scope job, `build` failure cascade, missing output (B4; pattern #5180) | High | Med | Require positive proof of non-code from `scope`, plus every gate skipped. Absent or unknown values fail |
| SR-02 | Allowlist globs match too much: in a plain git pathspec `*` crosses `/`, so `product/*.md` would also match `product/test/infra-001/*.md` | High | Med | Fix one matching semantic; test nested paths against every allowlist line |
| SR-03 | An unassigned macOS job keeps its run in progress for 25-35 min (B8), whatever the job's mode. Job timeouts bound execution, not queue time | High | High | Prove the choice with a real never-assigned job, not by config reading. Prefer isolation from the T1 run |
| SR-04 | One macOS job runs all Node versions in sequence: a C7-type hang on Node 18 loses every later version | Med | Med | Bound each version separately; report per-version results |
| SR-05 | Budget has little slack: 11.7-12.8 min warm, plus unmeasured scope-job provisioning ahead of every gate (B6) | Med | Med | Keep `scope` minimal; measure it early. Define "warm" from the cache log, not from build time |

## Scope Boundary Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-06 | The allowlist decays: a later test starts reading an allowlisted path and docs PRs then turn `main` red unseen | High | Med | Add a check that no gate reads an allowlisted path, or record it as an accepted residual |
| SR-07 | The allowlist includes executable content (`.rs`, `.py`, `.sh`, `Cargo.toml` under `product/research/**`), while Goal 1 says "no codebase path" | Low | Med | State that research harnesses are outside T1. `Cargo.toml` members are `crates/*` only, so no coverage is lost |
| SR-08 | "`main` is green" (D-006) still depends on causes the feature does not fix: C7 cause unknown, C8 accepted, #1099 open | Med | Med | State which residual reds are accepted, so Gate 3c does not judge them in prose (ADR #6048) |
| SR-09 | Four parts (scope gate, platform modes, macOS isolation, flake fixes) all edit the same workflow, registry and fixture | Med | High | Plan one owner and one order for those files |

## Integration Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-10 | **The skip path cannot run before merge.** Until merge, any branch carrying the gate also carries its code, so the merge-base diff is always "code" (pattern #6039, canary 16). This affects AC-01, AC-19 on docs-only changes, and AC-21 | High | High | Split evidence per AC: fixtures before merge, named real runs after. Gate 3c must not claim unexecuted CI (lesson #6031). Add no diff-base override to get around it |
| SR-11 | Workflow `needs`, registry, verdict and the evidence fixture must agree, but ADR #6048 needs the fixture captured from a real run, which needs the first three | Med | High | Plan a capture step after the first push. A skip fixture is only obtainable post-merge; label any synthetic one |
| SR-12 | New exit code meets callers that know only 0/1/2 (ADR #6015): a caller may treat it as failure, or test only for "not 1" | High | Med | List every consumer of the exit contract; the code is non-zero; protocol edits (H9) land with it |
| SR-13 | Local re-classification uses the agent's `origin/main`, which may be stale, or already contain HEAD (empty diff, so "code") | Med | Med | Compare the base with the one CI recorded; on mismatch fail with a clear reason |
| SR-14 | Reclassifying tests by mode silently drops shared remote coverage on macOS/Windows, as in #5971 | High | Med | Classify by behaviour proven, not entry point. List before/after cases per platform and justify each loss |
| SR-15 | The platform declaration ships in the client, so a CI-driven edit can change user-facing refusals (E12) or the size gate | Med | Low | Keep refusal behaviour and text pinned by existing tests |

## Path-Divergence Risks

| Risk ID | Entry point | Divergence (path that works vs. path the user invokes) | Recommendation |
|---|---|---|---|
| SR-16 | E4 | Scoping works on push; the fork path has a different checkout and event and has never been observed (B3) | Prove with a real fork PR, or record it as unproven. Fail safe to a full run |
| SR-17 | E3 | The guard passes its selftest but runs in a job whose failure the verdict reads as a skip | Drive a real violation to a red verdict. The guard must also run when classification itself errors |
| SR-18 | E9 | `t1-evidence` reads HEAD only; nothing today reads `main`'s newest full run, so GitHub's own badge and check still show docs-only green | Name the command or surface that answers E9. A rule with no reader is not an outcome |
| SR-19 | E10 | The missing-coverage report works when the job fails, but an unassigned job cannot report itself, and the verdict summary is written earlier (B8) | The reporter must run independently of the macOS job; a reporter that did not run must also read as missing |
| SR-20 | E6 | Dispatch bypasses scope in the workflow, but shared base logic from `negative-proof-scope.sh` treats dispatch on `main` and an empty diff as "do not run" (B3) | Make the two policies explicit in the shared logic; test both callers for each fail-safe row |
| SR-21 | E5 | Grouping by SHA protects pending runs, but `main` also classifies by `event.before`, so a red code push followed by docs is skipped by design | Accept only together with SR-18; the two must ship together |

## Assumptions

- **B1:** no T1 gate reads an allowlisted path except `one-method-guard`. A spot check of JS, shell, Python, YAML and Rust path references found no contrary reader; it was not exhaustive.
- **B3:** same-repo PRs always target `main`. A PR to another base is still compared with `origin/main`.
- **B6:** `macos-latest` still runs often enough to be useful. 0 of 11 jobs were assigned in run 51431426472; if that persists, AC-15 delivers reporting, not coverage.
- **B5 (C7):** the hanging file is inferred from log order. Removing UDS suites may not fix it.
- **Constraints:** `t1 / t1-verdict` stays the only required check, and "up to date before merging" stays on (ADR #6022). Merge-result coverage depends on it.

## Design Recommendations

1. Settle macOS isolation first (SR-03, SR-04, SR-19); it decides the registry, evidence and reporting shape. Paid runners (D-020) stay optional.
2. Specify the verdict as a closed truth table over scope result, scope output and gate results; everything unlisted fails (SR-01, SR-17).
3. Spec: mark each AC as provable pre-merge, on a canary, or post-merge only, with a named owner for the last group (SR-10, SR-16).
4. Define one reader for "newest full `main` run", including running, cancelled and none-found states (SR-18, SR-21).
5. Amend ADR #6015, #6048, #6022 and #6064 before pseudocode, with a consumer list for the new exit code (SR-11, SR-12).
