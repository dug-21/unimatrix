# Canary Evidence: nan-031

Expected markers are committed before the branch is pushed (#6039). Observed values are added afterwards.

## Ordinary canaries

Base: `1a61652f`, whose own T1 run [51502558225](https://github.com/dug-21/unimatrix/actions/runs/51502558225) is green. One break per branch.

| ID | Branch | Break | Expected |
|---|---|---|---|
| CAN-1 | `canary/nan-031-01-mcp-response` | `context_status` without a topic returns an internal error (`mcp/tools.rs`, rustfmt and clippy clean) | scope `code=true`; `T1-GATE infra-smoke FAIL` with failed + error at least 1; `negative-proof ERROR` through its control; verdict red naming `infra-smoke` |
| CAN-2 | `canary/nan-031-02-install-layout` | `install-store.js` writes a second credstore-shaped directory (`bin/remote.json`) | `T1-GATE init-temp-home FAIL`; `negative-proof ERROR` through its control; verdict red naming `init-temp-home`. Other Node cells may be red |
| CAN-3 | `canary/nan-031-03-retired-form` | a retired command form appended to `CLAUDE.md` | scope job fails, every gate skipped, verdict `FAIL` and its own log prints `CLAUDE.md:102` |
| CAN-4 | `canary/nan-031-04-scope-crash` | `exit 1` at the top of `t1-scope.sh` | the guard step still runs; every gate skipped; verdict `FAIL` naming scope, not `SCOPE-SKIP` |
| CAN-5 | `canary/nan-031-05-hung-file` | `test/hook-client/zz-canary-hang.test.js`, `remote`, one `it()` that never ends | `TIMEOUT hook-client/zz-canary-hang.test.js after 180 s` on Linux and Windows; the other files run; the `node-hook-client` cells are red within minutes; verdict red |
| CAN-6 | `canary/nan-031-06-macos-unassigned` | `runs-on` of `macos-remote` is a label no runner has | T1 completes green and `just t1-evidence` exits 0 while the macOS job is queued; `just t1-macos-status` prints `pending`, exit 1. After a cancel: summary and record `missing`, reader exit 1 |

CAN-6 is run twice. Attempt 1 (base `1a61652f`) was cancelled early, because the first real run had already shown that `t1-macos.js` did not know the job result `abandoned`. Attempt 2 is cut from the tip with the fix (`86f67446`) and must also give the reason `cancelled before provisioning (unassigned or superseded)`.

## Stand-in main

S is `canary/nan-031-main`: the feature tip plus one substitution commit.

| Step | Push | Expected |
|---|---|---|
| 0 | none | `git diff --name-only <tip> <S>` lists `change-base.sh`, `t1-runs.js`, `main-pin.test.js`, `t1.yml`, `t1-macos.yml` and nothing else; with the name replaced back each file equals the tip's byte for byte; `just ci-selftest` green on S |
| 1 | S, new branch | full run, base reason names a zero `before`, verdict `PASS`; `just t1-main-status` exit 0, `PASS`, names this run |
| 2 | `canary/nan-031-same` at S | full run, reason `empty diff` |
| 3 | `canary/nan-031-docs`: S + a doc, a protocol and a skill file | only `scope` and `t1-verdict` run; `T1-GATE t1-verdict SCOPE-SKIP` with base S and reason; `t1-gates.json` `outcome=scope-skip` |
| 3a | none | `just t1-evidence` exit 3, `SCOPE-SKIP`, `CI machinery unchanged` |
| 3b | none | macOS record `scope=non-code`, `outcome=missing`, `not required: non-code change`; `just t1-macos-status` exit 3 |
| 3c | draft PR to `main`, closed unmerged | `gh pr checks --required` exit 0, `t1 / t1-verdict` pass |
| 4 | `canary/nan-031-guard`: S + a retired form in `.claude/rules/rust-workspace.md` | no gate runs; verdict `FAIL` and its log prints `.claude/rules/rust-workspace.md:<line>` |
| 5 | docs-only commit to S | `SCOPE-SKIP`, base = step 1's SHA through `event.before`; `t1-main-status` exit 0, step 1's run, `newer_skipped=1`; `t1-evidence` exit 1 naming `just t1-main-status`; `CI machinery unknown` |
| 6 | A (breaks `rust-fmt`), then B and C (docs-only), three pushes to S | B and C are green skips that end before A; none is cancelled; A red at `rust-fmt`; `t1-main-status` exit 1 `failed`, names A; macOS runs of B and C uncancelled |
| 7 | delete every branch | `git ls-remote --heads origin 'canary/*'` empty |
