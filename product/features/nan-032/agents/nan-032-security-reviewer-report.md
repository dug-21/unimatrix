# Security Review: nan-032-security-reviewer

PR #1152, HEAD 08f9c593. Risk Level: **low**. Blocking findings: **no**.
PR comment: https://github.com/dug-21/unimatrix/pull/1152#pullrequestreview-6516197041

Reviewed `origin/main...08f9c593`: all workflow, script, crate and package changes.

**Findings (none blocking)**

1. **Low: `justfile:108`, unquoted interpolation.** `ci-cache-purge` puts `{{mode}}` inside shell double quotes, so an argument containing `"` or `$()` runs as shell (confirmed with `just -n`). Only a local caller can supply it, and CI never runs this recipe, so no trust boundary is crossed. Several older recipes do the same. Suggest `{{quote(mode)}}`.
2. **Low: `pr-cache-clean.yml` header is too broad.** "Runs base-branch code only" is true of the checked-out script. The workflow file itself comes from the PR's merge commit, so a same-repo PR can change it. That needs write access, which already allows any workflow, so nothing is gained (accepted in ADR-004 #6233). Fork PRs get a read-only token.
3. **Low: test coverage.** `test_panic_in_rebuild_keeps_old_graph` now panics when the graph is constructed, not during an insert. The same `catch_unwind` covers both, but the insert case is no longer exercised.
4. **Low: arm64 behaviour.** `DistDot` accepts non-unit vectors on arm64 where x86 panics, so the failure there is silent wrong ranking. It predates this PR and is tracked in #1148.
5. **Info: the Node floor is advisory.** `engines` only warns by default, and the clients have no runtime version check. Node 18/20 installs keep running, untested.

**Checked**

- **Injection:** PR number, branch and repository reach the clean-up script through `env`, with no `${{ }}` in `run:`. Refs are URL-encoded, `gh` is called without a shell, and log output is escaped.
- **Access control:** `permissions: {}` at workflow level; the job adds only `actions: write`, `contents: read`, `pull-requests: read`. No `pull_request_target`; `persist-credentials: false`. T1 stays read-only.
- **Deletion scope:** exact ref match, `main` always kept, deletes by integer id. Incomplete or malformed lists stop before any delete.
- **Input validation:** API rows are type-checked; unexpected manifest values read `unknown`.
- **Gate integrity:** the verdict needs every arm64 gating job to succeed, and a runner of the wrong architecture is an error.
- **Dependencies:** no Cargo or npm dependency added. The `checkout`, `setup-python` and `install-action` SHAs match their stated tags. The arm64 ONNX Runtime wheel is hash-checked.
- **Secrets:** none found in the diff by pattern scan.

**Blast radius:** the worst case for the clean-up is deleting live caches, which costs cold CI runs, not data. The worst case for the gate changes is a false green on arm64. A missing arm64 runner blocks merges (fails closed, accepted in D-019). No shipped Rust or client runtime code changes.

**Regression:** `ci-selftest` files pass locally, 433/433 on Node 18.20.8. T1 on this HEAD was still running at review time, so this review does not vouch for its result.

## Knowledge Stewardship
- Queried: context_briefing, context_search
- Stored: nothing novel to store -- the findings are specific to this PR

Unimatrix entries consulted: #6221, #6233, #6234
