# C9 — Proof on real runners

Throwaway branches only; nothing here is committed to the feature branch except evidence. ARCH 9 and 10, D-020, D-025, #6105, #6128. Limits: six branches used (seven approved), one draft PR.

## 0. Purge (after commit P)

```
just ci-cache-usage                         -> record 1 (date, SHA, open PRs)
wait until no T1 or release run is in progress on another branch
just ci-cache-purge                         -> read the whole list
just ci-cache-purge apply                   -> exit 1: wait for the saving run, repeat; exit 2: stop, nothing or part deleted
just ci-cache-usage                         -> record 2
compare by id: deleted ∩ keep = empty; refs after ⊆ keep rule
```

## 1. Dry run: `canary/nan-032-dryrun` from current main

Two workflow files plus one changed line in `t1-provision` (`save-if: ${{ inputs.cache-class == 't1-release' }}`).

```
arm64-dryrun.yml        on push to this branch; one job calls arm64-dryrun-jobs.yml
arm64-dryrun-jobs.yml   on workflow_call; every job runs-on ubuntu-22.04-arm, no scope condition
  build                 today's steps; upload name t1-server-linux-x64 (what today's action downloads)
  rust-test             steps: &rust-test-steps; provision step has id: provision; job output from it
                        extra step prints GITHUB_JOB; upload name contains ${{ github.job }}
  rust-test-alias       steps: *rust-test-steps, same output          (repeat 2, alias proof)
  rust-test-3           steps: *rust-test-steps                       (repeat 3)
  infra-smoke x3, node-wiring-local x3, parity-layer2 x5              matrix rep, fail-fast false, needs build
  init-temp-home, contract, negative-proof (full) x1                  needs build
  node-hook-client, node-package, node-wiring-e2e                     node [22, 24] x rep [1, 2, 3]
  latency x1                                                          Node 22
  wrong-arch-binary     binary-verify with the published x64 binary and a build-info.json for HEAD: expect exit 2
```

Upload names include job id and `matrix.rep`, so they never collide. Single Node pins are 24.

Expected and required before commit C:
- `rust-test` and `rust-test-alias` have the same step names, both set the output, both reports exist;
- `GITHUB_JOB` prints `rust-test` and `rust-test-alias`. Otherwise stop: the runner check needs another source for the id (provisioning.md).

Record per recipe: run id, commit, result, class, duration, executed and skipped counts; release cache size; image Node version; tools taken from the image. Name the HNSW, `graph-hnsw-0.3.3` and seed-rate tests. Keep the T1 run of the same push (x64 side); cancel the macOS run.

```
on failure: class = provisioning | test (same strength) | test (loosened -> human first) | product trivial | product not trivial
    not trivial or unexplained -> own bugfix; arm64 commits stop; commit A may proceed
after a fix: repeat the failed suite and every suite that uses a changed file; list what was not repeated and why
```

Clean-up when the dry run and its T1 run have both finished: list the ref, delete by id, list again (empty), then delete the branch.

## 2. Parity table (dry run and delivery HEAD)

For each suite: executed and skipped on x64 and arm64 from the same commit; TLS cases executed; no `skip_if_no_model` message in either `rust-test` log; tests skipped on both sides listed. Unexplained difference blocks.

## 3. Canaries from commit D

Write and commit the expected markers before each push.

| Branch | Change | Expected |
|---|---|---|
| `canary/nan-032-k1` | Rust unit test with `#[cfg(target_arch = "aarch64")]` that panics | `rust-test` success, `rust-test-arm64` failure, `T1-GATE t1-verdict FAIL results failing: rust-test-arm64` |
| `canary/nan-032-k2` | Hook-client test that fails if `process.arch === 'arm64'` and Node major 22 | `node-hook-client` success; `failing: node-hook-client-arm64`; evidence names the Node 22 cell, Node 24 cell success |
| `canary/nan-032-k4` | `build-arm64` with an unknown `runs-on` label; draft PR to main | Queued: no verdict, merge blocked, job in check list, evidence exit 1 `T1 still running on HEAD`. Cancelled: verdict red naming `build-arm64` and its six consumers, evidence exit 1 |
| `canary/nan-032-main` | D plus the main-branch name in the four places and `main-pin.test.js` | byte check of #6105 passes |
| `canary/nan-032-docs` | docs-only commit from the stand-in | every job skipped, SCOPE-SKIP exit 0, evidence exit 3 |

Each run also passes other gates that can go red for the break itself; list any red outside the expected job. After each run of K1, K2, K4 and K5: `just ci-cache-usage` shows no Rust cache for its ref. For K4 do this before the seed and the close.

## 4. AC-26 on the K4 PR (last)

```
record K4 results and its cache check
push canary-cache-seed.yml to K4 (push and pull_request; actions/cache at the pin already in use, 1 KB file, key with run id)
change the PR base to canary/nan-032-main
wait: seed runs done, T1 of the seed commit cancelled and finished
list A = all caches; both seed refs present
close the PR; wait for pr-cache-clean
list B = all caches
assert ids(A) - ids(B) == entries of the PR's two refs; the log shows the base commit and PASS deleted=
no run started -> AC-26 pending until the first PR closed after merge
```

## 5. Final HEAD (after commit E)

```
git diff D..HEAD -- scripts/ci .github justfile   -> only scope-skip-run.json, else repeat affected canaries
just ci-cache-usage
two or more full attempts: both builds warm, no OVER (limit 20); record queue wait and rust-test-arm64 time
just t1-evidence -> exit 0, 45 rows, 15 arm64; runner line found=arm64 in 14 gating cells and the latency cell
download the six architecture-named artifacts; ELF machine of both binaries
just t1-macos-status; leg-22 time
no canary/* branch and no canary PR left
```

After merge: subject of commit A once on `main` (AC-20); third cache record on #1133 when the merge push's T1 run and `pr-cache-clean` have finished (AC-28).

## Error handling

An intermittent failure is a failure. Runner capacity problems are re-run and recorded, never replaced by x64 results. If GitHub refuses a cache delete, a human does it and the evidence says so.
