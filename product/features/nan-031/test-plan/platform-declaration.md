# C7 platform-declaration — Test Plan

Covers R-12; AC-11. Files: `lib/platform-modes.js` and its callers; `shim-entry.js` parity. New cases go in a small `test/platform-modes.test.js` and in existing caller suites.

## Declaration

- PD-01: `PLATFORM_MODES` is frozen, deeply. linux: `local`, `remote`; darwin and win32: `remote` only.
- PD-02: `supportsMode` for the three platforms × two modes. Unknown platforms (`freebsd`, `''`, `undefined`, `__proto__`, `constructor`): `local` is `false`, `remote` is `true` (ARCHITECTURE section 7). Unknown mode: `false`.
- PD-03: the module has no `require`. `just node-zero-deps` and `just node-size` pass; `lib/hook-client/**` has no diff.

## Callers (R-12 s2)

Run each on linux, darwin, win32 and `freebsd`, comparing with the behaviour before the change. Existing tests cover many cells; add only the missing ones.

| ID | Caller | Assert |
|---|---|---|
| PD-04a | `bin/unimatrix.js` pass-through | non-Linux: exact text `unimatrix: <cmd> requires the local server (Linux only)`, exit 1, binary not started (`runAs` helper in `launcher-hook.test.js`) |
| PD-04b | `init.js` local init | same error and text; Linux proceeds |
| PD-04c | `project-state.isInstalled` | transport and installed values from the existing table |
| PD-04d | `hook-route` (both uses) | the not-attached hint appears on Linux only; Linux with `install.json` continues |
| PD-04e | `resolve-runtime` | non-Linux: `binary` null, no throw |
| PD-04f | `install-store.copyBinaryPackage` | no platform package copied off Linux |
| PD-04g | `wire` | `requireBinary` default true only for local on Linux |

- PD-05: every pre-existing refusal test passes **unmodified**. CHK: `git diff` of those test files shows only the `suite-mode` line and clock changes.
- PD-06: the platform is read at call time, not at load. The `runAs` tests fake it in a child process.
- PD-07: CHK: a search of `bin/` and `lib/` for `"linux"` leaves only entries justified in the report: `shim-entry.js`, trust calls, package-name lookups.

## Parity and divergence

- PD-08: `shim-entry.installedDecision` and its hint agree with `supportsMode(p, "local")` for the four platforms. Control: a stubbed declaration that allows `local` on darwin fails the comparison.
- PD-09: divergence on the CI side is WG-03. `linuxLocal` follows the declaration: SM-10.

## Installed client (E12)

- PD-10: `npm pack --dry-run --json` lists `lib/platform-modes.js`. Installed from the packed tarball into a temporary HOME, the CLI's refusal under a faked darwin and its remote `init --bundle` both work (extend the existing install harness).
- PD-11 (R): on the Windows cells, the existing refusal and remote cases in `node-hook-client` and `node-wiring-e2e` pass unmodified. macOS if assigned.
