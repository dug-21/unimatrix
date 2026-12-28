---
name: "uni-release"
description: "Version bump, changelog generation, tag, and push to trigger the release pipeline."
---

# /uni-release — Create a Unimatrix Release

## Inputs

From the invoker:
- Bump level: `major`, `minor`, or `patch` — OR an explicit semver string (e.g. `0.7.0`).

If no bump level is provided, ask the user before proceeding.

---

## Pre-flight Checks

1. Ensure the worktree is clean (no uncommitted changes):
   ```bash
   git status --porcelain
   ```
   If output is non-empty, stop with: **"Clean worktree required for release. Commit or stash changes first."**

2. Ensure you are on a branch that can be pushed (typically `main` or a release branch).

3. Ensure the local branch is in sync with origin:
   ```bash
   git fetch origin
   git rev-parse HEAD
   git rev-parse @{u}
   ```
   If the two hashes differ, stop with: **"Local branch is not in sync with origin. Pull or rebase before releasing."**
   A stale base cuts the release from old code and gives the CHANGELOG the wrong range.

---

## Step 1: Read Current Version

Read `[workspace.package] version` from the root `Cargo.toml`:

```bash
grep -m1 'version' Cargo.toml | head -1
```

Look inside the `[workspace.package]` section for the `version = "X.Y.Z"` line. Parse the current version string.

---

## Step 2: Compute New Version

- **If bump level** (`major` / `minor` / `patch`):
  - Parse current version as `MAJOR.MINOR.PATCH`.
  - `patch` -> `MAJOR.MINOR.(PATCH+1)`
  - `minor` -> `MAJOR.(MINOR+1).0`
  - `major` -> `(MAJOR+1).0.0`

- **If explicit version string**:
  - Validate it matches `X.Y.Z` where X, Y, Z are non-negative integers.
  - Validate it is strictly greater than the current version.
  - If invalid, stop with a diagnostic error.

Check that the git tag `v{new_version}` does not already exist:
```bash
git tag -l "v{new_version}"
git ls-remote --tags origin "v{new_version}"
```
If either command prints output, stop with: **"Tag v{new_version} already exists."**

---

## Step 3: Update Root Cargo.toml

Edit the `[workspace.package]` section in the root `Cargo.toml`:
- Change `version = "{old_version}"` to `version = "{new_version}"`.

All 9 workspace crates use `version.workspace = true` and inherit automatically.

---

## Step 4: Update npm package.json Files

Update these files with the new version:

1. **`packages/unimatrix/package.json`**:
   - Set `"version"` to `"{new_version}"`.
   - Set `"optionalDependencies"."@dug-21/unimatrix-linux-x64"` to `"{new_version}"`.
   - Set `"optionalDependencies"."@dug-21/unimatrix-linux-arm64"` to `"{new_version}"`.

2. **`packages/unimatrix-linux-x64/package.json`**:
   - Set `"version"` to `"{new_version}"`.

3. **`packages/unimatrix-linux-arm64/package.json`**:
   - Set `"version"` to `"{new_version}"`.

---

## Step 5: Generate CHANGELOG.md

1. Find the previous release tag:
   ```bash
   git describe --tags --abbrev=0 --match "v*" 2>/dev/null
   ```
   If no prior tag exists, use the first commit as the range start.

2. Collect conventional commits in the range `{previous_tag}..HEAD`:
   ```bash
   git log {previous_tag}..HEAD --format="%H %s"
   ```

3. Classify each commit:
   - Starts with `feat:` or `feat(` -> **Features** (strip prefix for display).
   - Starts with `fix:` or `fix(` -> **Fixes** (strip prefix for display).
   - Contains `BREAKING CHANGE` in the body OR has `!:` in the subject -> **Breaking Changes**.
   - All other prefixes (`docs:`, `test:`, `chore:`, etc.) -> skip.

4. Build the new changelog section:
   ```
   ## [{new_version}] - {YYYY-MM-DD}

   ### Breaking Changes
   - {message}

   ### Features
   - {message}

   ### Fixes
   - {message}
   ```
   Omit any section that has zero entries. Use today's date.

5. If `CHANGELOG.md` does not exist, create it with this header:
   ```
   # Changelog

   All notable changes to Unimatrix are documented here.
   Format based on [Keep a Changelog](https://keepachangelog.com/).
   ```

6. **Prepend** the new section after the header (before any existing release sections).

---

## Step 6: Verify Build

Run a build check to confirm the version change does not break compilation:
```bash
just rust-test-build
```
This compiles **and links test targets** (no test run) — matching what the release workflow's `build-linux`
jobs actually build (`cargo test`). A plain `cargo check --workspace` skips `#[cfg(test)]` and
test-target code, so a test-only compile break slips past this gate and only surfaces *after* the
tag is public — requiring tag surgery to recover (v0.11.1 incident, #937). Compiling test targets
here catches that class cheaply, pre-tag.

If this fails, stop with: **"Build check failed after version update. Review changes before releasing."**

---

## Step 7a: Sync protocols/ Distribution Copies

Copy the six protocol files from the internal `.claude/protocols/uni/` directory
to two locations: the repo-root `protocols/` (for repo users) and
`packages/unimatrix/protocols/` (for npm — npm resolves `files` relative to the
package directory, not the repo root):

```bash
# Repo-root copy (for users who clone the repo)
cp .claude/protocols/uni/uni-design-protocol.md protocols/uni-design-protocol.md
cp .claude/protocols/uni/uni-delivery-protocol.md protocols/uni-delivery-protocol.md
cp .claude/protocols/uni/uni-bugfix-protocol.md protocols/uni-bugfix-protocol.md
cp .claude/protocols/uni/uni-agent-routing.md protocols/uni-agent-routing.md
cp .claude/protocols/uni/uni-primary-authority.md protocols/uni-primary-authority.md
cp .claude/protocols/uni/uni-research-protocol.md protocols/uni-research-protocol.md
cp protocols/README.md protocols/README.md  # already exists; update if changed

# npm package copy (what npm pack actually includes)
cp .claude/protocols/uni/uni-design-protocol.md packages/unimatrix/protocols/uni-design-protocol.md
cp .claude/protocols/uni/uni-delivery-protocol.md packages/unimatrix/protocols/uni-delivery-protocol.md
cp .claude/protocols/uni/uni-bugfix-protocol.md packages/unimatrix/protocols/uni-bugfix-protocol.md
cp .claude/protocols/uni/uni-agent-routing.md packages/unimatrix/protocols/uni-agent-routing.md
cp .claude/protocols/uni/uni-primary-authority.md packages/unimatrix/protocols/uni-primary-authority.md
cp .claude/protocols/uni/uni-research-protocol.md packages/unimatrix/protocols/uni-research-protocol.md
cp protocols/README.md packages/unimatrix/protocols/README.md
```

Verify each copy is identical to its source (run for both destinations):

```bash
diff .claude/protocols/uni/uni-design-protocol.md protocols/uni-design-protocol.md
diff .claude/protocols/uni/uni-delivery-protocol.md protocols/uni-delivery-protocol.md
diff .claude/protocols/uni/uni-bugfix-protocol.md protocols/uni-bugfix-protocol.md
diff .claude/protocols/uni/uni-agent-routing.md protocols/uni-agent-routing.md
diff .claude/protocols/uni/uni-primary-authority.md protocols/uni-primary-authority.md
diff .claude/protocols/uni/uni-research-protocol.md protocols/uni-research-protocol.md
diff protocols/uni-design-protocol.md packages/unimatrix/protocols/uni-design-protocol.md
diff protocols/uni-delivery-protocol.md packages/unimatrix/protocols/uni-delivery-protocol.md
diff protocols/uni-bugfix-protocol.md packages/unimatrix/protocols/uni-bugfix-protocol.md
diff protocols/uni-agent-routing.md packages/unimatrix/protocols/uni-agent-routing.md
diff protocols/uni-primary-authority.md packages/unimatrix/protocols/uni-primary-authority.md
diff protocols/uni-research-protocol.md packages/unimatrix/protocols/uni-research-protocol.md
diff protocols/README.md packages/unimatrix/protocols/README.md
```

All diffs must produce zero output. The `.claude/protocols/uni/` directory is the
source of truth — apply any needed corrections there first, then re-copy both.

---

## Step 7b: Sync uni-retro Distribution Copies

Copy the uni-retro skill to two locations: the repo-root `skills/uni-retro/` (for
repo users) and `packages/unimatrix/skills/uni-retro/` (for npm):

```bash
cp .claude/skills/uni-retro/SKILL.md skills/uni-retro/SKILL.md
cp .claude/skills/uni-retro/SKILL.md packages/unimatrix/skills/uni-retro/SKILL.md
```

Verify both copies are identical to their source:

```bash
diff .claude/skills/uni-retro/SKILL.md skills/uni-retro/SKILL.md
diff .claude/skills/uni-retro/SKILL.md packages/unimatrix/skills/uni-retro/SKILL.md
```

Both diffs must produce zero output.

---

## Step 7: Create Release Commit

Stage only the release-related files:
```bash
git add Cargo.toml Cargo.lock packages/unimatrix/package.json packages/unimatrix-linux-x64/package.json packages/unimatrix-linux-arm64/package.json CHANGELOG.md protocols/ skills/uni-retro/ packages/unimatrix/protocols/ packages/unimatrix/skills/uni-retro/
```

Commit with the release message:
```bash
git commit -m "release: v{new_version}"
```

---

## Step 8: Create Git Tag

```bash
git tag "v{new_version}"
```

---

## Step 9: Push Commit and Tag

Push the commit and the tag in one atomic push, so the server accepts both or neither:
```bash
git push --atomic origin HEAD "v{new_version}"
```
Run it unpiped (no `| tail`, `| head`, etc.) and check its exit code. A pipe hides a failed push.

If the push is rejected, delete the local tag and stop:
```bash
git tag -d "v{new_version}"
```
Stop with: **"Atomic push rejected. Nothing was released. Resolve and re-run."**

Then verify the remote state:
```bash
git rev-parse HEAD
git ls-remote origin "refs/tags/v{new_version}" "refs/heads/$(git branch --show-current)"
```
Both remote refs must equal the local `HEAD` hash. If either differs or is missing, stop with:
**"Remote tag or branch does not match the release commit."** The release pipeline may need to be cancelled.

The tag push triggers the release pipeline defined in `.github/workflows/release.yml`.

---

## Step 10: Print Summary

```
Release v{new_version} complete.

Version: {old_version} -> {new_version}

Files modified:
  - Cargo.toml (workspace version)
  - Cargo.lock
  - packages/unimatrix/package.json
  - packages/unimatrix-linux-x64/package.json
  - packages/unimatrix-linux-arm64/package.json
  - CHANGELOG.md
  - protocols/ (synced from .claude/protocols/uni/ — repo-root copy)
  - packages/unimatrix/protocols/ (npm-distributed copy)
  - skills/uni-retro/SKILL.md (synced from .claude/skills/uni-retro/ — repo-root copy)
  - packages/unimatrix/skills/uni-retro/SKILL.md (npm-distributed copy)

Git:
  - Commit: release: v{new_version}
  - Tag: v{new_version}
  - Pushed to origin

CI pipeline: https://github.com/dug-21/unimatrix/actions
```

---

## Error Reference

| Condition | Action |
|-----------|--------|
| No bump level or version provided | Ask the user to specify one |
| Invalid explicit version (not semver) | Stop with diagnostic |
| New version <= current version | Stop: "New version must be greater than {current}" |
| Git tag already exists | Stop: "Tag v{version} already exists" |
| Uncommitted changes in worktree | Stop: "Clean worktree required for release" |
| Local HEAD differs from upstream after fetch | Stop: "Local branch is not in sync with origin" |
| Tag exists on origin | Stop: "Tag v{version} already exists" |
| Atomic push rejected | Delete local tag; stop: "Atomic push rejected" |
| Remote tag or branch head ≠ release commit | Stop: "Remote tag or branch does not match the release commit" |
| `just rust-test-build` fails | Stop: "Build check failed, review changes" |
