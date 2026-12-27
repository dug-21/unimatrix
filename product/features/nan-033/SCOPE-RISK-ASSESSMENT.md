# Scope Risk Assessment: nan-033

Items marked **[register]** need an answer in `DECISIONS.md` before the architecture closes them. Recommendations here are not decisions.

## User-Facing Entry Points & Behavioral Outcomes

| Entry point | Path-independent outcome they must observe |
|---|---|
| Push to a same-repo PR branch, only documents changed since a qualifying full run | `t1 / t1-verdict` is green, no gate ran, and the run names the earlier full run as the evidence |
| Push to a PR branch with any code, test or CI change, also below a docs-only tip | Every gate runs on this HEAD |
| Push to a PR branch when no source is proven, or the lookup fails or hangs | Every gate runs; the check is never red because of the lookup |
| Merge push to `main` with already proven content | Green, no gate ran, source named; also when the PR head's own run was shortened |
| Push to `main` that changes a Rust or model cache-key input (including `scripts/ci/model.lock`) | Every gate runs, and later PRs start with warm Rust and model caches |
| Docs-only push that breaks `one-method-guard` | The check is red and names the file |
| `workflow_dispatch` of T1 | Every gate runs |
| Fork PR push | T1 starts and behaves as today |
| "Re-run failed jobs" or "Re-run all jobs" on a shortened run | Green only if the source still qualifies under the same rules; otherwise every gate runs or the check is red |
| `just t1-evidence` on a HEAD with a shortened run | Exit 0 citing the full run and both SHAs, only after checking the source itself; otherwise non-zero with the reason |
| `just t1-main-status` after a shortened merge | Correct state of `main`, both runs printed; an unproven shortened run is never green |
| Gate 3c validator reading that output | Accepts the cited SHA, still requires a fresh command run on HEAD |

## Technology Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-01 | **Partial re-run resets the age.** D-012 counts from the start of the attempt. Re-running one job on day 6 renews results that are 6 days old, and this can repeat **[register]** | High | High (4 full runs in the window passed on a later attempt) | Count from the oldest start time among the source's gating and warn jobs |
| SR-02 | `actions: read` missing in either caller stops the run from starting. The required check then never reports: every PR is blocked, or only fork PRs | High | Med | Test that both callers grant what the scope job asks for; prove on real runs. Fork PR start stays unproven until a real one runs: say so |
| SR-03 | Lookup errors turn into a red check: `t1-gh.js` exits 2 on any `gh` error and has no time limit | High | High if reused as is | Every lookup exit path yields "full run". Prove with real failing and hanging calls, not by reading the code (#4876) |
| SR-04 | The lookup sees an incomplete picture: only the newest 100 runs, API delay, rate limit. A missed source costs time; a missed **newer failure** is a false green | High | Med | A lookup that cannot show it saw every run newer than the candidate must select a full run |
| SR-05 | A commit cannot be read (rebased away, branch deleted), so its content cannot be compared. Affects the source and also newer failed runs | Med | Med | Unreadable source: full run. Unreadable newer failed run: count it as the same code |

## Scope Boundary Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-06 | **"Failed run on the same code" is undefined for guard-only failures.** A docs push that only breaks `one-method-guard` would disqualify a good source **[register]** | Med | Med | Either answer is safe: disqualifying costs one full run. If guard failures are exempt, require proof that no gate ran |
| SR-07 | **A failure after the shortened run.** D-012 fixes the readers' time for age only. A later red run on the same code could leave a green citation standing **[register]** | High | Med | Readers judge age as of the shortened run, but newer failures as of now |
| SR-08 | A newer cancelled run does not disqualify (D-010), yet it may hold a gate that had already failed before the cancel | High | Low | Raise with the register: treat a cancelled run with a failed gating or warn job as a failure |
| SR-09 | A re-run that passes hides the failed attempt, and reuse removes the second sample on `main`. A flaky pass is carried further than today (accepted in SCOPE) | Med | Med | Show the source's attempt number wherever the source is cited |
| SR-10 | **Cache-key list incomplete.** A key input outside D-007's examples (`rust_pin` in `justfile`, `.cargo/config.toml`, `CARGO*`/`RUST*`/`CC*` environment values, a `rust-cache` version bump) leaves every later PR cold | Med | High | Take the full list from SCOPE section 5. Prefer a broad match (any doubt: full run), pinned by a test |
| SR-11 | The key-change run on `main` fails or is cancelled, so no cache is saved. The next push is then shortened and `main` stays cold | Med | Low | Decide whether the comparison is with the previous push or the last saved cache; at least make it visible |
| SR-12 | The new allowlist line `product/process-findings/**` is also deleted before every gate. A discovered test there would vanish silently | Low | Low | Confirm that no T1 reader exists; keep the existing prune check |

## Integration Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-13 | **Negative-proof check is empty on `main`.** `t1-evidence` uses the merge-base, which is HEAD for a commit on `main`, so it always answers "not needed" and D-015 is not checked there | High | High | Readers use the base that the shortened run itself used, and verify it, or fail when the base equals HEAD |
| SR-14 | Scope, verdict and the two readers each judge "qualifies" in their own way and drift apart: CI green and evidence red, or a false green | High | Med | One shared rule set. Each caller sets only its error policy (scope: full run; readers: fail) |
| SR-15 | A new outcome weakens the closed tables. A shortened run could pass as a scope-skip or a full run, or become the source of another shortened run | High | Med | Add the outcome explicitly to the verdict, run classification and manifest agreement. Test every wrong combination |
| SR-16 | `just t1-scope` is shared with `t1-macos.yml` and `ci-pr`. Reuse logic there changes macOS scoping | Med | Med | Keep the lookup outside that recipe; test that the macOS decision is unchanged |
| SR-17 | The branch-to-branch comparison reopens a base choice that nan-031 ADR-002 (#6101) closed on purpose | High | Low | The base comes only from a proven source, never from input. Amend #6101 and the `t1-range.sh` rule explicitly |
| SR-18 | `t1-main-status` requires the run's SHA to be an ancestor of the tip. After a rebase or squash merge the source SHA never is | Med | High | Ancestry applies to the shortened run; the source is compared by content |

## Path-Divergence Risks

| Risk ID | Entry point | Divergence | Recommendation |
|---|---|---|---|
| SR-19 | Re-run of a shortened run | "Re-run failed jobs" reuses the old scope result without a new lookup; "Re-run all jobs" repeats it. Which time counts for the 7 days is then unclear | Define the time as the start of the scope job that chose the source. Test both re-run kinds |
| SR-20 | Merge push to `main` | Proven only on a stand-in: `canary/` refs save no caches (#6234), and the literal `main` is not exercised (#6105) | Keep AC-25 and AC-26 as named follow-ups with an owner; never report them as proven before merge |
| SR-21 | `just t1-evidence` | Works on fixtures, but fails for a user whose clone lacks the source commit, or after 90 days when the record has expired | Fetch the commit by SHA; on failure exit non-zero and name the fix (dispatch T1) |
| SR-22 | Gate 3c validator | The tool exits 0 while process text still says that a SHA mismatch blocks. Procedure #6265 also calls the old citation void after a rebase | Draft the AC-24 wording early for approval. Report any further text found; do not edit it. Review #6265 after merge |

## Assumptions

- **"What qualifies": same content means same verdict.** Wrong if a gate depends on something outside the tree (SCOPE section 4: runner images, npm, advisories). The age limit is the only control, so SR-01 undermines it directly.
- **Section 3: the prune removes every allowlisted file before each gate.** Reads through git objects are not covered, and that search was not exhaustive.
- **Trust argument: a qualifying source has the same CI machinery as HEAD.** Holds only while `.github/**`, `scripts/ci/**` and `justfile` stay always-code.
- **Section 7: `actions: read` is enough to download `t1-gates`.** Not yet proven on a real run. If wrong, every push runs in full: safe, but no benefit.
- **Constraints: PR branches are up to date before merge.** Direct pushes bypass this; they must fall through to a full run.

## Design Recommendations

1. Get register answers for SR-01, SR-06 and SR-07, and raise SR-08, before the architecture is final.
2. Build one source-qualification rule set used by scope and both readers (SR-13, SR-14, SR-15).
3. Give the lookup a single exit contract: a proven source, or a full run. Never red, never a guess (SR-03, SR-04, SR-05).
4. Specify each false-green case as its own acceptance test, seen red on a real run where fixtures cannot show it (#6128, #4876).
5. Spec: add criteria for re-runs of a shortened run (SR-19) and for the `main` negative-proof base (SR-13). SCOPE has none.
6. Architect: list the ADR amendments of AC-18 up front, including the `t1-range.sh` caller rule (SR-17).
