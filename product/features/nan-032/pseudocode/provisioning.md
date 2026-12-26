# C2 — Provisioning

Files: `.github/actions/t1-provision/action.yml`, `scripts/ci/tools-check.js`. ADR #6221, #6234, #6232.

## Commit A

`node-version` default `'20'` -> `'24'`.

## Commit C: action.yml

Step order after the change (new or changed marked):

```
install just -> prune -> [nextest-deny] -> tools-check -> [ci-env] -> [toolchain]
-> [rust-cache]                 CHANGED save-if
-> NEW setup-python 3.11        if: inputs.ort == 'true' && runner.arch == 'ARM64'
-> [ort-install]
-> [setup-python] -> [py-deps]  unchanged (on arm64 with python it repeats; harmless)
-> [model cache] -> [setup-node]
-> [download-artifact]          CHANGED name: t1-server-linux-${{ runner.arch }}
-> UNIMATRIX_BINARY -> [model-ensure]
```

New step: same `actions/setup-python` SHA as the existing one, `python-version: '3.11'`.

```yaml
save-if: ${{ !startsWith(github.ref_name, 'canary/') && github.event_name != 'pull_request' && (runner.arch != 'ARM64' || inputs.cache-class == 't1-release') }}
```

| ref / event | x64 | ARM64 t1-release | ARM64 other |
|---|---|---|---|
| `canary/*` | no | no | no |
| `pull_request` (forks in T1) | no | no | no |
| any other | save | save | no |

`cache-class` stays out of every `if:`. macOS is also `ARM64`, but it never sets `ort` or `rust`.

AC-06 log proof: the `ort-install` step's `env` block shows `pythonLocation` pointing into the tool cache, after the setup-python step. `install-ort-linux.sh` calls `python3` without `sudo`, so it uses that PATH.

## Commit C: tools-check.js

Usage and argument check stay as today. The top-level script becomes functions plus `main()` under `require.main === module`.

```
GATE = 'tools-check'
OPENSSL_EXEMPT = {'scope', 't1-verdict', 'macos-status'}        # D-031, D-033

allowedArchs(cells):
    return sorted unique of (c.os endsWith '-arm' ? 'arm64' : 'x64') for c in cells

# Pure. arch is an argument so that tests need no environment override.
runnerCheck({job, graph, registry, arch}):
    entry = job ? registry.jobs.find(id === job) : undefined
    if not entry:
        if graph is false: return {checked: false, fault: null, line: null}
        return {checked: true, fault: 'unknown-job ' + (job || 'none'),
                line: runner job=<job or none> expected=unknown found=<arch>}
    allowed = allowedArchs(entry.cells); expected = allowed.join(',')
    line = runner job=<job> expected=<expected> found=<arch>
    fault = arch in allowed ? null : 'wrong-arch job=<job> expected=<expected> found=<arch>'
    return {checked: true, fault, line}

# Pure.
opensslApplies({ci, platform, job}):
    return ci is non-empty and platform === 'linux' and job not in OPENSSL_EXEMPT

opensslFault():
    try:
        helper = require('../../packages/unimatrix/test/helpers/ca-fixture.js')   # loaded only here
        made = helper.makeCaFixture()
        if made is falsy: return 'missing-tool openssl'
        rmSync(made.dir, recursive, force)
        return null
    catch: return 'missing-tool openssl'

versionDrift(pins): today's loop, prints "<name> installed= pinned=", returns names

main():
    pins = argv; usage error as today
    job = GITHUB_JOB || ''; graph = T1_GRAPH === 'true'
    faults = []
    if job or graph:
        registry = read t1-registry.json next to the script
        on read/parse error or no jobs array:
            exit 2 "T1-GATE tools-check ERROR registry <reason>"          # never unchecked by accident
        r = runnerCheck({job, graph, registry, arch: process.arch})
        print r.line if checked; push r.fault if set
    if opensslApplies({ci: CI, platform: process.platform, job}):
        push opensslFault() if set
    drift = versionDrift(pins)
    push 'version-drift <names>' if drift not empty
    print RUSTUP_TOOLCHAIN and UNIMATRIX_MODEL_CACHE lines as today
    if faults.length > 1: print "fault: <text>" for each
    if faults.length: print "T1-GATE tools-check ERROR " + faults[0]; exit 2
    print "T1-GATE tools-check PASS"; exit 0

exports: runnerCheck, opensslApplies
```

- Push order gives the marker order: wrong-arch or unknown-job, missing-tool, version-drift.
- `job` is printed through `lib.oneLine` (gate-lib.js).
- `expected` for `latency` prints `arm64,x64` (sorted). ARCH says only `<list>`; tests use this form.
- If the dry run shows that `GITHUB_JOB` is the caller's id: stop and escalate before commit C. ARCH 5's fallback (a job-level `env` that sets it) is doubtful, because GitHub documents that default `GITHUB_*` variables cannot be overwritten. Until resolved the check fails closed.
- `negative-proof` provisions twice, so the check runs twice there (about 2 s).

## Error handling

| Condition | Result |
|---|---|
| Wrong architecture, any workflow | exit 2 `wrong-arch ...` |
| `T1_GRAPH=true`, job unset, empty or unregistered | exit 2 `unknown-job ...` |
| Same without `T1_GRAPH` | not checked |
| `openssl` missing, failing, failing only for `x509 -req`, helper throws or not loadable | exit 2 `missing-tool openssl` |
| Registry unreadable while a job id or `T1_GRAPH` is set | exit 2 `registry ...` |

`makeCaFixture()` returning `null` leaves its temp directory behind; it does not name it. Accepted in RISK (Security).

## Key test scenarios

New file `scripts/ci/test/tools-check.test.js`, T-1 to T-12 of SPEC plus RISK R-02 and R-04:
- Pure `runnerCheck` over every registry job: 11 `-arm64` ids expect `arm64`, `latency` both, the rest `x64`; both mismatch directions; unknown, empty and caller id `t1` with and without `graph`.
- Process: a job of the architecture this machine is not -> exit 2 and exact marker. `macos-status` without `T1_GRAPH` passes.
- Process with a PATH of stubs (`just`, `cargo`, `openssl`; the `x509 -req` stub otherwise execs the real openssl by absolute path): cases T-6 to T-9, T-11, T-12; every non-exempt registry id with missing openssl is exit 2 (use ids of this machine's architecture, otherwise the marker is `wrong-arch`).
- T-9: temp root (`TMPDIR` set to a new directory) holds no `uni-ca-*` afterwards.
- Helper missing or throwing: run a copy of `scripts/ci` in a temp tree without, or with a stub, `ca-fixture.js`. With `CI` unset the throwing stub is not loaded.
- `opensslApplies` for non-Linux platforms (cannot be shown by process).
- openssl missing plus drift: both `fault:` lines, marker `missing-tool`.
