# C8 suite-modes-runner (JS)

**Purpose:** mode per test file, selection and audit by mode (ADR-005 #6072), one process per file with a kill limit (ADR-007 #6086). Needs C7.

## test/helpers/suite-modes.js (new)

```
modeOf(text) -> { mode } | { error }
    look at the first 5 lines (strip CR)
    find every "// suite-mode:" and take the rest of the line, trimmed
    none -> error "undeclared"; more than one -> error "duplicate"
    value not exactly "local" or "remote" -> error "invalid mode"

PRIMITIVES = [ { name, re } ]
    "uds-stub"          startUdsStubServer | startUdsBlackholeServer
    "makeUdsIngress"    identifier
    "real-server", "layer2-fixtures", "fake-package", "transport-uds"   require/import of that module
    "E2E_SERVER_BINARY" identifier
    "net"               require/import of "net" or "node:net"

EXCEPTIONS = [ { file, primitive, reason } ]        # ARCH 7 table, one entry per file and primitive

auditSuites(files) -> findings[]                    # files: [{ rel, text }], pure
    for each file:
        m = modeOf(text); error -> finding "<rel>: <error>"; continue
        used = primitives found in text
        local  and used empty                       -> "<rel>: declared local but uses no local-only primitive"
        remote and p in used without an exception   -> "<rel>: declared remote but uses <p>"
    for each exception: file absent, file not remote, or primitive not used -> "stale exception <file> <p>"
```

Entries: `index.test.js` and `index-decoration.test.js`: `transport-uds`. `bridge-headless-root`: `net`. `codex-detect`, `init-preflight`, `mcp-stdio-spawn`: `fake-package`. `c14-claude`, `c14-codex`: `makeUdsIngress`. `c14-opencode` uses no listed primitive and gets no entry (D-044).

## test/helpers/linux-local.js

```
LOCAL = supportsMode(process.platform, "local")
linuxLocal = LOCAL ? {} : { skip: <same text as today> }
requireLocalMode(name): if !LOCAL throw Error("<name> needs local mode, which <platform> does not support; guard the case with linuxLocal")
```

Call `requireLocalMode` first in `startUdsStubServer`, `startUdsBlackholeServer`, `makeUdsIngress` and `startRealServer`. `fake-package.supported` uses `supportsMode` for its platform part.

**Needed with this:** `c14-claude.test.js:47` and `c14-codex.test.js:88` call `makeUdsIngress` in an unguarded `before`, which now throws on macOS. Create the UDS ingress there only when `linuxLocal.skip` is unset. In `c14-codex` the HTTP ingress in the same `before` must still be created. No case is lost.

## Mode line in 97 files

- Files starting with `"use strict";` (90): `"use strict"; // suite-mode: <mode>`.
- The 7 OpenCode files start with `// @ts-check`: add the comment as a new line 2, so the directive stays alone on its line.
- `local`: the 11 files of ARCH 7. All others `remote`, including `benchmark-spawn.test.js`.

## test/run-hook-client.js

Move the script body under `if (require.main === module)`, so tests can import `runFiles` and `parseDeadline`. Set names, `--only`, `--include-layer2`, the Windows skip of `package` and `opencode-plugin`, and the orphan and double-claim checks stay.

```
FILE_TIMEOUT_MS = 180000

selectByMode(files):
    for f: m = modeOf(read f); error -> print and exit 1
           !supportsMode(process.platform, m.mode) -> print "dropped (mode <m>, <platform>): <rel>"; skip
    nothing left -> print error, exit 1

parseDeadline(value) -> number | null
    undefined -> null
    not 13 digits (empty included) -> throw "invalid T1_DEADLINE_EPOCH_MS"        # never "no limit"

runFiles(files, { concurrency, fileTimeoutMs, deadline }) -> Promise<exitCode>
    queue = files in order; running = Map; failed = []; unstarted = []; stopped = false
    a file with 0 static it()/test() sites (count() of check-test-count.js) -> failed "no tests"; not started
    if deadline: at that time (at once if past): stopped = true; unstarted = rest of queue;
        kill every running file; print "DEADLINE <rel> still running" per file
    start next while running < concurrency and not stopped:
        env = process.env without NODE_TEST_CONTEXT           # else a nested run reports to the parent and exits 0
        child = spawn(node, ["--test", file], { stdio: [ignore, pipe, pipe], detached: not win32, env })
        collect stdout and stderr in arrival order
        timer fileTimeoutMs -> timedOut = true; killTree(child)
        on error -> failed
        on exit(code, signal):
            wait for 'close' at most 2 s, then killTree and destroy the pipes  # a leaked grandchild can hold them open
            print "== <rel>" and the collected output, in one write
            timedOut -> print "TIMEOUT <rel> after <fileTimeoutMs / 1000> s"; failed
            code !== 0 or signal -> print "FAILED <rel> (exit <code> signal <signal>)"; failed
    end:
        print "never started: <rel>" for each unstarted file
        print "ran <n> file(s), failed <m>: <names>"
        return failed or unstarted non-empty ? 1 : 0

killTree(child):
    win32: spawnSync taskkill /PID <pid> /T /F
    else:  process.kill(-pid, "SIGKILL"), ignore ESRCH
on SIGINT, SIGTERM, SIGHUP: kill all running, exit 128 + signal        # children are in their own groups
```

- Concurrency: `hook-client` set `max(1, availableParallelism - 1)`, node's own default; `os.cpus().length` where `availableParallelism` is missing (early Node 18). Serial sets use 1.
- `runWiring` and `runSerial` only select files, then call `selectByMode` and `runFiles`.
- `--set audit` also runs `auditSuites` over all discovered files and exits 1 on any finding, printing each.
- Replace the comments that say CI covers macOS cells in `t1-jobs.yml`.
- If the file passes 500 lines, move `runFiles` and `killTree` to a helper.

## Errors

| Case | Exit |
|---|---|
| Undeclared or invalid mode, empty selection, bad deadline, any failed, killed or unstarted file | 1, names printed |
| Set skipped on Windows (as today) | 0 with message |

## Key test scenarios

- `modeOf`: missing, duplicate, invalid, line 6, CRLF, same line as `"use strict";`.
- `auditSuites`: UDS suite declared remote; local without primitive; stale exception; the real tree has no finding.
- Runner: failure first, middle, last; crash by signal; syntax error; no tests; each exits 1 and names the file.
- Hung file with a live grandchild: tree gone, other files still ran (short `fileTimeoutMs` through `runFiles`).
- Deadline before, after and past the file limit; invalid value; unstarted files listed.
- Run from inside `node --test`: a failing file still gives exit 1.
- Case counts per platform before and after match the ARCH 7 table.
