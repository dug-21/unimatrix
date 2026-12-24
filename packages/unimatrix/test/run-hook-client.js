"use strict";

// Portable Node test runner (vnc-026 AC-12; per-file runs and suite modes: nan-031).
//
// Why this exists: `node --test <directory>` discovery needs Node >= 21, and CI covers
// Node 18/20/22/24. An explicit file list works the same on every version and OS.
//
// Each file runs in its own `node --test <file>` process, so a hang can be killed and
// named (nan-031 ADR-007): 180 s per file, plus an optional end time for the whole run in
// T1_DEADLINE_EPOCH_MS. Files whose `// suite-mode:` the platform does not support
// (lib/platform-modes.js) are dropped and printed (ADR-005).
//
// Selection sets (--set <name>, default "hook-client"):
//   hook-client (default) -> all test/hook-client/*.test.js EXCEPT the excluded
//                            set; files run in parallel.
//     --include-layer2     -> also include the parity-layer2*.test.js suites
//                             (requires a cargo-built server binary; real-server.js
//                              hard-fails — never skips — if absent, per #4452)
//     --only <substr>      -> run only files whose name contains <substr>
//   package               -> top-level test/*.test.js (NON-recursive), run
//                            SERIALLY (one file at a time). Serial is
//                            mandatory: several suites inject/remove dirs in the
//                            shared real skills/ tree and race under the default
//                            parallelism (#5778). Non-recursive readdir excludes
//                            c14-verifier.js, check-*.js, fixtures/, helpers/.
//   opencode-plugin       -> opencode-plugin/test/*.test.js (ESM type:module),
//                            also serial for consistency.
//   wiring-e2e            -> nan-024 assembled-path suites: init -> read the written
//                            command -> run it through the harness shell. EXPLICIT file
//                            list (WIRING_E2E below), serial, runs on every OS,
//                            WINDOWS included (no Unix-shape fakes; POSIX-only cases carry their
//                            own win32 skip-guards). These files are claimed here ONLY
//                            and are excluded from `package` (no double-run).
//                            wiring-e2e-local.test.js needs the cargo-built server
//                            (E2E_REQUIRE_LOCAL=1 in CI makes a missing binary a failure).
//   audit                 -> ORPHAN-SUITE GUARD (bug #995 / lesson #5781): walk
//                            every *.test.js under test/ and opencode-plugin/test/
//                            and assert each is claimed by a selection set or a
//                            documented exclusion. Exits 1 naming any orphan, so
//                            a suite added outside a selected directory FAILS CI
//                            instead of silently escaping it. OS/version-agnostic.
//                            Also checks every suite-mode declaration
//                            (helpers/suite-modes.js auditSuites).
//
// Windows (durable exclusion, #5781): the top-level `package` and
// `opencode-plugin` suites hard-code Unix shapes — `#!/bin/sh` fake binaries +
// chmod 0o755, /bin/true, /bin/echo, /bin/false, bash scripts — so they are
// Windows-incompatible by construction. On win32 those two sets exit fast (0)
// with a skip message rather than run and fail, whatever CI schedules.
//
// Excluded from the default hook-client matrix run (enumerated by the
// audit set below):
//   * parity-layer2*   -> Layer 2 needs the cargo server; run by the T1
//                         `parity-layer2` job (`just parity-layer2`) against the build-once binary.
//   * benchmark-spawn  -> AC-13 perf gate is machine-variant; it owns its own
//                         job/artifact and must not gate the cross-OS matrix.
//
// Exit code is non-zero, and the file is named, on any failed, killed or never-started file.

const { spawn, spawnSync } = require("child_process");
// R-09: clear ambient config-dir overrides once; every spawned file inherits the scrubbed env.
require("./helpers/home-guard");
const fs = require("fs");
const os = require("os");
const path = require("path");
const { count } = require("./check-test-count.js");
const { modeOf, auditSuites } = require("./helpers/suite-modes.js");
const { supportsMode } = require("../lib/platform-modes.js");

const PKG_DIR = path.join(__dirname, "..");
const HOOK_CLIENT_DIR = path.join(__dirname, "hook-client");
const PACKAGE_TEST_DIR = __dirname;
const OPENCODE_TEST_DIR = path.join(__dirname, "..", "opencode-plugin", "test");

const FILE_TIMEOUT_MS = 180000;
const CLOSE_GRACE_MS = 2000; // after exit, for pipes a leaked grandchild still holds
const KILL_GRACE_MS = 10000; // after a kill, for the exit event
const MAX_TIMER_MS = 0x7fffffff;

const DEFAULT_EXCLUDE = [/^parity-layer2/, /^benchmark-spawn\.test\.js$/];

// nan-024 `wiring-e2e` selection (explicit, not discovered; lesson #4779/#5790). Names are
// top-level test/ files. Entries whose file does not exist yet are reported and skipped, so
// suites landing in parallel waves do not break the set; the test-count guard pins them once present.
const WIRING_E2E = [
  "wiring-e2e.test.js",
  "wiring-e2e-local.test.js",
  "shim-superset.test.js",
  "shim-cmd.test.js",
  "mcp-stdio-spawn.test.js",
  "init-preflight.test.js",
  "codex-detect.test.js",
  "pkg-binary-copy.test.js",
];

function isTestFile(name) {
  return name.endsWith(".test.js");
}

function included(name, onlySubstr, includeLayer2) {
  if (onlySubstr) return name.includes(onlySubstr);
  if (includeLayer2 && name.startsWith("parity-layer2")) return true;
  return !DEFAULT_EXCLUDE.some((re) => re.test(name));
}

function listTestFiles(dir) {
  // Non-recursive: top-level *.test.js only. Naturally excludes helper/fixture
  // .js files and subdirectories.
  return fs
    .readdirSync(dir)
    .filter(isTestFile)
    .sort()
    .map((name) => path.join(dir, name));
}

function wiringFiles() {
  return WIRING_E2E.map((n) => path.join(PACKAGE_TEST_DIR, n));
}

// `package` set: top-level suites minus the wiring-e2e files (claimed by exactly one set).
function packageFiles() {
  const w = new Set(wiringFiles());
  return listTestFiles(PACKAGE_TEST_DIR).filter((f) => !w.has(f));
}

const relName = (f) => path.relative(__dirname, f);

// ── Selection by suite mode ──────────────────────────────────────────────────

/** Split `files` by whether `platform` supports their declared mode. */
function selectByMode(files, platform) {
  const out = { kept: [], dropped: [], errors: [] };
  for (const file of files) {
    let m;
    try {
      m = modeOf(fs.readFileSync(file, "utf8"));
    } catch (err) {
      m = { error: err.message };
    }
    if (m.error) out.errors.push(relName(file) + ": suite mode: " + m.error);
    else if (supportsMode(platform, m.mode)) out.kept.push(file);
    else out.dropped.push("dropped (mode " + m.mode + ", " + platform + "): " + relName(file));
  }
  return out;
}

/** Epoch milliseconds, or null when unset. A bad value throws: never read as "no limit". */
function parseDeadline(value) {
  if (value === undefined) return null;
  if (!/^\d{13}$/.test(value)) {
    throw new Error("invalid T1_DEADLINE_EPOCH_MS '" + value + "' (want 13 digits, epoch milliseconds)");
  }
  return Number(value);
}

// ── One process per file ─────────────────────────────────────────────────────

/** Kill a child and its descendants. POSIX children lead their own process group. */
function killTree(child) {
  if (!child.pid) return;
  if (process.platform === "win32") {
    spawnSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore", timeout: 10000 });
    return;
  }
  try {
    process.kill(-child.pid, "SIGKILL");
  } catch (_e) {
    // ESRCH: the group is already gone
  }
}

/**
 * Run each file as `node --test <file>`, at most `concurrency` at a time.
 * Resolves to 0 only if every file started, had tests, and passed.
 */
function runFiles(files, { concurrency = 1, fileTimeoutMs = FILE_TIMEOUT_MS, deadline = null } = {}) {
  return new Promise((resolve) => {
    const queue = files.slice();
    const running = new Map(); // child -> { rel, deadlineHit }
    const failed = [];
    let ran = 0;
    let stopped = false;
    let deadlineTimer = null;
    const say = (line) => process.stdout.write(line + "\n");
    const env = { ...process.env };
    // A nested `node --test` that inherits this reports to the outer runner and exits 0.
    delete env.NODE_TEST_CONTEXT;

    const signals = ["SIGINT", "SIGTERM", "SIGHUP"];
    const onSignal = (sig) => {
      for (const [child, run] of running) {
        killTree(child);
        say(sig + ": killed " + run.rel);
      }
      process.exit(128 + os.constants.signals[sig]);
    };
    for (const s of signals) process.on(s, onSignal);

    function fail(rel, line) {
      failed.push(rel);
      return line + "\n";
    }

    function start(file) {
      const rel = relName(file);
      let sites;
      try {
        sites = count(fs.readFileSync(file, "utf8"));
      } catch (err) {
        process.stdout.write(fail(rel, "FAILED " + rel + " (" + err.message + ")"));
        return;
      }
      if (sites === 0) {
        process.stdout.write(fail(rel, "FAILED " + rel + " (no tests: no it() or test() call)"));
        return;
      }
      ran += 1;
      const run = { rel, deadlineHit: false };
      const chunks = [];
      let timedOut = false;
      let settled = false;
      let graceTimer = null;
      const child = spawn(process.execPath, ["--test", file], {
        stdio: ["ignore", "pipe", "pipe"],
        detached: process.platform !== "win32",
        env,
      });
      running.set(child, run);

      const settle = (problem) => {
        if (settled) return;
        settled = true;
        clearTimeout(fileTimer);
        clearTimeout(graceTimer);
        child.stdout.destroy();
        child.stderr.destroy();
        child.unref();
        running.delete(child);
        let tail = "";
        if (run.deadlineHit) failed.push(rel);
        else if (timedOut) tail = fail(rel, "TIMEOUT " + rel + " after " + fileTimeoutMs / 1000 + " s");
        else if (problem) tail = fail(rel, "FAILED " + rel + " (" + problem + ")");
        const body = Buffer.concat(chunks).toString("utf8");
        process.stdout.write("== " + rel + "\n" + body + (body && !body.endsWith("\n") ? "\n" : "") + tail);
        next();
      };
      run.kill = () => {
        killTree(child);
        clearTimeout(graceTimer);
        graceTimer = setTimeout(() => settle("did not exit after a kill"), KILL_GRACE_MS);
      };
      const fileTimer = setTimeout(() => {
        timedOut = true;
        run.kill();
      }, fileTimeoutMs);

      child.stdout.on("data", (c) => chunks.push(c));
      child.stderr.on("data", (c) => chunks.push(c));
      child.on("error", (err) => settle("spawn error: " + err.message));
      child.on("exit", (code, signal) => {
        if (settled) return;
        const problem = code !== 0 || signal ? "exit " + code + " signal " + signal : null;
        clearTimeout(fileTimer);
        clearTimeout(graceTimer);
        child.on("close", () => settle(problem));
        graceTimer = setTimeout(() => {
          killTree(child);
          settle(problem);
        }, CLOSE_GRACE_MS);
      });
    }

    function next() {
      while (!stopped && queue.length > 0 && running.size < concurrency) start(queue.shift());
      if (running.size > 0 || (queue.length > 0 && !stopped)) return;
      clearTimeout(deadlineTimer);
      for (const s of signals) process.removeListener(s, onSignal);
      for (const f of queue) say("never started: " + relName(f));
      say("ran " + ran + " file(s), failed " + failed.length + (failed.length ? ": " + failed.join(", ") : ""));
      resolve(failed.length > 0 || queue.length > 0 ? 1 : 0);
    }

    function onDeadline() {
      stopped = true;
      say("DEADLINE reached (T1_DEADLINE_EPOCH_MS)");
      for (const run of running.values()) {
        run.deadlineHit = true;
        say("DEADLINE " + run.rel + " still running");
        run.kill();
      }
    }

    if (deadline !== null) {
      const left = deadline - Date.now();
      if (left <= 0) onDeadline();
      else deadlineTimer = setTimeout(onDeadline, Math.min(left, MAX_TIMER_MS));
    }
    next();
  });
}

/** node's own default for `node --test`. */
function defaultConcurrency() {
  const cpus = typeof os.availableParallelism === "function" ? os.availableParallelism() : os.cpus().length;
  return Math.max(1, cpus - 1);
}

/** Select by mode, then run. Returns the exit code. */
async function runSelected(label, files, concurrency) {
  const sel = selectByMode(files, process.platform);
  for (const e of sel.errors) console.error("run-hook-client: " + e);
  if (sel.errors.length > 0) return 1;
  for (const d of sel.dropped) console.error("run-hook-client: " + d);
  if (sel.kept.length === 0) {
    console.error("run-hook-client: no test files selected for set '" + label + "' on " + process.platform);
    return 1;
  }
  let deadline;
  try {
    deadline = parseDeadline(process.env.T1_DEADLINE_EPOCH_MS);
  } catch (err) {
    console.error("run-hook-client: " + err.message);
    return 1;
  }
  console.error("run-hook-client: set '" + label + "' selected " + sel.kept.length + " suite(s):");
  for (const f of sel.kept) console.error("  " + relName(f));
  return runFiles(sel.kept, { concurrency, deadline });
}

function runWiring() {
  const present = [];
  for (const f of wiringFiles()) {
    if (fs.existsSync(f)) present.push(f);
    else console.error("run-hook-client: wiring-e2e: not present yet, skipped: " + relName(f));
  }
  return runSelected("wiring-e2e", present, 1);
}

function runSerial(label, listFiles) {
  if (process.platform === "win32") {
    // Durable Windows exclusion (#5781): these suites hard-code Unix shapes
    // (#!/bin/sh, chmod, /bin/true, bash). Skip cleanly instead of failing.
    console.error(
      "run-hook-client: skipping '" + label + "' set on win32 — top-level " +
        "suites are Unix-only (#5781)."
    );
    return 0;
  }
  return runSelected(label, listFiles(), 1);
}

function runHookClient(onlySubstr, includeLayer2) {
  const files = fs
    .readdirSync(HOOK_CLIENT_DIR)
    .filter((name) => isTestFile(name) && included(name, onlySubstr, includeLayer2))
    .sort()
    .map((name) => path.join(HOOK_CLIENT_DIR, name));
  return runSelected("hook-client", files, defaultConcurrency());
}

// Orphan-suite guard (bug #995, lesson #5781). Every *.test.js under test/ and
// opencode-plugin/test/ MUST be claimed by a selection set or a documented
// exclusion; otherwise it escapes CI silently. This converts the Gate-3b/3c
// human check into a CI failure.
function walkTestFiles(dir) {
  const out = [];
  let entries;
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch (err) {
    return out;
  }
  for (const ent of entries) {
    if (ent.name === "node_modules" || ent.name.startsWith(".")) continue;
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) out.push(...walkTestFiles(full));
    else if (isTestFile(ent.name)) out.push(full);
  }
  return out;
}

function runAudit() {
  // Documented exclusions: real *.test.js files intentionally NOT in a running
  // selection set. Each needs a one-line reason.
  const EXCLUSIONS = [
    {
      file: path.join(HOOK_CLIENT_DIR, "benchmark-spawn.test.js"),
      reason: "AC-13 spawn-latency perf gate — machine-variant, owns its own local job/artifact; must not gate the cross-OS matrix.",
    },
    // parity-layer2*.test.js are covered by the layer2 selection mode
    // (run by the T1 parity-layer2 job); enumerated below.
  ];

  // Files claimed by a running selection set.
  const claimed = new Set();
  for (const f of packageFiles()) claimed.add(f); // --set package (minus wiring-e2e)
  const wiring = wiringFiles().filter((f) => fs.existsSync(f));
  for (const f of wiring) claimed.add(f); // --set wiring-e2e (exclusive of package)
  for (const f of fs.readdirSync(HOOK_CLIENT_DIR).filter(isTestFile)) {
    // --set hook-client (default) + parity-layer2 via --only/--include-layer2.
    claimed.add(path.join(HOOK_CLIENT_DIR, f));
  }
  if (fs.existsSync(OPENCODE_TEST_DIR)) {
    for (const f of listTestFiles(OPENCODE_TEST_DIR)) claimed.add(f); // --set opencode-plugin
  }
  for (const ex of EXCLUSIONS) claimed.add(ex.file);

  const all = [
    ...walkTestFiles(PACKAGE_TEST_DIR),
    ...walkTestFiles(OPENCODE_TEST_DIR),
  ];
  const orphans = all.filter((f) => !claimed.has(f)).sort();
  // Exclusive claim: a file in wiring-e2e must not also be in package.
  const pkgSet = new Set(packageFiles());
  const doubled = wiring.filter((f) => pkgSet.has(f));
  if (doubled.length > 0) {
    console.error("run-hook-client: FAIL — suite(s) claimed by both package and wiring-e2e:");
    for (const f of doubled) console.error("  " + path.relative(__dirname, f));
    return 1;
  }

  console.error(
    "run-hook-client: orphan-suite audit — " + all.length + " suite(s) found, " +
      claimed.size + " claimed by a selection set or documented exclusion."
  );
  if (orphans.length > 0) {
    console.error(
      "run-hook-client: FAIL — " + orphans.length + " suite(s) run by NO CI " +
        "selection set (add them to a --set or the documented exclusion list):"
    );
    for (const f of orphans) console.error("  " + path.relative(__dirname, f));
    return 1;
  }
  const packageRel = (f) => path.relative(PKG_DIR, f).split(path.sep).join("/");
  const findings = auditSuites(all.map((f) => ({ rel: packageRel(f), text: fs.readFileSync(f, "utf8") })));
  if (findings.length > 0) {
    console.error("run-hook-client: FAIL — suite-mode audit, " + findings.length + " finding(s):");
    for (const f of findings) console.error("  " + f);
    return 1;
  }
  console.error("run-hook-client: audit PASS — every suite is selected or excluded, and every suite mode is right.");
  return 0;
}

async function main(argv) {
  const valueOf = (flag) => argv[argv.indexOf(flag) + 1];
  const set = argv.includes("--set") ? valueOf("--set") : "hook-client";
  if (set === "package") return runSerial(set, packageFiles);
  if (set === "wiring-e2e") return runWiring();
  if (set === "opencode-plugin") return runSerial(set, () => listTestFiles(OPENCODE_TEST_DIR));
  if (set === "audit") return runAudit();
  if (set === "hook-client") {
    return runHookClient(argv.includes("--only") ? valueOf("--only") : null, argv.includes("--include-layer2"));
  }
  console.error("run-hook-client: unknown --set '" + String(set) + "'");
  return 1;
}

if (require.main === module) {
  // Exit only after both streams are flushed: pipes are asynchronous on some platforms.
  const quit = (code) => process.stdout.write("", () => process.stderr.write("", () => process.exit(code)));
  main(process.argv.slice(2)).then(quit, (err) => {
    console.error("run-hook-client: " + (err && err.stack ? err.stack : err));
    quit(1);
  });
}

module.exports = { runFiles, parseDeadline, selectByMode, runSelected, walkTestFiles, FILE_TIMEOUT_MS };
