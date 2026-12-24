# nan-031-agent-3-provisioning Report (C6, build-order step 1)

## Changed
- `.github/actions/t1-provision/action.yml`
  - Both `install-action` uses pinned to `b1bff72f9b577aab3eca17ec2d85fb5926c2c457 # v2.90.19`. No other pin changed.
  - `id: rust-cache` on the rust-cache step; new action output `rust-cache-hit`.

Not done, by assignment: prune script, `prune-noncode` input, prune step and recipe (step 2). The `build` job output is C2 (step 3).

## Verification
- The SHA equals upstream tag v2.90.19 (`gh api`).
- just 1.59.0, cargo-nextest 0.9.152 and cargo-deny 0.21.0 are all in the manifests at that SHA. Linux x64 and Windows x64 hashes equal the release asset digests.
- rust-cache at its pinned SHA sets `cache-hit` to `true` or `false` on every restore path. The output is empty when `rust` is not `'true'`.
- YAML parses; no `${{` in any `run:`.
- `node --test scripts/ci/test/guard.test.js`: 26 pass, 0 fail. `just one-method-guard`: PASS.
- PR-12 (REV): met. PR-14 and PR-18 need a real CI run; not run.
- Hook-client size gate: not applicable, no `lib/hook-client` change.

## Issues
- None blocking.
- `fallback: none` (recommended by #6063) is not set: neither the pseudocode nor an ADR asks for it. A later tool bump missing from the manifest would again install unverified through cargo-binstall.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6063 (check manifests on every install-action bump) applied; #6077 and #6099 read as binding ADRs
- Stored: nothing novel to store -- the manifest check is already #6063 and the cache semantics are in #6077

Unimatrix entries consulted: #6063, #6077, #6099
