# Security Review: 1195-security-reviewer

PR #1199, HEAD `b4f6e35d`, base `ce4bc1db`

## Risk Level: low

## Summary
Docs-only change: no code, dependency, CI or script file is in the diff. The new commands fix the shared `vector/` problem as described and restrict the snapshot directory to its owner (0700), which it was not before. No blocking findings; three low-severity hardening points and one evidence correction.

## Findings

### 1. The parent `/tmp/eval` has a predictable name and may belong to someone else
- **Severity**: low (needs another local user on the same machine; existed before this PR)
- **Location**: `docs/testing/eval-harness.md:132-134, 909-911`; `docs/testing/eval-two-corpus-model.md:90-92`; TOML paths at `eval-harness.md:287, 929`
- **Description**: `mkdir -p /tmp/eval` succeeds if another user already created it. If it is writable by us, its owner can rename or replace `$SNAP_DIR` after the `mkdir -m 700`, because rename rights come from the parent, so the snapshot (full query history) can land in their directory. The profile TOMLs are read straight from `/tmp/eval`, outside the 0700 directory, and can set `nli_model_path`. From reading and permission rules; not reproduced.
- **Recommendation**: use a parent only the user can write, e.g. `~/unimatrix-eval`, or `SNAP_DIR=$(mktemp -d)`. Keep the TOMLs there too.
- **Blocking**: no

### 2. Each run now leaves another full copy of the query history
- **Severity**: low
- **Location**: `docs/testing/eval-harness.md:151-160`
- **Description**: a new directory per snapshot is right, but neither doc says to delete it afterwards. The only delete advice is for a failed snapshot. `scenarios.jsonl`, `results/` and `report.md` in it also hold query text.
- **Recommendation**: add "Delete the directory when you no longer need the results."
- **Blocking**: no

### 3. `$SNAP_DIR` is unquoted and not checked in the later steps
- **Severity**: low (robustness)
- **Location**: `docs/testing/eval-harness.md:192-193, 285-288, 402-404, 915-943`; `docs/testing/eval-two-corpus-model.md:95-100`
- **Description**: the snapshot command quotes it, the later ones do not. A directory with a space breaks them. If it is unset, paths become `/snap.db` and `/scenarios.jsonl`; `eval scenarios` then fails on the missing database, so no silent wrong result.
- **Recommendation**: `"$SNAP_DIR/..."` throughout.
- **Blocking**: no

### 4. Gate report count is not reproducible
- **Severity**: informational
- **Location**: `product/features/1195/reports/gate-bugfix-report.md`, "Verification check"
- **Description**: it says its grep matches 30 lines on origin/main. The same grep gives 25 lines (29 occurrences) at `ce4bc1db`. The conclusion holds: 0 on HEAD, more than 0 on main.
- **Blocking**: no

### Known, outside this PR
- `product/test/eval-baselines/snap-*/` is not in `.gitignore` (confirmed with `git check-ignore`). Unimatrix #6397 and #6386 put snapshots there, so `git add` would stage the full query history. The gate report notes it with no issue filed. File one.
- The code still allows several snapshots to share one `vector/`: #1190, open, release blocker. Snapshot files are still created 0644: #1194, open. The 0700 directory covers that only while the files stay in it.

## OWASP check

| Concern | Result |
|---|---|
| Injection | None. `date` output is digits and a hyphen; no untrusted input in the commands |
| Path traversal, input validation | No code changed. The guards in `snapshot.rs` are unchanged and accept a new empty directory |
| Access control | Better: 0700 directory. See finding 1 |
| Deserialization | No change |
| Data integrity | Better: each snapshot keeps its own index |
| Dependencies | None changed |
| Secrets | None in added lines; no hidden Unicode control characters; GitGuardian passes |

## Claims checked against the code
- `snapshot` writes `{out_parent}/vector/` and eval reads `{db_parent}/vector/`: correct (`snapshot.rs`, `eval/profile/layer.rs`).
- No old-style path is left in `docs/`: correct, 0 matches.
- A second `mkdir` on the same directory fails and stops the `&&` chain: confirmed by running it. `mkdir -m 700` gives mode 700.
- Project directories are recognised by `unimatrix.db`: correct. The active project's directories are also refused by path.
- Gate evidence was taken at `c3eb3733`; the only later commit adds the gate report and stall log. `just t1-evidence` on `b4f6e35d`: SCOPE-SKIP (exit 3), all 5 paths allowlisted.

Not run: the documented `unimatrix` commands. The tester's run of the walkthrough is taken from the issue.

## Blast Radius Assessment
Readers of two docs. Worst case if the text is wrong: an eval run on the wrong or an empty index gives plausible numbers that end up in `log.jsonl`. That is the existing bug, and this PR makes it less likely. No runtime component is affected.

## Regression Risk
Low. No code or tests use these paths. Someone who mixes old `/tmp/eval/` paths with the new ones gets a missing-file error or an old, mismatched pair; the new callout warns against using old shared directories.

## Minimal change
Yes. Two docs plus this bugfix's own records.

## PR Comments
- Posted 1 comment review on PR #1199
- Blocking findings: no

Unimatrix entries consulted: #6396, #6388, #6320

## Knowledge Stewardship
- Stored: nothing novel to store -- the shared-directory lesson is in #6396; findings 1-3 are specific to this PR
