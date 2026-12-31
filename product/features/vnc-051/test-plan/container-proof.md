# Test Plan: C12 container-proof

Files: `product/test/infra-001/scripts/snapshot-slug-lib.sh` (new), `docker-http-posture-smoke.sh`, `justfile`. Risks: R-02, R-05 (Critical), R-13, R-20. Level Image. B-01, B-02, B-05, B-11.

## Recipe `just docker-smoke`

It does not exist today and is created here (D-047, D-079).

| Check | Expected |
|---|---|
| `just --list` | Shows `docker-smoke` |
| `IMAGE=x just docker-smoke` | Ignores `IMAGE` and builds from the working tree |
| `DOCKER_HOST=unix:///nonexistent just docker-smoke` | Non-zero, `T1-GATE docker-smoke FAIL`. The smoke's exit 3 is not a pass (#5180) |
| Normal run | `ALL GATES PASSED` and `T1-GATE docker-smoke PASS` |

## Gate rules

- Own container and volume. `snapshot_slug_teardown` runs from `cleanup`, also after a failure: afterwards `docker ps -a` and `docker volume ls` show nothing of this run. Nothing is removed that the run did not create. The forced failure is made inside the gate function, and the parent's own volume `uni-783-data-*` must be gone too.
- Files are inspected and changed with busybox on the same volume; `docker exec` runs only `unimatrix`.
- stdout, stderr and exit code of every command are captured, and shown on failure (#5266), without tokens. No `| grep -q` under `pipefail` (#6451).
- Every refusal asserts the exit code, the specific text and an unchanged listing (`find` with owner, mode, size) of `/data`. After each case the gate restores the state, and a normal snapshot succeeds.
- Repair commands are taken from the command's own output, with only `<mount>` replaced by the volume name, and then executed.

## Scenarios

| ID | Covers | Steps and assertions |
|---|---|---|
| S-01 | AC-01, B-01, AC-09 | Marker written through the server; `docker exec <c> unimatrix --project-dir /data snapshot --slug <slug>`; exit 0; stdout one path under `/data/archive/<slug>/`; marker in the copy; a second write through the server succeeds; other stores unchanged |
| S-02 | AC-30, B-05 | Same without `--project-dir`; same place; no new directory under `/data/.unimatrix` |
| S-03 | AC-15 | All files 0600, directories 0700, owner 65532 |
| S-04 | AC-32, B-11 | `--dry-run`: plan, guards, exit 0, listing of `/data` unchanged |
| S-05 | AC-21, B-02, R-05.1, .2, .7 | `-u 0`, with and without `--project-dir`, hash store missing in the second case and not created; dry run gives the same guard results; every new entry 65532:65532; then a default-user run succeeds, and a busybox container with `-u 65532:65532` deletes the root run's snapshot |
| S-06 | AC-38, R-05.4 | Server stopped; root run in a one-off container; `-wal`/`-shm` belong to 65532; server starts and a write succeeds |
| S-07 | AC-43 | `-u 12345`: refused, required uid 65532 named. Store and database owned by root, run as default user: see S-09. Root-owned link to a database of 65532: accepted |
| S-08 | AC-44, D-068 | (a) root-owned database, base 65532, `-u 0`: both owners, printed `chown -hR` executed, then root and default user succeed. (b) base owned by root, database 65532, `-u 0`: both owners, no `chown`, hint to run without `-u 0`. (c) linked `unimatrix.db` with root-owned target: target named, no command for it. (d) store directory linked to `/data/elsewhere/<slug>`, database root-owned, `-u 0`: both owners, no `chown` command (D-089). (e) `unimatrix.db` linked to a root-owned file inside the same store directory, `-u 0`: the text does not claim that the target stays unchanged; after the printed `chown -hR` the file belongs to 65532 and the snapshot succeeds (D-095) |
| S-09 | R-05.10 | Store directory 0700 and database root-owned: root gets the owner refusal; default user gets the unreadable directory; after `chown -h` the owner refusal; after `chown -hR` success |
| S-10 | AC-45, R-13.4 | Foreign owner (12345) at both levels: refused. Root-owned `archive` 0755 without `archive/<slug>`: refused with `chown`, no `chmod`. Root-owned `archive` 0755 with `archive/<slug>` of 65532: accepted. Root-owned `archive/<slug>` 0755: refused. Root-owned `archive` 0711: refused (read permission). Each in both forms; owner and mode unchanged by the command; printed repair executed |
| S-11 | AC-46 | Root-owned 0700 directory beside the store, made as in ADR-002 (`health` as root with another `--project-dir`), and as the source store's own directory with a database of 65532. Default user and `-u 0`; another slug is refused too; printed `chown -h` executed; snapshot succeeds |
| S-12 | AC-23, R-20.2 | Documented commands: snapshot, dry run, repairs, busybox deletion of a snapshot and of a `.partial` directory. The commands are read from the marked blocks of `docs/client-setup.md`, so docs and gate cannot drift; a missing block fails. **Shell (D-097):** the Rust tests run the repairs with bash, so the image has to prove the rest. Each block runs unchanged. The unimatrix image has no shell, so `docker exec` and `docker run` pass the arguments directly; a command that needs one, such as `sh -c 'rm -r .../*.partial'`, uses the shell of the busybox image, never bash inside the container. One printed repair for a directory with a control character in its name also runs through `busybox sh -c`, which has to accept `$'...'`. The root-owned store is repaired with `chown -hR` only, and its data is still there afterwards (D-084). After the deletion the stores and other slugs' snapshots are unchanged |
| S-13 | AC-10 (d) | Store mounted at `/data/archive/<slug>` and at `/data/archive`, in one-off containers: `--mount type=volume,src=<vol>,dst=..,volume-subpath=.unimatrix/<slug>`. `archive` is created as 65532 first, or its owner is refused before the mount is looked at. The text names the store. If the Docker version lacks `volume-subpath`: a store placed at that path, as AC-10 allows; the log says which form ran |
| S-14 | R-05.6 | `--cap-drop SETUID -u 0`: caller refused in both forms, "archive permissions" "not determined" (D-093), nothing created |

In the dev container the Docker daemon may run on the host, so host paths in `-v` do not match. Use volumes, not bind mounts.

## Negative controls (R-02.3)

Pattern #6452: `release-gate-snapshot-slug-logic-test.sh` sources the smoke behind its guard, replaces `docker` and `vol` with stubs (`vol` is the inspection helper of the parent smoke; it reads `$VOL`, so the helper `snap_look` calls it with `local VOL="$SNAP_VOL"`. Only that helper sets it, never the gate function: if `fail` exits there, the parent's `cleanup` trap would see the local value, delete the gate's volume and leak its own. The same holds for `CNAME`, `PORT` and `TMP`. The library does not redefine `vol`, because the parent's gates use it read-only on the shared volume), and shows that each check turns red: wrong owner, mode 0644, empty stdout, two lines on stdout, exit 0 on a refusal, changed listing, missing repair. The message of the child appears in the output. Also a green case, so that the stubs are not red for another reason.

It is run by hand (D-086), because `release.yml` does not change: `bash product/test/infra-001/scripts/release-gate-snapshot-slug-logic-test.sh`. Gate 3c cites the command, the commit and the output that shows the non-zero exit of the broken gate. The test itself exits 0 when every broken case was red, so it prints the exit code of each case.

## Existing scripts

- `docker-http-posture-smoke.sh` stays at 500 lines or fewer; the older gates pass in the same run.
- `release-gate-bundle-static-test.sh` and the other `release-gate-*-test.sh` files pass locally; the new library's name does not contain "smoke".

## Evidence for Gate 3c

Clean work tree, commit recorded before the run and equal to the one the gate logs, output lines as above, date. The commit is no older than the last code change. "Runs at release" is not evidence.
