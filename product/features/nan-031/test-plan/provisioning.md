# C6 provisioning — Test Plan

Covers R-03, R-04, R-10, R-19; AC-12, 14. Files: `t1-provision/action.yml`, `noncode-prune.sh`. Tests: `scripts/ci/test/prune.test.js`, only in temporary repositories (OVERVIEW, trap 2).

The fixture has files under each code root, allowlisted docs, and a copy of the real allowlist. "Untouched" means the work tree is identical, `git status --porcelain` is empty, and `git ls-files -v` shows no `S` entry.

## Prune

- PR-01: `CI=true` and `GITHUB_ACTIONS=true`, valid list: every allowlisted tracked file is gone, all others remain, `git status --porcelain` is empty, `skip-worktree` set, count printed and equal to the number deleted, exit 0.
- PR-02 (D-057): each of `CI` and `GITHUB_ACTIONS` unset, empty, `false` or `1` while the other is `true`, and both unset: exit 2, untouched.
- PR-03: list gains `scripts/ci/test/**`: exit 2, matching files named, **untouched**. This is the line that would delete its own selftests.
- PR-04: one line under each code root in turn (`crates/x/**`, `packages/x/**`, `patches/**`, `scripts/**`, `.github/**`, `.cargo/**`, `product/test/**`): exit 2, untouched.
- PR-05: the bad line placed after 22 valid ones: exit 2, untouched. No partial deletion.
- PR-06: invalid, empty or missing list: exit 2, untouched, line number named where there is one.
- PR-07: allowlisted symlink (as under `.agents/skills/`) pointing at a directory of kept files: only the link goes; the target's files remain. A pattern with no match is fine; if **nothing** matches, the result is WARN `pruned=0`, exit 0, so it is visible.
- PR-08: names with spaces, newline and non-ASCII are deleted correctly; an **untracked** file under an allowlisted path stays.
- PR-09: decay control: a small script that reads an allowlisted file by name passes before the prune and fails after it.
- PR-10: a second run in the same tree exits 0.
- PR-11: bash 3.2 rules as SC-35.

## Action

- PR-12 (REV): both `install-action` uses are pinned to the v2.90.19 commit SHA; version comment matches; no other pin changed.
- PR-13 (REV): `prune-noncode` defaults to `'true'` and is compared as a string; `'false'` only in the `scope` jobs (both workflows) and `t1-verdict`. `macos-status` and `macos-remote` keep the default (ADR-003). The prune step runs after `just` is installed and before any gate.
- PR-13a (REV): no push between build-order steps 2 and 3 (ARCHITECTURE section 3). Until the guard moves to the scope job, the prune deletes files it reads and it exits 2.
- PR-14 (R): `rust-cache-hit` reaches `t1-gates.json`: FB-1 and FB-2 values agree with the rust-cache log line of `build` (`No cache found` or `full match: true`).

## Real (first full run)

- PR-15: each gate log shows a non-zero pruned count, equal across jobs at one SHA. Run once on Windows and, if assigned, on macOS.
- PR-16: counts for `rust-test`, `infra-smoke`, `negative-proof`, `ci-selftest` and all Windows cells equal the unpruned baseline, plus or minus the listed new, moved and removed cases.
- PR-17: `binary-verify` reports `dirty=false`.
- PR-18 (AC-14): all gating Windows cells green on image `20261213.340.1` or later. Cite the image version from the job log and the run ID.
