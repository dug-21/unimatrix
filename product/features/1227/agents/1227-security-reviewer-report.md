# Security Review: 1227-security-reviewer

PR #1234, HEAD 446b4a43c4bb592a9486d10f00dd2b8194bdb7ec

**Risk level: medium. Blocking findings: none.** The source changes are low risk. The medium rating is for the new compiler, which builds every shipped binary.

### 1. Rust 1.101.0 has open miscompilation bugs that 1.89.0 does not (medium, non-blocking)
- **Location**: `justfile:6`, `.github/workflows/release.yml:31,125`, `Dockerfile:12`
- I ran four open upstream reproducers on x86_64 at `-O0` and `-O3`. Two give wrong results on 1.101.0 at `-O3` and correct results on 1.89.0. Both are safe Rust, and the release profile uses `-O3`.
  - [rust-lang/rust#164295](https://github.com/rust-lang/rust/issues/164295): a loop counter is off by one after a vectorized loop.
  - [rust-lang/rust#166733](https://github.com/rust-lang/rust/issues/166733): an `f64` value is zeroed in vectorized code.
- The other two (#165528, #164667) did not reproduce on 1.101.0.
- **T1 would not reliably catch this.** `just rust-test` builds unoptimized, except for the `anndists` crate. Only the smoke, wiring and parity gates use the release binary.
- **I found no sign that this codebase is affected.** I ran the workspace library unit tests with `--release` on 1.101.0: 6763 passed, 0 failed, 29 ignored. This excludes `tests/` integration tests and arm64. It lowers the risk but does not rule it out.
- **Recommendation**: before the next tag, check for a 1.101.1 that fixes these. The exact pin means it will not arrive by itself. As a follow-up, add a `--release` unit test run to T1.

### 2. The arm64 Docker image is first built at the tag (medium, non-blocking, accepted in D-006)
- **Location**: `.github/workflows/release.yml:208-210, 700-703`
- `package-npm` depends only on the two binary builds. If the arm64 image fails, npm can already be published, and npm versions cannot be replaced.
- **Recommendation**: build the arm64 image without pushing it before the tag.

### 3. `dtolnay/rust-toolchain@1.101.0` is a branch, not a fixed commit (low, non-blocking, predates this PR)
- **Location**: `.github/workflows/release.yml:10-13,31,125`
- The ref fixes the compiler version, not the action's code. Both build jobs inherit `contents: write`, `id-token: write` and `packages: write`, so a compromised action could publish.
- **Recommendation**: follow-up to pin the action by SHA with an explicit `toolchain:` input, and give the build jobs `contents: read`. `toolchain-guard` reads the version from the ref, so it must change too.

### 4. `toolchain-guard` ignores the patch version (low, non-blocking, tracked in #1232)
- A later bump to 1.101.1 in `justfile` alone would pass, so T1 and the release could use different compilers.

### Checked, no finding
- **`seam.rs`**: only the lint `allow` is added. The slug allowlist body is unchanged, and `ProjectSlug(...)` is constructed only inside `try_from`.
- **`distill_scope.rs`**: `is_none_or(is_match)` is equivalent to the old code. With no pattern it still returns true, and the phase and anchor checks still run first.
- **`hook.rs`**: equivalent. A missing or non-boolean `interrupted` still means no failure.
- **`digest.rs`**: test only, and it covers the same slots, 7 to 31.
- **Dependencies**: `Cargo.lock` is unchanged. The 27 advisory and 6 license warnings are not from this PR; the investigator got the same counts on 1.89.0.
- **OWASP and secrets**: no new input, deserialization, SQL, shell, path or access-control code, and no credentials in the diff.
- **Scope**: the agent, protocol and rules edits change one comment each. The mirrors match their sources.

### Blast radius and regression risk
- **Worst case**: a miscompiled release binary silently returns wrong results or stores wrong data while the unoptimized tests pass. An error in the two boolean edits would only affect distill filtering or Bash failure tracking.
- **Regression risk**: low for the source edits. Source builds now need Rust 1.101, which is documented.
- **Not covered**: macOS CI was cancelled, and no Docker image was built from this commit.

## PR Comments
- Posted 1 review comment on PR #1234: https://github.com/dug-21/unimatrix/pull/1234#pullrequestreview-6568660897
- Blocking findings: no

## Knowledge Stewardship
- Queried: context_briefing, context_search, context_get -- #5983, #6477
- Stored: nothing novel to store -- the findings are specific to this compiler version or already tracked; #6477 covers pin-bump checks

Unimatrix entries consulted: #5983, #6477
