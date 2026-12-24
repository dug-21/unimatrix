"use strict"; // suite-mode: remote
// One platform-to-mode declaration (nan-031 ADR-004): its values, and every client caller on
// linux, darwin, win32 and an unlisted platform. Shim parity: shim-entry.test.js; package copy: install-store.test.js.
require("./helpers/home-guard"); // R-09: clears ambient config-dir overrides at load
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("fs");
const os = require("os");
const path = require("path");
const { spawnSync } = require("child_process");
const { PLATFORM_MODES, supportsMode } = require("../lib/platform-modes.js");
const { fixture, runAs, envFor, BIN } = require("./helpers/launcher-fixture.js");
const { makeProject, makeHome, wireOpts } = require("./helpers/wire-fixture.js");
const H = require("./helpers/e2e-harness.js");

const PKG = path.join(__dirname, "..");
const posix = process.platform === "win32" ? { skip: "posix only" } : {};
const OFF_LINUX = ["darwin", "win32", "freebsd"];
const NOT_ATTACHED = "unimatrix: not attached on this machine; run 'npx unimatrix init'\n";
const refusal = (cmd) => "unimatrix: " + cmd + " requires the local server (Linux only)\n";

// ---- declaration ----
test("PLATFORM_MODES: values, deeply frozen", () => {
  assert.deepEqual(PLATFORM_MODES, { linux: ["local", "remote"], darwin: ["remote"], win32: ["remote"] });
  assert.ok(Object.isFrozen(PLATFORM_MODES));
  for (const modes of Object.values(PLATFORM_MODES)) assert.ok(Object.isFrozen(modes));
});

test("supportsMode: listed platforms, unlisted platforms, unknown modes", () => {
  assert.equal(supportsMode("linux", "local"), true);
  for (const p of ["linux", "darwin", "win32"]) assert.equal(supportsMode(p, "remote"), true, p);
  for (const p of ["darwin", "win32"]) assert.equal(supportsMode(p, "local"), false, p);
  for (const p of ["freebsd", "", undefined, "__proto__", "constructor"]) {
    assert.equal(supportsMode(p, "local"), false, String(p));
    assert.equal(supportsMode(p, "remote"), true, String(p));
  }
  for (const p of ["linux", "darwin", "freebsd"]) {
    for (const m of ["", undefined, "cloud"]) assert.equal(supportsMode(p, m), false, p + "/" + m);
  }
});

test("platform-modes.js requires nothing", () => {
  assert.doesNotMatch(fs.readFileSync(path.join(PKG, "lib", "platform-modes.js"), "utf8"), /\brequire\s*\(|\bimport\b/);
});

// ---- callers ----
test("bin pass-through: exact refusal off Linux, binary not started", posix, () => {
  for (const p of OFF_LINUX) {
    const f = fixture({ noStore: true });
    const r = runAs(f, p, ["serve"], { UNIMATRIX_BINARY: f.stub });
    assert.equal(r.status, 1, p);
    assert.equal(r.stdout, "", p);
    assert.equal(r.stderr, refusal("serve"), p);
    assert.ok(!fs.existsSync(f.stubLog), p);
  }
});

test("platform is read at call time, not at load", posix, () => {
  const f = fixture({ noInstall: true });
  const src = `Object.defineProperty(process,"platform",{value:"linux",configurable:true});` +
    `const b=require(${JSON.stringify(BIN)});` +
    `for(const m of ["platform-modes","hook-route"])require(${JSON.stringify(path.join(PKG, "lib"))}+"/"+m+".js");` +
    `Object.defineProperty(process,"platform",{value:"darwin"});` +
    `(async()=>{await b.run(["hook","Stop"]);await b.run(["serve"]);})();`;
  const r = spawnSync(process.execPath, ["-e", src], { cwd: f.proj, env: envFor(f, { UNIMATRIX_BINARY: f.stub }), encoding: "utf8", timeout: 10000 });
  assert.equal(r.status, 1);
  assert.equal(r.stderr, refusal("serve"), "no Linux-only hint from hook, then the refusal");
  assert.ok(!fs.existsSync(f.stubLog));
});

test("local init: exact refusal off Linux, nothing written", async () => {
  const { init } = require("../lib/init.js");
  for (const platform of OFF_LINUX) {
    const dir = makeProject();
    await assert.rejects(
      async () => init(wireOpts(makeHome(), { dryRun: false, projectDir: dir, platform })),
      { message: "local init requires Linux; macOS/Windows are cloud-only (use `init --bundle <bundle>`)" }
    );
    assert.deepEqual(fs.readdirSync(dir), [".git"], platform);
  }
});

test("project-state.isInstalled: a local install counts only on Linux", () => {
  const { isInstalled } = require("../lib/project-state.js");
  const f = fixture({ noStore: true });
  const at = (p) => isInstalled({ hash: f.hash, kind: "local" }, p, { env: {}, home: f.home });
  assert.deepEqual(at("linux"), { installed: true, transport: "local" });
  for (const p of OFF_LINUX) assert.deepEqual(at(p), { installed: false, transport: null, reason: "missing credential" }, p);
});

test("hook-route: hint on Linux only; a half-removed install is trust-checked on Linux only", posix, () => {
  for (const p of ["linux"].concat(OFF_LINUX)) {
    const linux = p === "linux";
    const none = runAs(fixture({ noInstall: true }), p, ["hook", "Stop"]);
    assert.equal(none.status, 0, p + none.stderr);
    assert.equal(none.stderr, linux ? NOT_ATTACHED : "", p);
    const f = fixture({ noInstall: true });
    const inst = path.join(f.uh, "install.json");
    fs.writeFileSync(inst, "{}");
    fs.chmodSync(inst, 0o664);
    const half = runAs(f, p, ["hook", "Stop"]);
    assert.equal(half.status, linux ? 1 : 0, p + half.stderr);
    if (linux) assert.match(half.stderr, /trust check failed.*install\.json/);
    else assert.equal(half.stderr, "", p);
  }
});

test("resolve-runtime: binary is resolved on Linux only", () => {
  const { resolveRuntime } = require("../lib/resolve-runtime.js");
  const at = (platform) => resolveRuntime({
    env: { UNIMATRIX_BINARY: path.join(os.tmpdir(), "no-such-unimatrix") }, home: makeHome(), platform, transport: "local", allowSelf: true,
  });
  assert.throws(() => at("linux"), (e) => e.code === "env_binary_invalid");
  for (const p of OFF_LINUX) assert.equal(at(p).binary, null, p);
});

test("wire: requireBinary defaults to true only for local on Linux", () => {
  const store = require("../lib/install-store.js");
  const wirePath = require.resolve("../lib/wire.js");
  const saved = { installStore: store.installStore, mod: require.cache[wirePath] };
  let seen;
  store.installStore = (o) => { seen = o.requireBinary; throw new Error("stop before writing"); };
  delete require.cache[wirePath];
  try {
    const { wire } = require(wirePath);
    const at = (platform, extra) => {
      seen = undefined;
      const home = makeHome();
      const o = wireOpts(home, Object.assign({ platform, rerecord: true }, extra));
      delete o.requireBinary;
      assert.throws(() => wire(makeProject(), o), /stop before writing/);
      return seen;
    };
    for (const p of ["linux"].concat(OFF_LINUX)) {
      assert.equal(at(p, { binaryPath: "/x/unimatrix" }), p === "linux", p + " local");
      assert.equal(at(p, { mcp: true, cloud: true }), false, p + " cloud");
    }
  } finally {
    store.installStore = saved.installStore;
    if (saved.mod) require.cache[wirePath] = saved.mod;
    else delete require.cache[wirePath];
  }
});

// ---- packed client ----
test.describe("packed tarball under a faked darwin", posix.skip ? posix : H.certSkip(), () => {
  const s = H.useStub();
  test("ships platform-modes.js; refuses local, attaches with a bundle", async () => {
    const f = H.makeFixture();
    try {
      const env = envFor(f, { npm_config_cache: path.join(f.root, "npm-cache"), npm_config_update_notifier: "false" });
      const pack = await H.run("npm", ["pack", "--json", "--pack-destination", f.root], { spawn: { cwd: PKG, env }, timeoutMs: 60000 });
      assert.equal(pack.code, 0, pack.err);
      const info = JSON.parse(pack.out)[0];
      assert.ok(info.files.some((x) => x.path === "lib/platform-modes.js"));
      const tgz = fs.readdirSync(f.root).find((n) => n.endsWith(".tgz"));
      const tar = await H.run("tar", ["-xzf", tgz], { spawn: { cwd: f.root } });
      assert.equal(tar.code, 0, tar.err);

      const cli = path.join(f.root, "cli-as-darwin.js");
      fs.writeFileSync(cli, 'Object.defineProperty(process, "platform", { value: "darwin" });\n' +
        `require(${JSON.stringify(path.join(f.root, "package", "bin", "unimatrix.js"))}).run(process.argv.slice(2));\n`);
      const serve = await H.run(process.execPath, [cli, "serve"], { spawn: { cwd: f.proj, env } });
      assert.equal(serve.code, 1);
      assert.equal(serve.err, refusal("serve"));
      const local = await H.run(process.execPath, [cli, "init"], { spawn: { cwd: f.proj, env } });
      assert.equal(local.code, 1, local.out);
      assert.match(local.err, /local init requires Linux; macOS\/Windows are cloud-only/);

      const remote = await H.initBundle(cli, s, f.proj, f.home);
      assert.equal(remote.status, 0, remote.out);
      const root = JSON.parse(fs.readFileSync(path.join(f.home, ".unimatrix", "install.json"), "utf8")).packageRoot;
      assert.ok(fs.existsSync(path.join(root, "lib", "platform-modes.js")), "installed copy carries the declaration");
    } finally {
      f.cleanup();
    }
  });
});
