# C12 container-proof

## Purpose

Prove in the shipped image what only exists there: user, umask, `HOME=/data`, no shell (D-047, D-079). This file also covers the test prerequisites `strace` and root for AC-41 and AC-49 (D-088).

## `justfile`

```
# Build the image from the working tree and run the container smoke (needs Docker; not part of ci-pr)
[linux]
docker-smoke:
    bash scripts/ci/gate-run.sh docker-smoke env -u IMAGE bash product/test/infra-001/scripts/docker-http-posture-smoke.sh
```

`gate-run.sh` turns every non-zero exit, also the smoke's "no Docker" (3), into a failure.

## `docker-http-posture-smoke.sh` (499 lines, at most 500 afterwards)

Three additions; shorten existing comments by at least two lines:

1. `. "$(dirname "${BASH_SOURCE[0]}")/snapshot-slug-lib.sh"` beside the other libraries (plus its shellcheck line, so shorten one more).
2. In `cleanup`, inside the `KEEP` block: `[ "${SNAP_UP:-0}" = "1" ] && snapshot_slug_teardown`. The trap is set before the libraries are sourced, hence the flag.
3. `snapshot_slug_gate` after `client_works_gate`, before the final `ALL GATES PASSED` line.

`IMAGE` is set by then, with or without a prebuilt tag, so `release.yml` needs no change.

## `snapshot-slug-lib.sh` (new, under 400 lines, only defines functions)

Uses `log`, `fail`, `$IMAGE`, `$TMP` of the parent and `issue_token`, `observe_status`, `server_cli` of `gate-credentials-lib.sh`. Own container, volume and port, because it stops the server and changes owners. No use of the shared `$VOL`.

### Helpers

```
snap_look <cmd..>       inspection, read-only: { local VOL="$SNAP_VOL"; vol "$@"; }, the parent's `vol`, not redefined
snap_change <cmd..>     every write (owners, modes, links, moves): docker run --rm -v "$SNAP_VOL:/data" busybox "$@"
snap_client <fn> <args..>  the credentials library on this server: { local CNAME=.. PORT=.. TMP="$TMP/snap"; "$fn" "$@"; }
snap_tree               names, owners, modes and checksums under /data, except -wal/-shm; for "unchanged" checks
snap_exec <docker flags..> -- <args..>    docker exec in the running server: unimatrix <args>
snap_run  <docker flags..> -- <args..>    docker run --rm with the volume: server stopped
    both: stdout to $TMP/snap.out, stderr to $TMP/snap.err, exit status returned, never through a pipe
expect_ok <what>        status 0, stdout is exactly one line, that directory exists; sets SNAP_PATH
expect_refused <what> <text..>    status not 0, each text in stderr, tree unchanged;
                        last line "nothing was written" (all refusals of this gate come from the plan, D-096);
                        then the same with --dry-run: not 0, same first line of the reason
                        (with a refused caller also "not determined" for archive permissions, D-090)
    on failure: print snap.err, then fail
printed_repair          lines "for a container:" of snap.err, `<mount>` replaced by the volume, run with `bash -c`, one by one
doc_command <NAME>      fenced block after `<!-- smoke:NAME -->` in docs/client-setup.md, placeholders replaced, run with `bash -c`
                        a missing block is a failure
```

`local VOL`, `CNAME`, `PORT` and `TMP` stay inside these one-line helpers and never in `snapshot_slug_gate`: an EXIT trap that runs from `fail` inside a function sees that function's locals (checked with bash), so `cleanup` would remove the wrong volume, container and directory, and leak the parent's.

No helper prints tokens. Failure texts name the AC.

### Gate

```
snapshot_slug_gate():
    SNAP_UP=1 before the first docker command
    log the commit: git rev-parse HEAD, and "dirty" if the working tree has changes      // cited at Gate 3c
    volume, container (own port), wait for "HTTP transport active"
    register slugs acme and beta, restart, wait
    token for acme, cert.pem from the hash directory; write a marker session through /v1/acme/observe; wait until it is in the store

    1  AC-01, B-01  as default user, with --project-dir /data: SNAP_PATH under /data/archive/acme/,
                    `unimatrix.db` holds the marker (busybox grep -c), `vector/` exists; the server accepts another write
    2  AC-30        without --project-dir: same archive
    3  AC-15        every file 600, every directory 700 below /data/archive
    4  AC-32, B-11  dry run: exit 0, plan items, "nothing was written", tree unchanged
    5  AC-23        doc_command snapshot, dry-run
    6  AC-21, S-05  exec -u 0 --dry-run: exit 0, every check `ok`, the same checks as the default user's dry run in 4,
                    tree unchanged (R-05.7). Then exec -u 0 for real: owners 65532:65532; then default user succeeds; then uid 65532 deletes the root run's snapshot
    7  AC-21        fresh volume part or removed hash directory, run -u 0 without --project-dir: dry run, then real run: the dry run
                    gives `ok` for every check, both work, hash directory not created
    8  AC-38        stop, run -u 0: any -wal/-shm belongs to 65532; start: server active, accepts a write to acme

    server stopped from here on
    9  AC-43        -u 12345: required uid named. Root-owned link to a database of 65532: accepted.
                    Store and database root-owned (0755), default user: both owners, `chown -hR`
       S-09         store directory 0700 and database root-owned (R-05.10), in this order:
                    -u 0: both owners, `chown -hR` (not executed yet);
                    default user: store directory unreadable, printed_repair is one `chown -h`;
                    default user again: now both owners, printed_repair is `chown -hR`;
                    default user and -u 0 succeed, marker still in the store
       S-14         run --cap-drop SETUID -u 0: caller refused in both forms, dry run shows "archive permissions"
                    as "not determined" (D-093), tree unchanged (R-05.6)
    10 AC-44        store and database root-owned again, base 65532, -u 0: both owners, printed_repair, then root and default user succeed.
                    Base root-owned, database 65532: both owners, no chown, "without `-u 0`".
                    Linked database with a root-owned target outside the store directory: target named (D-095).
                    Store directory that links outside /data/.unimatrix and /data/archive, different owners: no chown (D-089)
    11 AC-45        owner 12345 at archive and at archive/acme; root-owned archive 0755 without archive/acme: refused, printed_repair, ok;
                    with a writable archive/acme: accepted; root-owned archive/acme 0755: refused, printed_repair, ok;
                    root-owned archive 0711 with a usable archive/acme: refused for the missing read permission,
                    printed_repair, ok (S-10, R-13.4).
                    Each in both forms, default user and -u 0; owner and mode unchanged by the refused command
    12 AC-46        root-owned 0700 directory under the base, and unreadable store acme itself, each as default user and with -u 0:
                    path, repair, no `project register`; another slug (beta) is refused too; printed_repair; ok
    13 AC-10 (d)    store beta at /data/archive/acme, then at /data/archive, in one-off containers:
                    --mount type=volume,src=$SNAP_VOL,dst=..,volume-subpath=.unimatrix/beta
                    `archive` is created as 65532 first. Docker without `volume-subpath`: the store is placed at that path;
                    the log says which form ran. Refused, the text names the store, store unchanged
    14 AC-23        doc_command repair-dir, repair-mode, repair-store on prepared faults, then delete-partial and delete-snapshot
    snapshot_slug_teardown; SNAP_UP=0
    log "... PASS snapshot gate"

snapshot_slug_teardown(): docker rm -f -v container; docker volume rm volume; both `|| true`
```

Every fault is undone or repaired before the next case. A case that needs a foreign owner uses `snap_change chown`. Volumes only, no bind mounts: in the dev container the daemon may run on the host.

## Evidence

Run after the last code change. Gate 3c cites the output, which must contain `ALL GATES PASSED`, `PASS snapshot gate` and the commit without "dirty".

## `strace` and root for the CLI tests (D-088)

This is a CI machinery change, to be called out at merge.

| File | Change |
|---|---|
| `.github/actions/t1-provision/action.yml` | New step before `just tools-check`, `if: inputs.nextest-deny == 'true'` (set by `rust-test` and `rust-test-arm64`; `deny` gets it too), `shell: bash`: `sudo -n apt-get update && sudo -n apt-get install -y --no-install-recommends strace`. No new input, so `t1-jobs.yml` is unchanged |
| `.devcontainer/Dockerfile` | `RUN apt-get update && apt-get install -y --no-install-recommends strace && rm -rf /var/lib/apt/lists/*` |
| `scripts/ci/rust-test.sh` | With the other prerequisites, before anything is built: `need_cmd "$G" strace`; `sudo -n true` fails and the user is not root -> `gate_error "$G" prereq "passwordless sudo missing (AC-49)"`. An `ERROR`, never a skip |
| `scripts/ci/test/quarantine.test.js` | It runs the real `rust-test.sh`, and the T1 job `ci-selftest` provisions only Node: `runRustTest` gets stubs, see below (D-093) |

The step stays in the action: `scripts/ci` recipes check prerequisites and do not install system packages, apart from `ort-install`.

`quarantine.test.js`:

```
runRustTest(env, opts = {}):
    beside the cargo stub in `bin`, each mode 0755:
        strace   "exit 0", left out if opts.noStrace
        sudo     "exit ${STUB_SUDO_RC:-0}"
        id       "echo 1000"                     // so the sudo check also runs when the test runs as root
    PATH: `bin` + process.env.PATH as today
          opts.noStrace: only `bin`, with links to the real tools that rust-test.sh and gate-lib.sh need until
          the check (bash, node, timeout, setsid, dirname, sed), so that an installed strace is not found
new tests:
    noStrace             -> exit 2, last line /^T1-GATE rust-test ERROR prereq .*strace/
    STUB_SUDO_RC = '1'   -> exit 2, last line /^T1-GATE rust-test ERROR prereq .*sudo/
    both: no `list.json` in T1_OUT, so nothing was built
```

The user check in `rust-test.sh` is `[ "$(id -u)" -eq 0 ] || sudo -n true`. Existing tests keep their assertions.

Test helpers in `tests/snapshot_common/mod.rs` (D-085), built on the binary and store fixtures of `verify_integration.rs` and `export_integration.rs`:

```
as_root(command, env):
    euid 0 -> run directly
    else   -> sudo -n env HOME=.. LD_LIBRARY_PATH=.. <command>       // sudo drops the environment
    sudo cannot run -> panic
strace(args): panic if strace cannot start; trace to a file in the test's temporary directory
```

- AC-49: `as_root(strace -f -e trace=<set*uid, set*gid, setgroups> -o <file> <binary> snapshot --slug ..)`, real and dry run, with a store base that is a link loop: no user change in the trace. A positive control on a normal store must show the switch, in the order groups, gid, uid.
- AC-41 needs `strace` but not root.
- Only the child is elevated, never the test process. What root creates in the temporary directory is removed through `as_root` or belongs to the caller after the switch.

## Error handling

`set -euo pipefail` of the parent applies. Status is captured with `|| rc=$?`, never through a pipe (#1211). `fail` exits 1; the trap runs the teardown.

## Key test scenarios

- Negative control (D-086): `release-gate-snapshot-slug-logic-test.sh` (test plan, C12) sources the smoke behind its guard, replaces `docker` and the parent's `vol` by stubs (`snap_look` goes through `vol`, `snap_change` through `docker`), and breaks one expectation per check. Each must exit non-zero with the text of that check. It is run by hand, because `release.yml` stays unchanged. Gate 3c cites the command, the commit and the output with the non-zero exit. Its name does not contain "smoke".
- After a pass and after a forced failure, no container or volume of the gate **or of the parent smoke** is left.
- `just ci-selftest` passes on a machine without `strace` and `sudo`.
- `release-gate-*-test.sh` still pass; the new file name does not contain "smoke".
- `wc -l docker-http-posture-smoke.sh` is at most 500.
