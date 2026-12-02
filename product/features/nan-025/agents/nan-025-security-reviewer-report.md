## Security review (nan-025-security-reviewer) — Risk: LOW, no blocking findings

**Verified**
- Triggers: `t1.yml` push (all branches, no tags) + dispatch; `t1-pr.yml` `pull_request` gated to fork heads. No `pull_request_target`, no `secrets.*`, `permissions: contents: read` on all three workflows; repo default token is also `read`.
- Expression injection: no `${{ }}` in any `run:` body. Event data reaches scripts only via `env:` (`NP_EVENT/NP_REF/NP_BEFORE`, `T1_NEEDS`). Logged paths and messages go through `gh_escape`.
- Supply chain: every action is SHA-pinned. All 8 SHAs match their tagged versions (checked via `gh api`). `just`/nextest/deny pinned and checked with `tools-check`. ORT uses `pip download --require-hashes`. Model is sha256-checked against `model.lock` after restore and after download, and fails closed (exit 2).
- Artifacts: download-artifact reads only the same run. `binary-verify` requires `build-info.sha == HEAD` and rejects dirty builds in CI. Public artifacts (junit, smoke json, t1-gates, latency) hold no secrets. The e2e TLS key stays in `RUNNER_TEMP` and is not uploaded.
- Fault injection: the shim is harness-side and is copied into a tmp dir at run time. Grepping `crates/` for `NEGATIVE_PROOF`, fault-injection or shim identifiers finds nothing. The crate diffs are test-only, plus a `#[allow(clippy::question_mark)]` on `ceiling_from` that does not change behaviour.
- All script subprocess calls use argv arrays. The only `shell:` is in `tools-check.js`: win32, fixed args.

**Findings (non-blocking)**
1. **Low — checkout keeps credentials.** `actions/checkout` runs without `persist-credentials: false`, so the read-only job token sits in `.git/config` while PR code runs. Impact is small (read-only, job-scoped). Hardening: set `persist-credentials: false`. Public `origin main` fetches work without auth.
2. **Low — `py-deps` has no hashes.** `requirements-infra.txt` pins exact versions but not hashes. Add `--require-hashes` to match the ORT installer.
3. **Low — advisories are warn-only.** `rust-workspace.md` changes "cargo audit must pass" to `just deny` warn-only. CI still gains automation, since cargo audit never ran in CI before. A RUSTSEC advisory still won't block merge. Recommend a follow-up issue to flip `deny_advisories_mode` to `deny`.
4. **Low — TLS provisioning test quarantined.** `cert_provisioner::test_concurrent_first_boot_converges` (#757) is quarantined, so T1 no longer covers concurrent TLS cert/key convergence. The flake may be a real race in `load_or_generate_cert`, not test noise. Key mode 0600 is still covered by `test_key_written_mode_0600`. Triage #757 as a possible product bug.
5. **Info — T1 is not enforced yet.** `main` protection has `required_status_checks: null`, 0 required approvals and no CODEOWNERS. T1 stays advisory until the D-025 handoff makes `t1 / t1-verdict` required. Fork PRs run their own copy of `t1-jobs.yml` and `scripts/ci`, so a fork can turn the verdict green by editing CI. Reviewing `.github/**`, `scripts/ci/**` and `justfile` changes is the control; CODEOWNERS on those paths is recommended.
6. **Info — justfile argument interpolation.** `e2e-cert`, `infra-suite`, `init-temp-home-*` and `latency-report` put `{{arg}}` straight into shell text. CI passes only fixed `$RUNNER_TEMP` paths, so this affects local runs only.
