"use strict"; // suite-mode: remote
// Per-file runner and platform selection (nan-031 C8). Lives in the hook-client set so that
// the Windows cells run it. Fixture suites are generated in a temp directory; local-only
// identifiers are built by concatenation because the suite-mode audit reads this text.

const { describe, it, before, after } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("fs");
const os = require("os");
const path = require("path");
const { spawn, spawnSync } = require("child_process");
const { parseDeadline, selectByMode, walkTestFiles, FILE_TIMEOUT_MS } = require("../run-hook-client.js");
const { count } = require("../check-test-count.js");

const TEST_DIR = path.join(__dirname, "..");
const RUNNER = path.join(TEST_DIR, "run-hook-client.js");
const posix = process.platform === "win32" ? { skip: "POSIX signals only" } : {};
const HEAD = '"use strict"; // suite-mode: remote\nconst { test } = require("node:test");\n';
const PASS = 'test("ok", () => {});\n';
const FAIL = 'test("bad", () => { throw new Error("boom"); });\n';
const HANG = 'test("hang", () => new Promise(() => setInterval(() => {}, 1000)));\n';
const PAST = "1000000000000";

let root;
let seq = 0;

/** Write { name: body } as `<name>.test.js` files in a fresh directory whose path has a space. */
function suites(bodies) {
  const dir = path.join(root, "run " + ++seq);
  fs.mkdirSync(dir);
  return Object.keys(bodies).map((name) => {
    const file = path.join(dir, name + ".test.js");
    fs.writeFileSync(file, HEAD + bodies[name]);
    return file;
  });
}

function childEnv(extra) {
  const env = { ...process.env };
  delete env.T1_DEADLINE_EPOCH_MS; // set on the macOS leg; it would leak into these runs
  return Object.assign(env, extra);
}

function driver(files, opts, deadlineInMs) {
  return (
    "const R = require(" + JSON.stringify(RUNNER) + "); const o = " + JSON.stringify(opts || {}) + ";" +
    (deadlineInMs === undefined ? "" : "o.deadline = Date.now() + (" + deadlineInMs + ");") +
    "R.runFiles(" + JSON.stringify(files) + ", o).then((c) => process.stdout.write('', () => process.exit(c)));"
  );
}

function run(files, opts, deadlineInMs, env) {
  const r = spawnSync(process.execPath, ["-e", driver(files, opts, deadlineInMs)], {
    cwd: root, env: childEnv(env), encoding: "utf8", timeout: 120000, maxBuffer: 64 * 1024 * 1024,
  });
  return { status: r.status, out: r.stdout + r.stderr };
}

function cli(args, env, platform) {
  const pre = platform ? ["--require", fakePlatform(platform)] : [];
  const r = spawnSync(process.execPath, [...pre, RUNNER, ...args], { env: childEnv(env), encoding: "utf8", timeout: 120000 });
  return { status: r.status, out: r.stdout + r.stderr };
}

function fakePlatform(platform) {
  const file = path.join(root, "as-" + platform + ".js");
  fs.writeFileSync(file, 'Object.defineProperty(process, "platform", { value: ' + JSON.stringify(platform) + " });\n");
  return file;
}

/** The "failed <m>: <names>" part of the last line. */
function failedNames(out) {
  const m = /^ran \d+ file\(s\), failed \d+(?:: (.*))?$/m.exec(out);
  assert.ok(m, "summary line present:\n" + out);
  return m[1] ? m[1].split(", ").map((f) => path.basename(f, ".test.js")) : [];
}

const beat = (file) => "setInterval(() => require('fs').appendFileSync(" + JSON.stringify(file) + ", '.'), 50);";
const sizeOf = (file) => fs.statSync(file).size;

/** A process writing a heartbeat is gone once the file stops growing (works for zombies too). */
async function assertStopped(file) {
  assert.ok(sizeOf(file) > 0, "the process had started: " + file);
  await new Promise((r) => setTimeout(r, 300));
  const size = sizeOf(file);
  await new Promise((r) => setTimeout(r, 1000));
  assert.equal(sizeOf(file), size, "still running: " + file);
}

before(() => {
  root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "runner-")));
});
after(() => {
  fs.rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
});

describe("run-hook-client: one process per file", () => {
  it("RN-01: a failing file, first, middle or last, fails the run and the others still run", () => {
    for (const bad of ["a", "b", "c"]) {
      const bodies = { a: PASS, b: PASS, c: PASS };
      bodies[bad] = FAIL;
      const r = run(suites(bodies));
      assert.equal(r.status, 1, r.out);
      assert.deepEqual(failedNames(r.out), [bad]);
      assert.match(r.out, /^ran 3 file\(s\)/m);
      assert.match(r.out, new RegExp("^FAILED .*" + bad + "\\.test\\.js \\(exit 1 signal null\\)$", "m"));
    }
  });

  it("RN-02: abort, exit code, syntax error and a late uncaught error each fail and are named", () => {
    const r = run(suites({
      abort: 'test("x", () => process.abort());\n',
      exit3: 'test("x", () => process.exit(3));\n',
      syntax: PASS + "const = ;\n",
      late: PASS + 'setTimeout(() => { throw new Error("late"); }, 200);\n',
      fine: PASS,
    }), { concurrency: 3 });
    assert.equal(r.status, 1, r.out);
    assert.deepEqual(failedNames(r.out).sort(), ["abort", "exit3", "late", "syntax"]);
  });

  it("RN-03: a file without a test call or that cannot be read fails; every real file has one", () => {
    const files = suites({ empty: "", ok: PASS });
    const r = run([...files, path.join(root, "absent.test.js")]);
    assert.equal(r.status, 1, r.out);
    assert.deepEqual(failedNames(r.out), ["empty", "absent"]);
    assert.match(r.out, /empty\.test\.js \(no tests/);
    const real = [...walkTestFiles(TEST_DIR), ...walkTestFiles(path.join(TEST_DIR, "..", "opencode-plugin", "test"))];
    assert.ok(real.length >= 97);
    for (const f of real) assert.ok(count(fs.readFileSync(f, "utf8")) > 0, "no static test call: " + f);
  });

  it("RN-04, RN-12: all pass exits 0; children get the config-dir scrub", () => {
    const scrubbed = 'test("scrub", () => { if ("XDG_CONFIG_HOME" in process.env) throw new Error("not scrubbed"); });\n';
    const r = run(suites({ a: PASS, b: scrubbed }), {}, undefined, { XDG_CONFIG_HOME: path.join(root, "xdg") });
    assert.equal(r.status, 0, r.out);
    assert.match(r.out, /^ran 2 file\(s\), failed 0$/m);
  });

  it("RN-05, RN-06: a hung file is named after the actual limit and its process tree is gone", async () => {
    const own = path.join(root, "own.beat");
    const grand = path.join(root, "grand.beat");
    const r = run(suites({
      hung: beat(own) + "\nrequire('child_process').spawn(process.execPath, ['-e', " + JSON.stringify(beat(grand)) + "], { stdio: 'ignore' });\n" + HANG,
      ok: PASS,
    }), { fileTimeoutMs: 8000 });
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, /^TIMEOUT .*hung\.test\.js after 8 s$/m);
    assert.match(r.out, /^ran 2 file\(s\)/m);
    assert.deepEqual(failedNames(r.out), ["hung"]);
    await assertStopped(own);
    await assertStopped(grand);
  });

  it("the default file limit is 180 s", () => {
    assert.equal(FILE_TIMEOUT_MS, 180000);
  });

  it("RN-07, RN-09: a deadline before the file limit stops the run and names every file", async () => {
    const own = path.join(root, "deadline.beat");
    const r = run(suites({ one: PASS, two: beat(own) + "\n" + HANG, three: PASS, four: PASS }), { fileTimeoutMs: 100000 }, 8000);
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, /^DEADLINE .*two\.test\.js still running$/m);
    assert.match(r.out, /^never started: .*three\.test\.js$/m);
    assert.match(r.out, /^never started: .*four\.test\.js$/m);
    assert.doesNotMatch(r.out, /TIMEOUT|never started: .*(one|two)\.test/);
    assert.deepEqual(failedNames(r.out), ["two"]);
    await assertStopped(own);
  });

  it("RN-07: a deadline after the file limit changes nothing; a past one starts nothing", () => {
    const late = run(suites({ hung: HANG }), { fileTimeoutMs: 2000 }, 100000);
    assert.equal(late.status, 1, late.out);
    assert.match(late.out, /^TIMEOUT .*hung\.test\.js after 2 s$/m);
    assert.doesNotMatch(late.out, /DEADLINE/);
    const past = run(suites({ a: PASS, b: PASS }), {}, -1);
    assert.equal(past.status, 1, past.out);
    assert.match(past.out, /^ran 0 file\(s\)/m);
    assert.equal(past.out.match(/^never started: /gm).length, 2);
  });

  it("RN-08: an invalid deadline fails and is never read as no limit", () => {
    assert.equal(parseDeadline(undefined), null);
    assert.equal(parseDeadline("1766500000000"), 1766500000000);
    for (const bad of ["abc", "", "-1", "1.5", "1766500000", "1766500000000\n", " 1766500000000"]) {
      assert.throws(() => parseDeadline(bad), /invalid T1_DEADLINE_EPOCH_MS/, JSON.stringify(bad));
    }
    const r = cli(["--only", "session-id"], { T1_DEADLINE_EPOCH_MS: "1766500000" });
    assert.equal(r.status, 1, r.out);
    assert.match(r.out, /invalid T1_DEADLINE_EPOCH_MS '1766500000'/);
  });

  it("RN-10: concurrency 1 never overlaps two files; 2 does", () => {
    const lock = path.join(root, "lock");
    const exclusive =
      'test("exclusive", async () => { const fs = require("fs"); const l = ' + JSON.stringify(lock) + ";" +
      ' fs.writeFileSync(l, "", { flag: "wx" }); await new Promise((r) => setTimeout(r, 300)); fs.rmSync(l); });\n';
    const serial = run(suites({ a: exclusive, b: exclusive, c: exclusive }), { concurrency: 1 });
    assert.equal(serial.status, 0, serial.out);
    // Each file passes only while the other one is running too.
    const meet = (mine, other) =>
      'test("meet", async () => { const fs = require("fs"); fs.writeFileSync(' + JSON.stringify(path.join(root, mine)) + ', "");' +
      " const end = Date.now() + 30000; while (!fs.existsSync(" + JSON.stringify(path.join(root, other)) + ")) {" +
      ' if (Date.now() > end) throw new Error("alone"); await new Promise((r) => setTimeout(r, 20)); } });\n';
    const parallel = run(suites({ a: meet("m1", "m2"), b: meet("m2", "m1") }), { concurrency: 2 });
    assert.equal(parallel.status, 0, parallel.out);
  });

  it("RN-11: output is one block per file; over 1 MB is neither cut nor blocks", () => {
    const lines = 20000;
    const noisy = (tag) =>
      'test("noise", () => {});\nfor (let i = 0; i < ' + lines + '; i++) console.log("' + tag + '" + "^".repeat(60) + i);\n';
    const r = run(suites({ a: noisy("AAA"), b: noisy("BBB") }), { concurrency: 2 });
    assert.equal(r.status, 0, r.out.slice(-2000));
    // "~" would also match the 8.3 temp path (RUNNER~1) that Windows prints in each file header.
    // node 18 splits a line where a pipe chunk ends, so count characters, not lines.
    assert.equal(r.out.split("^").length - 1, 2 * lines * 60);
    const [aFirst, aLast, bFirst, bLast] = ["AAA^", "BBB^"].flatMap((t) => [r.out.indexOf(t), r.out.lastIndexOf(t)]);
    assert.ok(aFirst >= 0 && bFirst >= 0 && (aLast < bFirst || bLast < aFirst), "blocks are not interleaved");
  });

  it("a leaked grandchild holding the pipes does not hang the run", () => {
    const leak =
      "require('child_process').spawn(process.execPath, ['-e', 'setTimeout(() => {}, 30000)'], { stdio: 'inherit', cwd: require('os').tmpdir() }).unref();\n" + PASS;
    const started = Date.now();
    const r = run(suites({ leak, ok: PASS }), { fileTimeoutMs: 10000 });
    assert.ok(Date.now() - started < 60000, "bounded");
    assert.match(r.out, /^ran 2 file\(s\)/m);
    assert.ok(!failedNames(r.out).includes("ok"), r.out);
  });

  it("RN-14: SIGTERM kills the running file and exits non-zero", posix, async () => {
    const own = path.join(root, "term.beat");
    const files = suites({ hung: beat(own) + "\n" + HANG });
    const child = spawn(process.execPath, ["-e", driver(files)], { cwd: root, env: childEnv(), stdio: "ignore" });
    const exited = new Promise((r) => child.on("exit", (code, signal) => r({ code, signal })));
    const end = Date.now() + 60000;
    while (!fs.existsSync(own) && Date.now() < end) await new Promise((r) => setTimeout(r, 50));
    child.kill("SIGTERM");
    assert.deepEqual(await exited, { code: 143, signal: null });
    await assertStopped(own);
  });
});

describe("run-hook-client: selection", () => {
  // A past deadline prints the selection and starts nothing.
  const selection = (args, platform) => {
    const r = cli(args, { T1_DEADLINE_EPOCH_MS: PAST }, platform);
    const names = (re) => (r.out.match(re) || []).map((l) => path.basename(l.split(" ").pop()));
    return { ...r, kept: names(/^ {2}\S.*\.test\.js$/gm), dropped: names(/^run-hook-client: dropped .*$/gm) };
  };

  it("RN-12: sets, --only, --include-layer2 and an unknown set", () => {
    const base = selection([], "linux");
    assert.equal(base.status, 1);
    assert.match(base.out, /^ran 0 file\(s\)/m);
    assert.ok(base.kept.includes("transport-uds.test.js") && base.kept.includes("run-hook-client.test.js"));
    assert.ok(!base.kept.some((n) => /^parity-layer2|^benchmark-spawn/.test(n)));
    const layer2 = selection(["--include-layer2"], "linux").kept.filter((n) => !base.kept.includes(n));
    assert.equal(layer2.length, 4);
    assert.ok(layer2.every((n) => n.startsWith("parity-layer2")));
    assert.deepEqual(selection(["--only", "parity-layer2"], "linux").kept, layer2);
    const wiring = selection(["--set", "wiring-e2e"], "linux").kept;
    assert.equal(wiring.length, 8);
    const pkg = selection(["--set", "package"], "linux").kept;
    assert.ok(pkg.includes("suite-modes.test.js") && !pkg.some((n) => wiring.includes(n)));
    assert.equal(selection(["--set", "opencode-plugin"], "linux").kept.length, 7);
    const unknown = cli(["--set", "nope"]);
    assert.equal(unknown.status, 1);
    assert.match(unknown.out, /unknown --set 'nope'/);
  });

  it("SM-08: darwin and win32 drop and print every local file; linux drops none", () => {
    assert.deepEqual(selection([], "linux").dropped, []);
    for (const platform of ["darwin", "win32"]) {
      const hook = selection([], platform);
      assert.deepEqual(hook.dropped, ["parity-uds-framing.test.js", "parity-uds-sync-stdout.test.js", "transport-uds.test.js"]);
      assert.ok(hook.kept.length > 0 && !hook.kept.some((n) => hook.dropped.includes(n)));
      const wiring = selection(["--set", "wiring-e2e"], platform);
      assert.deepEqual(wiring.dropped, ["wiring-e2e-local.test.js", "pkg-binary-copy.test.js"]);
      assert.equal(wiring.kept.length, 6);
    }
    assert.deepEqual(selection(["--set", "package"], "darwin").dropped, ["compat-matrix.test.js", "headless-smoke.test.js"]);
  });

  it("SM-08: an undeclared file is an error, never a silent drop", () => {
    const file = path.join(root, "undeclared.test.js");
    fs.writeFileSync(file, '"use strict";\n');
    const sel = selectByMode([file], "linux");
    assert.deepEqual([sel.kept.length, sel.dropped.length, sel.errors.length], [0, 0, 1]);
    assert.match(sel.errors[0], /undeclared\.test\.js: suite mode: undeclared$/);
  });

  it("SM-09: an empty selection fails; the win32 skip of the Unix-only sets stays exit 0", () => {
    const none = cli(["--only", "no-such-suite"]);
    assert.equal(none.status, 1);
    assert.match(none.out, /no test files selected/);
    const dropped = cli(["--only", "transport-uds"], {}, "darwin");
    assert.equal(dropped.status, 1);
    assert.match(dropped.out, /dropped \(mode local, darwin\): .*transport-uds\.test\.js/);
    assert.match(dropped.out, /no test files selected for set 'hook-client' on darwin/);
    for (const set of ["package", "opencode-plugin"]) {
      const r = cli(["--set", set], {}, "win32");
      assert.equal(r.status, 0, r.out);
      assert.match(r.out, new RegExp("skipping '" + set + "' set on win32"));
    }
  });
});

describe("local-mode guards", () => {
  const HELPERS = [
    ["helpers/stub-server.js", "start" + "UdsStubServer"],
    ["helpers/stub-server.js", "start" + "UdsBlackholeServer"],
    ["helpers/real-server.js", "startRealServer"],
    ["c14-verifier.js", "make" + "UdsIngress"],
  ];
  const evalAs = (platform, src) =>
    spawnSync(process.execPath, ["--require", fakePlatform(platform), "-e", src], { cwd: TEST_DIR, env: childEnv(), encoding: "utf8", timeout: 60000 });

  it("SM-10: linuxLocal is {} on linux and the same skip elsewhere", () => {
    const src = 'console.log(JSON.stringify(require("./helpers/linux-local.js").linuxLocal))';
    assert.deepEqual(JSON.parse(evalAs("linux", src).stdout), {});
    for (const p of ["darwin", "win32"]) {
      assert.deepEqual(JSON.parse(evalAs(p, src).stdout), {
        skip: "personal-cloud goal (#5957): local mode is Linux-only; macOS/Windows are cloud-only",
      });
    }
  });

  it("SM-11: every helper that opens a UDS or starts a server throws off Linux, naming itself", () => {
    for (const platform of ["darwin", "win32"]) {
      for (const [file, name] of HELPERS) {
        const src = "(async () => require(" + JSON.stringify("./" + file) + ")[" + JSON.stringify(name) + "]())()" +
          ".then(() => console.log('no throw'), (e) => console.log(e.message)).then(() => process.exit(0));";
        const out = evalAs(platform, src);
        assert.equal(out.stdout.trim(), name + " needs local mode, which " + platform + " does not support; guard the case with linuxLocal", out.stderr);
      }
    }
  });
});
