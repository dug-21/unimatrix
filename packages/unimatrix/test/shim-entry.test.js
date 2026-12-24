"use strict"; // suite-mode: remote
require("./helpers/home-guard"); // R-09: clears ambient config-dir overrides at load
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("fs");
const os = require("os");
const path = require("path");
const { spawnSync } = require("child_process");
const { computeProjectHash, walkToProjectRoot } = require("../lib/hook-client/config.js");

const SRC = path.join(__dirname, "..", "lib", "shim-entry.js");
const TRUST = path.join(__dirname, "..", "lib", "trust.js");
const posix = process.platform === "win32" ? { skip: "posix" } : {};

// Builds ~/.unimatrix/{bin/{shim,shim-entry.js,trust.js},install.json,pkg/1.0.0} + a project.
function fixture(o) {
  o = o || {};
  const base = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "shim-e-")));
  const home = path.join(base, "home");
  const uh = path.join(home, ".unimatrix");
  const bin = path.join(uh, "bin");
  const pkg = path.join(uh, "pkg", "1.0.0");
  for (const d of [uh, bin, path.join(uh, "pkg"), pkg, path.join(pkg, "bin")]) fs.mkdirSync(d, { recursive: true });
  for (const d of [uh, bin, path.join(uh, "pkg")]) fs.chmodSync(d, 0o700);
  const w = (p, c, m) => { fs.writeFileSync(p, c); fs.chmodSync(p, m || 0o644); };
  w(path.join(bin, "unimatrix"), "#!/bin/sh\n", 0o755);
  w(path.join(bin, "shim-entry.js"), fs.readFileSync(SRC));
  if (!o.noTrust) w(path.join(bin, "trust.js"), fs.readFileSync(TRUST));
  const out = path.join(base, "launcher-out.json");
  w(path.join(pkg, "bin", "unimatrix.js"), o.launcher || `require("fs").writeFileSync(${JSON.stringify(out)}, JSON.stringify({args:process.argv.slice(2)}));\nexports.run=(a,c)=>{require("fs").writeFileSync(${JSON.stringify(out)}, JSON.stringify({args:a,pf:Object.keys(c.preflight)}));};\n`);
  const inst = o.install === undefined ? { version: "1.0.0", packageRoot: pkg, node: process.execPath } : o.install;
  if (inst !== null) w(path.join(uh, "install.json"), typeof inst === "string" ? inst : JSON.stringify(inst));
  const proj = path.join(base, "proj");
  fs.mkdirSync(path.join(proj, ".git"), { recursive: true });
  if (!o.noStore) fs.mkdirSync(path.join(uh, computeProjectHash(walkToProjectRoot(proj))), { recursive: true });
  // D-032: macOS/Windows are cloud-only; "installed" there means a credential is present.
  if (!o.noStore && o.install === undefined && process.platform !== "linux") {
    w(path.join(uh, computeProjectHash(walkToProjectRoot(proj)), "remote.json"), "{}", 0o600);
  }
  return { base, home, uh, bin, pkg, proj, out, entry: path.join(bin, "shim-entry.js") };
}

function exec(f, args, extra) {
  const env = Object.assign({}, process.env, { HOME: f.home, USERPROFILE: f.home }, extra || {});
  for (const k of Object.keys(env)) if (k.startsWith("UNIMATRIX_")) delete env[k];
  return spawnSync(process.execPath, [f.entry].concat(args), { cwd: f.proj, env, encoding: "utf8", timeout: 5000 });
}

test("not a project: silent exit 0 even with broken trust, install and package", posix, () => {
  const f = fixture({ noStore: true, noTrust: true, install: "{garbage" });
  fs.rmSync(f.pkg, { recursive: true });
  const r = exec(f, ["hook", "Stop"]);
  assert.equal(r.status, 0);
  assert.equal(r.stdout, "");
  assert.equal(r.stderr, "");
});

test("in project: launcher receives argv, preflight passed", posix, () => {
  const f = fixture();
  const r = exec(f, ["hook", "Stop", "--provider", "codex-cli"]);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, "");
  const got = JSON.parse(fs.readFileSync(f.out, "utf8"));
  assert.deepEqual(got.args, ["hook", "Stop", "--provider", "codex-cli"]);
  assert.deepEqual(got.pf.sort(), ["decision", "install", "project", "trustChecked"]);
});

test("mcp-stdio argv forwarded", posix, () => {
  const f = fixture();
  assert.equal(exec(f, ["mcp-stdio"]).status, 0);
  assert.deepEqual(JSON.parse(fs.readFileSync(f.out, "utf8")).args, ["mcp-stdio"]);
});

test("group-writable install.json -> exit 1 naming path", posix, () => {
  const f = fixture();
  fs.chmodSync(path.join(f.uh, "install.json"), 0o664);
  const r = exec(f, ["hook", "Stop"]);
  assert.equal(r.status, 1);
  assert.equal(r.stdout, "");
  assert.match(r.stderr, /install\.json/);
});

test("tampered sibling trust.js -> exit 1 naming path", posix, () => {
  const f = fixture();
  fs.chmodSync(path.join(f.bin, "trust.js"), 0o666);
  const r = exec(f, ["hook", "Stop"]);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /trust\.js/);
});

test("sibling trust.js absent -> exit 1 naming path in project", posix, () => {
  const f = fixture({ noTrust: true });
  const r = exec(f, ["hook", "Stop"]);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /trust\.js/);
});

test("self-contained: shim-entry + trust only, package dir absent -> verdict, no MODULE_NOT_FOUND", posix, () => {
  const f = fixture();
  fs.rmSync(path.join(f.uh, "pkg"), { recursive: true });
  const r = exec(f, ["hook", "Stop"]);
  assert.doesNotMatch(r.stderr, /MODULE_NOT_FOUND|Cannot find module/);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /unimatrix/);
});

test("packageRoot deleted -> exit 1 naming path", posix, () => {
  const f = fixture();
  fs.rmSync(f.pkg, { recursive: true });
  const r = exec(f, ["hook", "Stop"]);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /1\.0\.0|pkg/);
});

test("install.json missing (Linux project, not installed) -> hint exit 0, no trust failure; mcp-stdio exit 1", posix, () => {
  const f = fixture({ install: null });
  const r = exec(f, ["hook", "Stop"]);
  assert.equal(r.status, 0);
  assert.equal(r.stdout, "");
  if (process.platform === "linux") assert.equal(r.stderr, "unimatrix: not attached on this machine; run 'npx unimatrix init'\n");
  assert.doesNotMatch(r.stderr, /trust check failed/);
  const m = exec(f, ["mcp-stdio"]);
  assert.equal(m.status, 1);
  assert.match(m.stderr, /not attached/);
});

test("installed (credential) but install.json missing -> trust refuses required member, exit 1", posix, () => {
  const f = fixture({ install: null });
  const hash = fs.readdirSync(f.uh).find((n) => /^[0-9a-f]{16}$/.test(n));
  fs.writeFileSync(path.join(f.uh, hash, "remote.json"), "{}");
  const r = exec(f, ["hook", "Stop"]);
  assert.equal(r.status, 1);
  assert.equal(r.stdout, "");
  assert.match(r.stderr, /install\.json/);
});

test("install.json empty object -> not attached (linux hint, exit 0; mcp-stdio exit 1)", posix, () => {
  const f = fixture({ install: {} });
  const r = exec(f, ["hook", "Stop"]);
  assert.equal(r.stdout, "");
  assert.equal(r.status, 0);
  if (process.platform === "linux") assert.match(r.stderr, /not attached/);
  const m = exec(f, ["mcp-stdio"]);
  assert.equal(m.status, 1);
  assert.equal(m.stdout, "");
  assert.match(m.stderr, /not attached/);
});

test("launcher rejection -> exit 1, stderr, never 2, no hang", posix, () => {
  const f = fixture({ launcher: "exports.run=()=>Promise.reject(new Error('boom'));" });
  const r = exec(f, ["hook", "Stop"]);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /boom/);
});

test("launcher sync throw -> exit 1", posix, () => {
  const f = fixture({ launcher: "exports.run=()=>{throw new Error('sync')};" });
  const r = exec(f, ["hook", "Stop"]);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /sync/);
});

test("require() does not auto-run; exports present", () => {
  const m = require(SRC);
  for (const k of ["isUnimatrixProject", "effectiveEnv", "installedDecision", "run"]) assert.equal(typeof m[k], "function");
});

test("installedDecision: macOS/Windows need credential; linux needs valid install", () => {
  const { installedDecision } = require(SRC);
  const f = fixture();
  const p = { hash: "h", kind: "local" };
  assert.equal(installedDecision(p, "darwin", {}, f.home, null).installed, false);
  assert.deepEqual(installedDecision(p, "linux", {}, f.home, { version: "1", packageRoot: f.pkg, node: "n" }), { installed: true, transport: "local" });
  assert.equal(installedDecision(p, "linux", {}, f.home, { version: "1" }).installed, false);
  assert.equal(installedDecision({ hash: "h", kind: "headless" }, "win32", { UNIMATRIX_BUNDLE: "x" }, f.home, null).installed, true);
});

// ---- parity with the platform declaration (nan-031 ADR-004): shim-entry stays literal ----
const { supportsMode } = require("../lib/platform-modes.js");
const { isInstalled } = require("../lib/project-state.js");
const PLATFORMS = ["linux", "darwin", "win32", "freebsd"];

// Platforms where the shim's local-install decision differs from `supports`.
function decisionDisagreements(supports) {
  const { installedDecision } = require(SRC);
  const f = fixture({ install: null });
  const inst = { version: "1.0.0", packageRoot: f.pkg, node: process.execPath };
  return PLATFORMS.filter((p) =>
    (installedDecision({ hash: "h", kind: "local" }, p, {}, f.home, inst).transport === "local") !== supports(p, "local"));
}

// The entry run with process.platform overridden.
function execAs(f, platform, args) {
  const src = `Object.defineProperty(process,"platform",{value:${JSON.stringify(platform)}});require(${JSON.stringify(f.entry)}).run(${JSON.stringify(args)});`;
  const env = Object.assign({}, process.env, { HOME: f.home, USERPROFILE: f.home });
  for (const k of Object.keys(env)) if (k.startsWith("UNIMATRIX_")) delete env[k];
  return spawnSync(process.execPath, ["-e", src], { cwd: f.proj, env, encoding: "utf8", timeout: 10000 });
}

test("platform parity: installedDecision allows local exactly where the declaration does", () => {
  assert.deepEqual(decisionDisagreements(supportsMode), []);
});

test("platform parity control: a declaration that allows local on darwin is caught", () => {
  assert.deepEqual(decisionDisagreements((p, m) => p === "darwin" || supportsMode(p, m)), ["darwin"]);
});

test("platform parity: installedDecision equals project-state.isInstalled on every platform", () => {
  const { installedDecision } = require(SRC);
  const f = fixture({ install: null });
  const valid = { version: "1.0.0", packageRoot: f.pkg, node: process.execPath };
  const cloud = path.join(f.uh, "cloud");
  fs.mkdirSync(cloud);
  fs.writeFileSync(path.join(cloud, "remote.json"), "{}");
  for (const inst of [null, {}, valid]) {
    const file = path.join(f.uh, "install.json");
    if (inst) fs.writeFileSync(file, JSON.stringify(inst));
    for (const project of [{ hash: "h", kind: "local" }, { hash: "cloud", kind: "cloud" }, { hash: "h", kind: "headless" }]) {
      for (const env of [{}, { UNIMATRIX_BUNDLE: "x" }]) {
        for (const p of PLATFORMS) {
          assert.deepEqual(installedDecision(project, p, env, f.home, inst), isInstalled(project, p, { env, home: f.home }),
            JSON.stringify({ inst, project, env, p }));
        }
      }
    }
  }
});

test("platform parity: hint and half-removed-install refusal only where local is supported", posix, () => {
  for (const p of PLATFORMS) {
    const local = supportsMode(p, "local");
    const none = execAs(fixture({ install: null }), p, ["hook", "Stop"]);
    assert.equal(none.status, 0, p + none.stderr);
    assert.equal(none.stderr, local ? "unimatrix: not attached on this machine; run 'npx unimatrix init'\n" : "", p);
    const half = fixture({ install: {} });
    fs.chmodSync(path.join(half.uh, "install.json"), 0o664);
    const r = execAs(half, p, ["hook", "Stop"]);
    assert.equal(r.status, local ? 1 : 0, p + r.stderr);
    if (local) assert.match(r.stderr, /install\.json/);
    else assert.equal(r.stderr, "", p);
  }
});
