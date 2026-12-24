# C7 platform-declaration (JS)

**Purpose:** one platform-to-mode map (ADR-004 #6071, FR-24, FR-25). Refusal text and behaviour do not change.

## lib/platform-modes.js (new, no requires)

```
"use strict";
PLATFORM_MODES = Object.freeze({
  linux:  Object.freeze(["local", "remote"]),
  darwin: Object.freeze(["remote"]),
  win32:  Object.freeze(["remote"]),
})

supportsMode(platform, mode) -> boolean
    own property check on PLATFORM_MODES (so "constructor" is not a platform)
    unknown platform: return mode === "remote"
    return PLATFORM_MODES[platform].includes(mode)

module.exports = { PLATFORM_MODES, supportsMode }
```

The sources say only that an unknown platform has no local mode. `remote` stays allowed because today's checks refuse only local mode there.

## Callers

Replace the test, keep the text and control flow.

| Place | Now | New |
|---|---|---|
| `bin/unimatrix.js:272` | `process.platform !== "linux"` | `!supportsMode(process.platform, "local")` |
| `lib/init.js:522` | `platform !== "linux"` | `!supportsMode(platform, "local")` |
| `lib/project-state.js:125` | `platform !== "linux"` | `!supportsMode(platform, "local")` |
| `lib/hook-route.js:42,48` | `platform === "linux"` | `supportsMode(platform, "local")` |
| `lib/resolve-runtime.js:165` | `p.platform !== "linux"` | `!supportsMode(p.platform, "local")` |
| `lib/install-store.js:102` | `platform === "linux" ? PLATFORMS[..] : null` | `supportsMode(platform, "local") ? PLATFORMS[..] : null` |
| `lib/wire.js:165` | `platform === "linux"` | `supportsMode(platform, "local")` |

- `lib/shim-entry.js:102,143,145` stays literal. `lib/trust.js` and `lib/hook-client/**` are not touched.
- `bin/unimatrix.js` requires the module inside `passThrough`, as it does for others, so remote paths load nothing new.
- The package `files` list already ships `lib/`.
- Other `platform === "win32"` checks are about OS shape, not mode. Leave them.

## Errors

None. Both functions are total.

## Key test scenarios

- Existing refusal tests pass unmodified.
- For each caller: linux, darwin, win32 and an unknown platform give the result the old expression gave.
- Shim parity, in `shim-entry.test.js`: for each platform, `shim-entry`'s installed decision equals `project-state.isInstalled`, with local allowed only where `supportsMode(platform, "local")`. If the shim's function is not exported, drive it through its existing test route; do not add an export to the trusted file without raising it.
- A changed declaration (test double) makes the parity test and the registry check fail.
- The packed tarball contains `lib/platform-modes.js` and the installed CLI refuses local mode as before.
