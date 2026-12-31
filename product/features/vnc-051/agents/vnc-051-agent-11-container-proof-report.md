# vnc-051-agent-11-container-proof: C12 container proof

## Files
New, in `product/test/infra-001/scripts/`:
- `snapshot-slug-lib.sh` (helpers, server, gate, teardown)
- `snapshot-slug-cases-lib.sh` (the cases)
- `release-gate-snapshot-slug-logic-test.sh` (D-086 negative control)

Modified:
- `product/test/infra-001/scripts/docker-http-posture-smoke.sh` (500 lines)
- `product/test/infra-001/scripts/gate-credentials-lib.sh` (`observe_status` takes an optional session ID)
- `justfile` (`docker-smoke`)
- `.github/actions/t1-provision/action.yml`, `.devcontainer/Dockerfile`, `.github/workflows/release.yml` (strace)
- `scripts/ci/rust-test.sh`, `scripts/ci/test/quarantine.test.js`

## Results
All runs on the uncommitted tree on top of a9d56c36, so the gate logs "(dirty)".

| Check | Result |
|---|---|
| `IMAGE=x just docker-smoke` (image built from the working tree) | `PASS snapshot gate`, `ALL GATES PASSED`, `T1-GATE docker-smoke PASS`, exit 0 |
| `DOCKER_HOST=unix:///nonexistent just docker-smoke` | `T1-GATE docker-smoke FAIL`, exit 1 |
| Containers and `uni-*` volumes after the pass | none |
| Forced failure inside the gate, real Docker, parent container and volume present | exit 1; all containers and volumes of the run removed |
| `just ci-selftest` | 792 passed, 0 failed |
| All `release-gate-*-test.sh` | pass |
| shellcheck of the three new files | info and cross-file "appears unused" notes only |

No product defect found; `crates/` is unchanged. AC-10 (d) ran with `volume-subpath`.

All seven documented blocks (AC-23) were read from `docs/client-setup.md` as C11 wrote it, and run. None had to come from the pseudocode.

## Negative control (D-086)
Command: `bash product/test/infra-001/scripts/release-gate-snapshot-slug-logic-test.sh`

```
== accepted snapshot ==
  ok   (rc=0, expected 0) ok_green
  ok   (rc=1, expected not 0) ok_exit_1
  ok   (rc=1, expected not 0) ok_shows_child_output
  ok   (rc=1, expected not 0) ok_empty_stdout
  ok   (rc=1, expected not 0) ok_two_lines
  ok   (rc=1, expected not 0) ok_partial_path
  ok   (rc=1, expected not 0) ok_incomplete_copy
== modes and owners ==
  ok   (rc=0, expected 0) private_green
  ok   (rc=1, expected not 0) private_mode
  ok   (rc=1, expected not 0) private_owner
== refusal ==
  ok   (rc=0, expected 0) refused_green
  ok   (rc=1, expected not 0) refused_exit_0
  ok   (rc=1, expected not 0) refused_docker_error
  ok   (rc=1, expected not 0) refused_stdout
  ok   (rc=1, expected not 0) refused_other_text
  ok   (rc=1, expected not 0) refused_no_last_line
  ok   (rc=1, expected not 0) refused_changed_listing
  ok   (rc=1, expected not 0) refused_dry_exit_0
  ok   (rc=1, expected not 0) refused_dry_other_reason
  ok   (rc=1, expected not 0) refused_dry_changes
  ok   (rc=0, expected 0) refused_caller_green
  ok   (rc=1, expected not 0) refused_caller_judged
== repair ==
  ok   (rc=0, expected 0) repair_green
  ok   (rc=1, expected not 0) repair_missing
  ok   (rc=1, expected not 0) repair_other
  ok   (rc=1, expected not 0) repair_fails
  ok   (rc=1, expected not 0) no_repair_printed
== dry run ==
  ok   (rc=0, expected 0) dry_green
  ok   (rc=1, expected not 0) dry_exit_1
  ok   (rc=1, expected not 0) dry_check_lost
  ok   (rc=1, expected not 0) dry_no_path
  ok   (rc=1, expected not 0) dry_changes
== documented commands ==
  ok   (rc=0, expected 0) doc_green
  ok   (rc=1, expected not 0) doc_missing
  ok   (rc=1, expected not 0) doc_placeholder
== teardown after a failure inside the gate ==
  ok   (rc=1, expected not 0) teardown_fail
  ok   (rc=1, expected not 0) teardown_look
  ok   (rc=1, expected not 0) teardown_client

release-gate-snapshot-slug-logic-test: 38 passed, 0 failed
```

It drives the shipped check functions with stubs, and the gate function itself for the teardown cases. It does not break each case in `snapshot-slug-cases-lib.sh` separately.

## For the scrum master
1. **Gate 3c needs a new run after the commit.** The evidence above is from a dirty tree. The gate logs `(dirty)` for untracked files too.
2. **The snapshot gate does not run in the nan-021 parity leg** (`MANIFEST_PATH` set). It takes about 7 minutes here, and that leg stops the smoke after 600 s. It runs in `smoke-amd64` and `smoke-arm64` and in `just docker-smoke`, which unsets `MANIFEST_PATH`. The release smoke jobs get longer.
3. **CI machinery to call out at merge:** t1-provision, `rust-test.sh`, `quarantine.test.js`, `release.yml`. The workflow and action changes have not run in CI; `release.yml` runs only at a tag or by dispatch. The dev container Dockerfile was not built.
4. **Docker credentials in the dev container.** The credential helper hung, so image pulls timed out. The builds ran with `DOCKER_CONFIG` set to a temporary directory with an empty `config.json`; the base images are public. The user's Docker config was not changed. Whoever repeats the run may need the same.

## Differences from the pseudocode
- Helpers that need the gate's `VOL`, `CNAME`, `PORT`, `TMP` are subshell functions instead of using `local`: with `local`, an errexit inside the helper would run the parent's cleanup with the wrong values.
- `snap_exec` and `snap_run` are one function, `snap_do`, which picks the form by whether the server runs.
- Two library files, to stay under 400 lines each.
- After the documented repairs the case ends with the server started by the `repair-store` block.
- Not in the pseudocode: a store base that is a link (AC-44, D-098), and the busybox shell check of S-12 (D-097).

## Unimatrix entries consulted
#6020, #6452, #6542, #6543 (read in full). From the briefing index only: #5180, #5208, #5261, #5345.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 17 entries; #6452 (stub-driven gate tests) shaped the negative control
- Stored: entry #6550 "In a sourced smoke gate, override the parent's VOL/CNAME/TMP in a subshell function, never with `local`" via context_store
