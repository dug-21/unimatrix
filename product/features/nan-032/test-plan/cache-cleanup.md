# C10 Cache clean-up: test plan

Files: `ci-cache.js`, `pr-cache-clean.yml`, `justfile` recipes. Risks: R-26 to R-30. ACs: 25, 26, 27, 28.

All selftests assert the exit code, the last marker **and** the recorded `DELETE` ids. Where nothing may be deleted, the assertion is "no DELETE call". Selftests must be green before the first real `apply`.

## Close (`ci-cache.js pr-close`)

| ID | Case | Expected |
|---|---|---|
| C-1 | Entries on `refs/heads/feature-x` and `refs/pull/12/merge`, more than 100, among others | Exactly those ids deleted; exit 0; `T1-GATE ci-cache-pr-close PASS pr=12 deleted=<k> bytes=<b>` with the right sums |
| C-2 | No caches | Exit 0, `deleted=0 bytes=0` |
| C-3 | Fork PR, head branch equal to `T1_MAIN` | Only the merge ref; entries of the main ref kept |
| C-4 | Same repository, head branch equal to `T1_MAIN` | Same |
| C-5 | Another open PR of this repository has the same head branch | Branch entries kept, merge ref deleted. A fork PR with that branch name does not protect them |
| C-6 | PR is open again | Exit 0, nothing deleted |
| C-7 | PR 1 with `refs/pull/12/merge` present; `feature-x` with `feature-x2`; branch names with `#`, `&`, a newline, `T1-GATE` text | Only exact refs; the request is URL-encoded; output on one escaped line |
| C-8 | Number missing, `abc`, `-1`, `12;x`; each failed read; failed delete; 404 on delete; entry left | 2 without any request; 2; 2; treated as gone, 0; 1 |
| CX-1 | `PR_HEAD_REPO` empty (deleted fork), head branch `T1_MAIN`, then an ordinary one | Only the merge ref; not a bad input |
| CX-2 | Open PR with `head_repo` `null` and the same branch name | Protects no branch; no throw |
| CX-3 | More than 100 open PRs, the one sharing the branch on the last page | Branch kept |
| CX-4 | PR list truncated at 30 and at 100 rows: the check request returns another PR | Exit 2, no DELETE |
| CX-5 | The API ignores the `ref` filter and returns other refs | Script compares again: only exact refs deleted |

## Purge

| ID | Case | Expected |
|---|---|---|
| C-9 | No argument | Every entry printed as `keep` or `delete` with id, ref, key, size; no DELETE; exit 0 |
| C-10 | `T1_MAIN`, head branch of an open same-repo PR, `refs/pull/<n>/merge` of open PRs (fork included); a branch without a PR, a closed PR, a tag | First group kept, second deleted |
| C-11 | Default branch other than `T1_MAIN`; each read fails; truncated PR list | Exit 2, no DELETE |
| C-12 | Second list holds a new entry to delete | Exit 1 |
| CP-1 | Open fork PR with head branch `foo` | `refs/heads/foo` is deleted |
| CP-2 | More than 100 entries and more than 100 open PRs | All pages read |
| CP-3 | Unknown argument (`aply`) | Exit 2, no DELETE |
| CP-4 | 404 on delete | Not an error |

`planPrClose` and `planPurge` also get direct table tests with the signatures of ARCH 12.

## Usage

| ID | Case | Expected |
|---|---|---|
| CU-1 | Entries over two pages | Sums per ref, then `caches entries=<n> bytes=<b>`; no DELETE |
| CU-2 | No entries | `entries=0 bytes=0`, exit 0 |
| CU-3 | List fails | Exit 2, no total printed |

One case per exit code 0, 1, 2 runs through `just`.

## Inspection of `pr-cache-clean.yml` (with `ci-cache.js`, security reviewer)

- Trigger only `pull_request` `types: [closed]`. `permissions: {}`; the job has `actions: write`, `contents: read`, `pull-requests: read`; no secret; `timeout-minutes` set.
- Checkout of the base ref with `persist-credentials: false`; PR code never checked out. No `${{` inside `run:`; PR values through `env`.
- Fork condition present; action SHAs already in use; no `t1-provision`; no registry row; no workflow calls the purge.
- T1 workflows still have read-only permissions.

## Real purge (AC-25), once, after commit P and before the dry run

1. Record 1. 2. No T1 or release run in progress on another branch (list quoted). 3. Plain purge list read; every `keep` and `delete` checked against the open PRs. 4. `apply` until exit 0. 5. Record 2.

Compare by entry id: deleted ids equal the listed `delete` ids; no id of `T1_MAIN` or an open PR is missing afterwards. Explain entries that differ for another reason.

## Real close (AC-26)

On the K4 PR, steps in runner-proof. Expected: marker `PASS pr=<n> deleted=2`, both seed entries gone, every other entry of the list before still there, log shows the base commit. If GitHub starts no run, AC-26 is pending until the first PR closed after merge.

## Records (AC-28)

Each: full `just ci-cache-usage` output, date, SHA, open PRs. The third follows the merge push's T1 run and this PR's `pr-cache-clean`, as a comment on #1133. The merge recommendation names who takes it. AC-28 is pending until then.

Known leftovers are listed in the evidence, not tested: conflict close, a T1 run saving after the close, branches without a PR, fork model caches.
