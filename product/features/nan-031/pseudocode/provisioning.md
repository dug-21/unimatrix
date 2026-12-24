# C6 provisioning (YAML, bash)

**Purpose:** install-action pin (AC-14), prune of non-code paths (ADR-003 #6099), rust-cache hit output (ADR-008 #6077).

Files: `.github/actions/t1-provision/action.yml`, `scripts/ci/noncode-prune.sh` (new). Recipe `t1-prune-noncode`, **no OS attribute**: it runs on Linux, Windows and macOS (`bash scripts/ci/noncode-prune.sh`, same form as `e2e-cert`).

**Order:** step 1 lands the pin, then the `rust-cache-hit` output. Step 2 lands the prune (script, input, step, recipe) after C1, which provides `change-base.sh` and `noncode-paths.txt`. Do not push between steps 2 and 3 (OVERVIEW).

## action.yml

```
inputs.prune-noncode: default 'true'; description: delete allowlisted non-code files before the gate
outputs.rust-cache-hit: value: ${{ steps.rust-cache.outputs.cache-hit }}

steps:
  - install-action pinned to b1bff72f9b577aab3eca17ec2d85fb5926c2c457 # v2.90.19   (both uses; SHA as in commit f7d1df27)
  - if: inputs.prune-noncode == 'true'       # directly after the first just install
    shell: bash
    run: just t1-prune-noncode
  - ... existing steps unchanged ...
  - rust-cache step gains id: rust-cache
```

Take only the pin from `f7d1df27`, not its Intel runner change (D-004). With `rust: 'false'` the output is empty, which reads as unknown.

## noncode-prune.sh

```
G=t1-prune-noncode
source gate-lib.sh, change-base.sh
# both needed: dev shells and tools often export CI=true, only a GitHub runner sets the other
CI != true or GITHUB_ACTIONS != true -> gate_error G guard "refusing: deletes work-tree files, needs CI=true and GITHUB_ACTIONS=true"
cd to repo top or gate_error
read_noncode_patterns scripts/ci/noncode-paths.txt || gate_error G allowlist "allowlist $NC_ERROR; nothing deleted"
list = mktemp or gate_error
git ls-files -z -- ':(glob)<each pattern>' > list        rc != 0 -> gate_error G git

# 1. check everything before touching anything
bad = 0; total = 0
while IFS= read -r -d '' f:
    total++
    for root in CODE_ROOTS: f starts with root -> bad++; print "  code file matched: <esc_path f>" (first 20)
bad > 0 -> gate_error G code-root "allowlist matches <bad> file(s) under a code root; nothing deleted"

# 2. prune
total == 0 -> gate_warn G empty "pruned=0"               # visible, not silent
git update-index -z --skip-worktree --stdin < list       rc != 0 -> gate_error G index
xargs -0 rm -f -- < list                                 rc != 0 -> gate_error G delete
gate_pass G "pruned=<total>"
```

- Compare roots as literal prefixes (quote the root in the pattern).
- `rm` removes a symlink, never its target. git tracks no file through a symlink, so no path leads outside the tree.
- **Idempotent:** `negative-proof` provisions twice and `macos-remote` four times. `ls-files` reads the index, so later runs list the same files and `rm -f` ignores missing ones.
- `git status` stays clean, so `binary-verify` sees a clean build.

## Errors

Exit 2 with nothing deleted: `CI` or `GITHUB_ACTIONS` is not `true`, allowlist invalid, code root matched. Exit 2 also on a git or delete error, which fails the job.

## Key test scenarios

- Without `CI=true`, without `GITHUB_ACTIONS=true`, or without both: exit 2, tree untouched.
- Allowlist gains `scripts/ci/test/**`: exit 2, names files, nothing deleted, no `S` flag in `git ls-files -v`. Same for one line under each other code root and for a bad line after good ones.
- Invalid allowlist: exit 2, nothing deleted. Same parse result as `t1-scope` on the same file.
- Symlink pruned, target kept. Second run passes. `git status --porcelain` is empty afterwards.
- A fake gate that reads an allowlisted file by name fails after the prune.
- Real run: every gate log shows `pruned=` above 0; test counts equal the unpruned baseline.
