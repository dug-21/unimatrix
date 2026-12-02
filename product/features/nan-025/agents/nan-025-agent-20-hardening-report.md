# nan-025-agent-20-hardening report

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- no directly matching entry for this task; related: #5971/#5128 (Linux-only local gates), #5973 (edge CI canonical model).
- Stored: nothing novel to store -- change is a mechanical hardening per D-038/D-042.

## Files modified
- .github/workflows/t1-jobs.yml: `persist-credentials: false` added to all 21 `actions/checkout` steps (merged into existing `with:` where `fetch-depth: 0` was present). SHA pins unchanged.
- .github/CODEOWNERS (new): comment + `/.github/`, `/scripts/ci/`, `/justfile` owned by `@dug-21`.

## Not changed
- t1.yml, t1-pr.yml: no checkout steps (callers only). .github/actions/t1-provision/action.yml: no checkout.

## Verification
- Python YAML parse: all checkout steps in t1*.yml have `persist-credentials: false` (21/21 in t1-jobs.yml, 0 bad).
- Static: no `${{` inside any `run:` body in t1-jobs.yml.
- `node scripts/ci/one-method-guard.js`: PASS, 0 retired forms in 57 files.
- actionlint: not installed, not run.
- package.json / lockfile untouched.

## Credential audit (would persisted token be needed?)
- No `git push` or `git fetch` anywhere in scripts/ci/*.sh, scripts/ci/*.js, or justfile.
- Git usage is read-only local: rev-parse, status, diff, cat-file, merge-base. negative-proof-scope.sh uses `origin/main` (ref already fetched by fetch-depth 0 job; public repo, no token needed).
- `gh` usage is confined to scripts/ci/t1-evidence.js (`gh run list`, `gh api`), invoked only via `just t1-evidence` locally, not from any workflow. It authenticates via gh's own token, not the persisted git credential.
- Concern: none that would break. Not verified by running CI.

## Concerns
- actionlint unavailable; YAML syntax validated via PyYAML only.
- Working tree already had unrelated modifications (DECISIONS.md, STALLS.md, PRFAQ.md) before this task; not touched, not committed.
