# Scope Risk Assessment: vnc-051

"D-nnn" is `DECISIONS.md`, "AC-nn" is `SCOPE.md`, "#nnnn" is a Unimatrix entry (GitHub issues are written "GH #nnn").

## User-Facing Entry Points & Behavioral Outcomes

| Entry point (how the user/agent actually invokes it) | Path-independent outcome they must observe |
|---|---|
| `docker compose exec unimatrix unimatrix --project-dir /data snapshot --slug <slug>`, server running | Exit 0; a new directory under `/data/archive/<slug>/` holds that slug's data, and its path is printed. The server keeps serving and every store is unchanged |
| Same, with `exec -u 0` | Same; the server's user can read and delete the result, and its next snapshot succeeds |
| Same, repeated or in parallel | Each run gives its own snapshot; earlier ones are unchanged |
| Same, interrupted | Nothing looks like a finished snapshot; the next run succeeds |
| `snapshot --slug <slug>` without `--project-dir`, in the container or on a workstation | Either a snapshot at the documented place, with its path printed, or an error. Never a success at a place the operator does not expect (place undecided, SR-01) |
| `snapshot --slug <unknown, reserved or invalid>` | Non-zero exit with the reason; nothing created |
| `snapshot --slug` with `--out`, or neither | Usage error; nothing created |
| `snapshot --out <path>` (local) | As today, but owner-only files, refusal of anything that exists at the path, and a retry that works after a failure |
| `eval run --db <finished snapshot>` | Vector search finds the entries of the saved index. If it is missing, partial or unusable, the operator was told when the snapshot was taken |
| Any command on a project whose own `vector` is a dangling link | An error that names the path and says the target is missing |

## Open Item: what `<base>` means in D-017

Not decided here. The documented container command gives `/data/archive` under both options, so the container ACs cannot reveal a wrong choice.

| Aspect | Option A: `<base>` is `--project-dir` (or its default) | Option B: `<base>` is the parent of the store base (`$HOME`) |
|---|---|---|
| Container, flag omitted | High: `/home/nonroot/archive`, outside the volume. Success is reported and the snapshot is lost when the container is recreated | Low: `/data/archive` |
| Workstation | High: `<repo>/archive` in a git tree, not ignored; full query history can be committed (NFR-07) | Med: `~/archive`, a common name. An existing directory keeps its looser mode; an existing link blocks the command (D-018) |
| Same slug, different `--project-dir` or working directory | Med: one store's snapshots spread over several archives | Low: one archive per store base |
| Archive inside the store base | Med: with `--project-dir ~/.unimatrix`; relies on the AC-10 refusal | Low: a sibling by construction |
| Fit with D-017 and ADR #5693 | Matches the wording of D-017, not its rationale; adds a second location rule | Matches the rationale; contradicts the wording, so the register must be amended |
| Tests | Low: follows the test's project directory | Med: existing tests pass a bare temp directory as the store base, so its parent is the shared `/tmp`: `/tmp/archive` would collide and leak |

## Technology Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-02 | The 0600 and no-write-through-links guarantees depend on `VACUUM INTO` accepting an existing empty file. Tested with SQLite 3.40.1, not the bundled version | High | Low | Prove it on the bundled SQLite before the design relies on it; keep a regression test |
| SR-03 | The index is a moving set of files with no lock against the server: three renames, compaction in between, `vector_map` copied at another moment | Med | Med | Define "consistent" once (checksums plus ID overlap against the copied database), bound the retries, and state the result when they run out |
| SR-04 | ID overlap does not prove that index and database belong together: every project numbers from 0 (#6427). A foreign index in the source passes all checks | Med | Low | Do not present the check as an identity check, in messages or docs; GH #1190 owns that |
| SR-05 | A long `VACUUM INTO` holds a read snapshot, so the live WAL cannot be reset. WAL and snapshot grow on the same volume, and a full disk stops the server's writes | High | Low | Decide whether to check free space first; document the space needed; a disk-full failure must clean up after itself |
| SR-06 | The rename to the final name can become durable before the data does. After a host crash, a damaged snapshot looks complete (Goal 5). AC-29 covers only SIGKILL | Med | Low | Require files and directories to be synced before the rename |

## Scope Boundary Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-01 | `<base>` is undecided (table above). Work on the container path alone would settle it by accident | High | High | Do not finalise the archive location or its docs until the human decides. Then amend D-017 and add an AC for the run without `--project-dir` |
| SR-07 | "Never writes into any store" (D-003) reads as absolute, but ADR #6416 has gaps: stores under another base, unreadable directories, links created after the check | High | Low | List what slug mode closes and what remains. SCOPE.md accepts the gaps only for `--out`; residual gaps in slug mode need a human decision |
| SR-08 | Snapshots are never pruned, stay after `project delete --purge`, and are in `/data` backups. A later project with the same slug shares the directory | Med | High | Accepted (D-006, D-011). AC-23 docs are the only control, so treat them as deliverables |
| SR-09 | Seven hardening items change local `--out` mode, which D-008 calls unchanged | Med | Med | List each local change and test it; anything unlisted is a regression |

## Integration Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---------|------|----------|------------|----------------|
| SR-10 | The rule for the server's user reads the hash data directory. Slug mode must neither create it nor require it (AC-11), so with it missing the owner lookup fails (AC-21) | Med | Med | Define the owner source when the hash directory is missing |
| SR-11 | As root, creating and handing over files in directories the server's user controls can be redirected through links or renames (#6263, #6298) | High | Low | Hand over only what this run created, through open handles; never change the owner of existing entries |
| SR-12 | Stores can link into the archive, and some links resolve only once the archive directories exist. A check made only before creation misses them (#6435) | High | Med | Check again after creation, for both `.partial` and final path, and remove only the levels this run created |
| SR-13 | The GH #1204 fix is in code the server and most commands run at startup | High | Low | Change only the error text; prove that valid links and missing directories behave as before |
| SR-14 | Container facts (user, umask, argument order, volume) are missed by static review (#4582) | Med | Med | Run AC-01, AC-15 and AC-21 in the real image, not only in host tests |

## Path-Divergence Risks

| Risk ID | Entry point | Divergence (path that works vs. path the user invokes) | Recommendation |
|---|---|---|---|
| SR-15 | `snapshot --slug` without `--project-dir`, or with another `HOME` | Works in the documented command. Otherwise store and archive can be on different roots, and the command still succeeds | Print the resolved store and snapshot paths; test these invocations from the CLI |
| SR-16 | `--project-dir <dir> snapshot --slug` | The flag does not select the store, yet the unknown-slug error advises checking `--project-dir`. An operator who expects it to select the store gets another one's data | Say in help and error text what the flag affects in slug mode |
| SR-17 | `eval run` on a slug snapshot | A command-level test passes while eval finds nothing, as when snapshots had no index at all (#6438) | Test the round trip: seed, save the index, snapshot by slug, run eval, assert non-empty results. Assert the warnings from the CLI |

## Assumptions

- **Background Research, "Existing code to reuse":** `resolve_paths` creates nothing. If wrong, slug mode writes to the hash store.
- **"What the command touches inside a store":** a read-only open succeeds for every store the server can use. With no fallback (D-021), an exception means no snapshot.
- **"The vector index on disk lags":** data IDs are never reused (GH #1118). If wrong, a straddled compaction gives wrong results, not missing ones.
- **"Unresolved":** the container image keeps `HOME=/data`. Under option B, an operator override moves the archive.
- **Constraints, "Sequenced before #1229":** no other change to snapshot or store paths lands first.

## Design Recommendations

- Get the `<base>` decision before fixing the archive location (SR-01, SR-15, SR-16).
- Specify store protection as one check with a stated order: before creation, after creation, cleanup (SR-07, SR-11, SR-12).
- Specify "finished snapshot" once: consistent, synced, owned by the server's user, renamed (SR-03, SR-06, SR-10).
- Write each accepted residual gap into the ADR #6416 update (SR-04, SR-07).
