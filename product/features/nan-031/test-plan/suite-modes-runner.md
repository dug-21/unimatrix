# C8 suite-modes-runner — Test Plan

Covers R-11, R-13, R-18; AC-09, 10, 18. Files: `run-hook-client.js`, `helpers/suite-modes.js`, `helpers/linux-local.js`, mode line in 97 test files.

**Placement matters.** Windows runs only the `hook-client` and `wiring-e2e` sets. Runner tests that must hold on Windows go in `test/hook-client/run-hook-client.test.js` (`remote`). Audit tests are platform-neutral and go in `test/suite-modes.test.js`.
Fixture test files are generated in a temp directory at run time. A committed hanging or failing `*.test.js` would be claimed as an orphan or run. The runner itself removes `NODE_TEST_CONTEXT` from its children; RN-01 run inside `node --test` proves it (OVERVIEW, trap 5). Every generated file has a mode line and at least one static `it()` or `test()` call, except in RN-03. Otherwise it fails as "no tests" and the case proves nothing.

## Declaration and audit

- SM-01: `modeOf`: `// suite-mode: local` and `remote` accepted on lines 1 to 5, alone or after `"use strict";`; CRLF accepted. Missing, on line 6, duplicate, conflicting, misspelt or wrong-case: error.
- SM-02: `auditSuites` finding, naming the file, for each: undeclared; duplicate; invalid; `local` without a local primitive; `remote` with one and no exception; stale exception (primitive gone); exception for a missing file.
- SM-03 (AC-09): a copy of `transport-uds.test.js` declared `remote` fails.
- SM-04: each listed primitive triggers on its own: UDS stub helpers, `makeUdsIngress`, `real-server`, `layer2-fixtures`, `fake-package`, `E2E_SERVER_BINARY`, `transport-uds`, `net`. Module primitives need a `require` or `import`; identifiers count anywhere in the text, comments included.
- SM-04a: the audit reads text, so fixture strings in `suite-modes.test.js` are **built by concatenation** (`"start" + "UdsStubServer"`, `"req" + "uire("`). Written literally, they would flag this `remote` file itself, and SM-06 allows no exception for it. SM-05 shows that the file is clean. The same rule holds for `run-hook-client.test.js`.
- SM-05: the assembled path: `just node-audit-suites` exits 0 on the repository, and exits 1 naming the file with an undeclared file added, and with a mis-declared UDS suite added (CHK in a scratch worktree; E11).
- SM-06: the real tree has exactly the 11 `local` files and these exception entries, each with a reason: `index`, `index-decoration`, `c14-claude`, `c14-codex`, `codex-detect`, `init-preflight`, `mcp-stdio-spawn`, `bridge-headless-root`. There is **no** `c14-opencode` entry (D-044): the file uses no local-only primitive, so adding one fails the audit as stale. The orphan audit and the double-claim check still work.
- SM-07: known limit recorded: a UDS opened through an unlisted primitive is not found.

## Selection and guards

- SM-08: with a faked platform, darwin and win32 drop every `local` file and print each name; linux drops none.
- SM-09: selection empty after filtering: non-zero, message says so. The existing `win32` clean skip of `package` and `opencode-plugin` stays exit 0.
- SM-10: `linuxLocal` keeps its shape: `{}` on linux; `{skip: <same text>}` elsewhere.
- SM-11: `requireLocalMode(name)` throws off Linux, naming the helper. Each helper that opens a UDS or starts a server calls it. In the `hook-client` set, so Windows exercises the real throw.
- SM-11a: `c14-claude` and `c14-codex` create the UDS ingress in `before` only when `linuxLocal.skip` is unset. With darwin faked, neither hook throws, the local cases skip, and the codex cloud cases still run over the HTTP ingress. No case is lost.
- SM-12 (R, AC-09): executed-file lists from the Windows cells contain no `local` file; the dropped names are printed.

## Per-file runner

- RN-01: failing file first, middle and last of three: exit non-zero, file named, the other two ran.
- RN-02: crash by signal (`process.abort`), `process.exit(3)`, syntax error, uncaught error after the tests ended: non-zero, file named.
- RN-03: file with no static `it()` or `test()` call: non-zero, named (R-13 s2). `node --test` alone reports it as passed, so the runner uses `count()` from `check-test-count.js`. Control: all 97 real files count at least one.
- RN-04: all pass: exit 0. Control for RN-01 to RN-03.
- RN-05: hung file with a short limit (test seam, not an environment switch in CI): `TIMEOUT <file> after <n> s`, where `<n>` is the **actual** limit passed to `runFiles` (2 s prints `2 s`, not `180 s`); others still run, non-zero.
- RN-06: hung file with a live grandchild: both processes gone afterwards, on Linux **and Windows**.
- RN-07: `T1_DEADLINE_EPOCH_MS` earlier than the file limit, later than it, and already past: the earlier limit applies. Running files named as killed, never-started files listed, non-zero.
- RN-08: deadline `abc`, empty string, `-1`, `1.5`, 10 digits (seconds instead of milliseconds): fails with a message; never treated as no limit. Unset: no deadline.
- RN-09: deadline hit while a serial set is on its second of four files: files three and four listed as not started.
- RN-10: serial sets never overlap two files; `hook-client` does run in parallel (overlap recorded by fixture files).
- RN-11: output of a file is printed as one block. More than 1 MB of output is neither truncated nor deadlocked.
- RN-12: `--only`, `--include-layer2`, every `--set` and an unknown set select what they do today; the `home-guard` scrub reaches each child; arguments and paths with spaces work.
- RN-14: SIGTERM to the runner kills its running children and exits non-zero (Linux).

The default limit is 180 s and is asserted as a constant. No retry on timeout.

## Counts (SR-14, case level)

- SM-20 (CHK): per platform and set, compare case names before and after. Permitted losses are only: macOS `transport-uds` 33 (the file now has 42; the 9 added by C9 are new and Linux-only, so they are not losses), `parity-uds-framing` 10, `parity-uds-sync-stdout` 5; Windows `parity-uds-framing` 10, `parity-uds-sync-stdout` 5. Any other loss is justified per case. macOS comes from the fake-platform selection unless a runner is assigned.
- SM-21: `just node-test-count` passes; every baseline edit has a reason. Files at their size cap did not grow.
- RN-13 (R): file and case counts per cell equal the baseline less SM-20's losses; each Node job stays within its 8 min limit. Compare suite time with the last run before the change.

Real: CAN-5 on Linux and Windows cells.
