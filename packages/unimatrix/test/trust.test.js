"use strict"; // suite-mode: remote
const test = require("node:test");
const assert = require("node:assert");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { TrustError, checkTrust, trustSet, recordTrustIdentity, statIdentity, rightsGrantWrite } = require("../lib/trust.js");

const posixOnly = process.platform === "win32" ? { skip: "posix" } : {};
const ME = "S-1-5-21-1-2-3-1001";

function mkHome() {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "trust-"));
  const u = path.join(home, ".unimatrix");
  const bin = path.join(u, "bin");
  fs.mkdirSync(bin, { recursive: true, mode: 0o700 });
  fs.chmodSync(u, 0o700);
  fs.chmodSync(bin, 0o700);
  for (const f of [path.join(bin, "unimatrix"), path.join(bin, "unimatrix.cmd"), path.join(bin, "shim-entry.js"), path.join(bin, "trust.js"), path.join(u, "install.json")]) {
    fs.writeFileSync(f, "x", { mode: 0o600 });
  }
  return { home, u, bin };
}
const set = (h, platform) => trustSet(h.home, { platform });

test("posix: clean set passes, umask 002 irrelevant", posixOnly, () => {
  const h = mkHome();
  const old = process.umask(0o002);
  try { fs.writeFileSync(path.join(h.u, "redirect.json"), "{}", { mode: 0o600 }); } finally { process.umask(old); }
  fs.chmodSync(path.join(h.u, "redirect.json"), 0o600);
  checkTrust(set(h), "linux", { home: h.home });
});

for (const [name, rel] of [["install.json", "install.json"], ["redirect.json", "redirect.json"], ["shim", "bin/unimatrix"], ["trust.json", "trust.json"]]) {
  test(`posix: group-writable ${name} refused naming path`, posixOnly, () => {
    const h = mkHome();
    const f = path.join(h.u, rel);
    if (!fs.existsSync(f)) fs.writeFileSync(f, "{}");
    fs.chmodSync(f, 0o660);
    assert.throws(() => checkTrust(set(h), "linux", { home: h.home }), (e) => e instanceof TrustError && e.path === f && /group\/other writable/.test(e.reason));
  });
}

test("posix: ~/.unimatrix and bin not 0700 refused", posixOnly, () => {
  for (const which of ["u", "bin"]) {
    const h = mkHome();
    fs.chmodSync(h[which], 0o750);
    assert.throws(() => checkTrust(set(h), "linux", { home: h.home }), (e) => e.path === h[which] && /0700/.test(e.reason));
  }
});

test("posix: foreign owner refused (injected uid)", posixOnly, () => {
  const h = mkHome();
  assert.throws(() => checkTrust(set(h), "linux", { home: h.home, uid: process.geteuid() + 1 }), (e) => /not owned/.test(e.reason));
});

test("posix: symlinked redirect/install/shim refused, not resolved", posixOnly, () => {
  for (const rel of ["redirect.json", "install.json", "bin/unimatrix"]) {
    const h = mkHome();
    const f = path.join(h.u, rel);
    const real = path.join(h.home, "real");
    fs.writeFileSync(real, "{}", { mode: 0o600 });
    try { fs.unlinkSync(f); } catch (_) {}
    fs.symlinkSync(real, f);
    assert.throws(() => checkTrust(set(h), "linux", { home: h.home }), (e) => e.path === f && e.reason === "symlink not allowed");
  }
});

test("posix: missing shim refused as missing; absent redirect fine", posixOnly, () => {
  const h = mkHome();
  fs.unlinkSync(path.join(h.bin, "unimatrix"));
  assert.throws(() => checkTrust(set(h), "linux", { home: h.home }), (e) => e.reason === "missing");
});

test("posix: pkg dir must be 0700, packageRoot parent included", posixOnly, () => {
  const h = mkHome();
  const pkg = path.join(h.u, "pkg");
  const root = path.join(pkg, "1.0.0");
  fs.mkdirSync(root, { recursive: true });
  fs.chmodSync(pkg, 0o755);
  fs.chmodSync(root, 0o700);
  const s = trustSet(h.home, { installJson: { packageRoot: root } });
  assert.ok(s.includes(pkg) && s.includes(root));
  assert.throws(() => checkTrust(s, "linux", { home: h.home }), (e) => e.path === pkg);
});

test("TrustError message", () => {
  const e = new TrustError("/p", "r");
  assert.match(e.message, /trust check failed for \/p: r; run 'npx unimatrix init'/);
});

test("rightsGrantWrite", () => {
  assert.ok(rightsGrantWrite("0x1f01ff"));
  assert.ok(!rightsGrantWrite("0x1200a9"));
  assert.ok(rightsGrantWrite("FA"));
  assert.ok(rightsGrantWrite("GW"));
  assert.ok(!rightsGrantWrite("GR"));
  assert.ok(!rightsGrantWrite("0x120089"));
});

// ---- Windows branch via injected platform + fake spawn ----
function sddl(owner, aces, flags) {
  return `O:${owner}G:${owner}D:${flags === undefined ? "P" : flags}${aces.map((a) => `(A;OICI;${a[0]};;;${a[1]})`).join("")}`;
}
// Captured from windows-latest: icacls <dir> /save f (UTF-16LE file: name line, then DACL only).
const DACL_ONLY = "acl diag\r\nD:(A;;FA;;;BA)(A;OICIID;FA;;;BA)(A;OICIID;FA;;;SY)(A;OICIIOID;GA;;;CO)(A;OICIID;0x1200a9;;;BU)(A;CIID;LC;;;BU)(A;CIID;DC;;;BU)\r\n";
const PROTECTED = "acl diag\r\nD:PAI(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICIIOID;GA;;;CO)(A;OICI;0x1200a9;;;BU)\r\n";
function fakeSpawn(opts = {}) {
  const calls = [];
  const fn = (exe, args, env) => {
    calls.push([exe, args]);
    if (/powershell/i.test(exe)) {
      const ps = (env.UNX_PATHS || "").split("|");
      return { status: 0, stdout: ps.map((p) => (opts.owner ? opts.owner(p) : ME)).join("\r\n") + "\r\n" };
    }
    if (/whoami/i.test(exe)) return { status: 0, stdout: `"HOST\\me","${ME}"\r\n` };
    const p = args[0];
    if (opts.daclOnly) return { status: 0, stdout: typeof opts.daclOnly === "string" ? opts.daclOnly : DACL_ONLY };
    const s = (opts.sddl && opts.sddl(p)) || sddl(ME, [["FA", ME], ["FA", "SY"], ["FA", "BA"]]);
    return { status: 0, stdout: s };
  };
  fn.calls = calls;
  fn.full = () => calls.filter((c) => /whoami/i.test(c[0])).length;
  return fn;
}
const w = (h, spawn) => ({ home: h.home, spawn, env: { SystemRoot: "C:\\Windows" } });

test("win: first event full check, trust.json written; next event spawns nothing", () => {
  const h = mkHome();
  const sp = fakeSpawn();
  const s = set(h, "win32");
  checkTrust(s, "win32", w(h, sp));
  assert.strictEqual(sp.full(), 1);
  assert.ok(sp.calls.every((c) => c[0] === "C:\\Windows\\System32\\whoami.exe" || c[0] === "C:\\Windows\\System32\\icacls.exe"));
  const tj = JSON.parse(fs.readFileSync(path.join(h.u, "trust.json"), "utf8"));
  assert.ok(tj[h.u] && tj[h.u].ino !== undefined);
  const before = sp.calls.length;
  checkTrust(trustSet(h.home, { platform: "win32" }), "win32", w(h, sp)); // set now includes trust.json
  assert.strictEqual(sp.calls.length, before);
});

test("win: real DACL-only icacls output + PowerShell owner SID passes; one owner spawn", () => {
  const h = mkHome();
  const sp = fakeSpawn({ daclOnly: PROTECTED, owner: () => "S-1-5-32-544" });
  checkTrust(set(h, "win32"), "win32", w(h, sp));
  assert.strictEqual(sp.calls.filter((c) => /powershell/i.test(c[0])).length, 1);
  const n = sp.calls.length;
  checkTrust(trustSet(h.home, { platform: "win32" }), "win32", w(h, sp));
  assert.strictEqual(sp.calls.length, n); // matching per-event path spawns nothing
});

test("win: readSddl decodes BOM-less UTF-16LE icacls file (captured bytes)", () => {
  const h = mkHome();
  const sp = fakeSpawn({ owner: () => "S-1-5-32-544" });
  const inner = (exe, a, e) => {
    if (/icacls/i.test(exe)) {
      fs.writeFileSync(a[2], Buffer.from(PROTECTED, "utf16le")); // no BOM, as on windows-latest
      return { status: 0, stdout: "processed file: x\r\nSuccessfully processed 1 files; Failed processing 0 files\r\n" };
    }
    return sp(exe, a, e);
  };
  checkTrust(set(h, "win32"), "win32", w(h, inner));
});

test("win: LA alias allowed only when current user is RID 500", () => {
  const h = mkHome();
  const la = "acl diag\r\nD:PAI(A;OICI;FA;;;LA)(A;OICI;FA;;;SY)\r\n";
  const run = (me) => (exe, a, e) => (/whoami/i.test(exe) ? { status: 0, stdout: `"H\\u","${me}"\r\n` } : fakeSpawn({ daclOnly: la, owner: () => me })(exe, a, e));
  checkTrust(set(h, "win32"), "win32", w(h, run("S-1-5-21-1-2-3-500")));
  const h2 = mkHome();
  assert.throws(() => checkTrust(set(h2, "win32"), "win32", w(h2, run("S-1-5-21-1-2-3-1001"))), /extra writer LA/);
});

test("win: DACL-only + foreign owner SID refused; missing owner refused", () => {
  const h = mkHome();
  assert.throws(() => checkTrust(set(h, "win32"), "win32", w(h, fakeSpawn({ daclOnly: PROTECTED, owner: () => "S-1-5-21-7-7-7-1001" }))), /owner is not current user/);
  assert.throws(() => checkTrust(set(h, "win32"), "win32", w(h, fakeSpawn({ daclOnly: PROTECTED, owner: () => "" }))), /cannot read owner/);
  const bad = (exe, a, e) => (/powershell/i.test(exe) ? { status: 1, stdout: "" } : fakeSpawn({ daclOnly: PROTECTED })(exe, a, e));
  assert.throws(() => checkTrust(set(h, "win32"), "win32", w(h, bad)), /cannot read owner/);
});

test("win: extra writer ACE refused", () => {
  const h = mkHome();
  const sp = fakeSpawn({ sddl: (p) => sddl(ME, [["FA", ME], ["FA", "S-1-5-21-9-9-9-500"]]) });
  assert.throws(() => checkTrust(set(h, "win32"), "win32", w(h, sp)), (e) => e instanceof TrustError && /extra writer S-1-5-21-9-9-9-500/.test(e.reason));
});

test("win: foreign owner refused; unprotected dir DACL refused", () => {
  const h = mkHome();
  assert.throws(() => checkTrust(set(h, "win32"), "win32", w(h, fakeSpawn({ sddl: () => sddl("S-1-5-21-7", [["FA", ME]]) }))), /owner is not current user/);
  assert.throws(() => checkTrust(set(h, "win32"), "win32", w(h, fakeSpawn({ sddl: () => sddl(ME, [["FA", ME]], "") }))), /inheritance/);
});

test("win: file mismatch -> one full check, rewrite, then no spawn", () => {
  const h = mkHome();
  const sp = fakeSpawn();
  checkTrust(set(h, "win32"), "win32", w(h, sp));
  fs.writeFileSync(path.join(h.bin, "shim-entry.js"), "changed-size");
  const s = trustSet(h.home, { platform: "win32" });
  checkTrust(s, "win32", w(h, sp));
  assert.strictEqual(sp.full(), 2);
  checkTrust(s, "win32", w(h, sp));
  assert.strictEqual(sp.full(), 2);
});

test("win: same size + restored mtime + different ino -> full check (R-30)", () => {
  const h = mkHome();
  const sp = fakeSpawn();
  checkTrust(set(h, "win32"), "win32", w(h, sp));
  const f = path.join(h.u, "install.json");
  const st = fs.statSync(f);
  fs.writeFileSync(f + ".new", "x");
  fs.renameSync(f + ".new", f);
  fs.utimesSync(f, st.atime, st.mtime);
  checkTrust(trustSet(h.home, { platform: "win32" }), "win32", w(h, sp));
  assert.strictEqual(sp.full(), 2);
});

test("win: ~/.unimatrix dir ino/mode mismatch triggers exactly one full check", () => {
  const h = mkHome();
  const sp = fakeSpawn();
  checkTrust(set(h, "win32"), "win32", w(h, sp));
  const s = trustSet(h.home, { platform: "win32" });
  // mode mismatch: tamper recorded dir mode
  let tj = JSON.parse(fs.readFileSync(path.join(h.u, "trust.json"), "utf8"));
  tj[h.u].mode += 1;
  fs.writeFileSync(path.join(h.u, "trust.json"), JSON.stringify(tj));
  checkTrust(s, "win32", w(h, sp));
  assert.strictEqual(sp.full(), 2);
  // ino mismatch
  tj = JSON.parse(fs.readFileSync(path.join(h.u, "trust.json"), "utf8"));
  tj[h.u].ino += 1;
  fs.writeFileSync(path.join(h.u, "trust.json"), JSON.stringify(tj));
  checkTrust(s, "win32", w(h, sp));
  assert.strictEqual(sp.full(), 3);
  // dir mtime/size change alone does NOT trigger
  fs.writeFileSync(path.join(h.u, "other"), "z");
  checkTrust(s, "win32", w(h, sp));
  assert.strictEqual(sp.full(), 3);
});

test("win: trust.json malformed/non-object/missing -> full check, never trusted", () => {
  for (const body of ["{not json", "[]", "null", null]) {
    const h = mkHome();
    const sp = fakeSpawn();
    if (body !== null) fs.writeFileSync(path.join(h.u, "trust.json"), body);
    checkTrust(trustSet(h.home, { platform: "win32" }), "win32", w(h, sp));
    assert.strictEqual(sp.full(), 1, String(body));
    assert.doesNotThrow(() => JSON.parse(fs.readFileSync(path.join(h.u, "trust.json"), "utf8")));
  }
});

test("win: failing full check leaves no trust.json rewrite", () => {
  const h = mkHome();
  const sp = fakeSpawn({ sddl: () => sddl(ME, [["FA", "WD"]]) });
  assert.throws(() => checkTrust(set(h, "win32"), "win32", w(h, sp)));
  assert.ok(!fs.existsSync(path.join(h.u, "trust.json")));
});

test("win: missing path -> TrustError missing", () => {
  const h = mkHome();
  const sp = fakeSpawn();
  checkTrust(set(h, "win32"), "win32", w(h, sp));
  fs.unlinkSync(path.join(h.bin, "trust.js"));
  assert.throws(() => checkTrust(trustSet(h.home, { platform: "win32" }), "win32", w(h, sp)), (e) => e.reason === "missing");
});

test("win: concurrent rewrites leave valid JSON", () => {
  const h = mkHome();
  const s = set(h, "win32");
  for (let i = 0; i < 20; i++) { recordTrustIdentity(s, h.home); recordTrustIdentity(s, h.home); }
  JSON.parse(fs.readFileSync(path.join(h.u, "trust.json"), "utf8"));
  assert.deepStrictEqual(fs.readdirSync(h.u).filter((n) => n.includes(".tmp.")), []);
});

test("statIdentity carries size, mtimeMs, ino, mode", () => {
  const h = mkHome();
  const i = statIdentity(path.join(h.u, "install.json"));
  for (const k of ["size", "mtimeMs", "ino", "mode"]) assert.ok(k in i);
});

test("residual: changes nested inside packageRoot are not detected by root-dir identity (documented)", () => {
  const h = mkHome();
  const root = path.join(h.u, "pkg", "1");
  fs.mkdirSync(path.join(root, "sub"), { recursive: true });
  const sp = fakeSpawn();
  const ctx = { platform: "win32", installJson: { packageRoot: root } };
  checkTrust(trustSet(h.home, ctx), "win32", w(h, sp));
  fs.writeFileSync(path.join(root, "sub", "evil.js"), "x");
  checkTrust(trustSet(h.home, ctx), "win32", w(h, sp));
  assert.strictEqual(sp.full(), 1);
});

test("trustSet always lists install.json; missing member is a TrustError (callers decide installed-ness first)", posixOnly, () => {
  const h = mkHome();
  assert.ok(set(h).includes(path.join(h.u, "install.json")));
  fs.unlinkSync(path.join(h.u, "install.json"));
  assert.ok(set(h).includes(path.join(h.u, "install.json")));
  assert.throws(() => checkTrust(set(h), "linux", { home: h.home }), (e) => e instanceof TrustError && /install\.json$/.test(e.path) && e.reason === "missing");
});

// ---- 1036 C2: hook-time trust.json via the hardened core (FR-33 port) ----
const core = require("../lib/trust.js");

test("recordTrustIdentity: 0600, created/unchanged/updated, no .tmp- left", posixOnly, () => {
  const h = mkHome();
  const s = set(h, "win32").filter((p) => p !== h.u); // dir mtime moves on every rewrite
  const tj = path.join(h.u, "trust.json");
  const old = process.umask(0o000);
  try { assert.strictEqual(recordTrustIdentity(s, h.home), "created"); } finally { process.umask(old); }
  assert.strictEqual(fs.statSync(tj).mode & 0o777, 0o600);
  assert.strictEqual(recordTrustIdentity(s, h.home), "unchanged");
  fs.chmodSync(tj, 0o644);
  assert.strictEqual(recordTrustIdentity(s, h.home), "updated");
  assert.strictEqual(fs.statSync(tj).mode & 0o777, 0o600);
  assert.strictEqual(fs.readFileSync(tj, "utf8"), core.trustRecordFor(s, h.home));
  assert.deepStrictEqual(fs.readdirSync(h.u).filter((n) => n.includes(".tmp")), []);
});

test("recordTrustIdentity: trust.json symlink (live, dangling) skipped, link intact, no throw", posixOnly, () => {
  for (const live of [true, false]) {
    const h = mkHome();
    const tgt = path.join(h.home, "elsewhere.json");
    if (live) fs.writeFileSync(tgt, "orig");
    fs.symlinkSync(tgt, path.join(h.u, "trust.json"));
    assert.doesNotThrow(() => recordTrustIdentity(set(h, "win32"), h.home));
    assert.ok(fs.lstatSync(path.join(h.u, "trust.json")).isSymbolicLink());
    assert.strictEqual(fs.existsSync(tgt) ? fs.readFileSync(tgt, "utf8") : null, live ? "orig" : null);
  }
});

test("recordTrustIdentity: rename failure is swallowed and temp removed", () => {
  const h = mkHome();
  const orig = fs.renameSync;
  fs.renameSync = () => { const e = new Error("EIO"); e.code = "EIO"; throw e; };
  try { assert.doesNotThrow(() => recordTrustIdentity(set(h, "win32"), h.home)); } finally { fs.renameSync = orig; }
  assert.deepStrictEqual(fs.readdirSync(h.u).filter((n) => n.includes(".tmp")), []);
});

test("core: hardenedWriteSync fault before-rename leaves no temp; dir fsync failure non-fatal", posixOnly, () => {
  const h = mkHome();
  const f = path.join(h.u, "x.json");
  const r = core.resolveTarget(f);
  assert.throws(() => core.hardenedWriteSync(f, "a", { expect: { target: r.target, hash: "absent" }, mode: 0o600, platform: "linux", fault: (s) => { if (s === "before-rename") throw new Error("boom"); } }), (e) => e instanceof core.SafeWriteError && e.code === "io");
  assert.deepStrictEqual(fs.readdirSync(h.u).filter((n) => n.includes(".tmp")), []);
  const orig = fs.openSync;
  fs.openSync = (p, fl, m) => { if (fl === "r" && p === h.u) throw new Error("nope"); return orig(p, fl, m); };
  try { assert.strictEqual(core.hardenedWriteSync(f, "a", { expect: { target: r.target, hash: "absent" }, mode: 0o600, platform: "linux" }), "written"); } finally { fs.openSync = orig; }
  assert.strictEqual(fs.statSync(f).mode & 0o777, 0o600);
  assert.throws(() => core.hardenedWriteSync(f, "b", { expect: { target: r.target, hash: "absent" }, mode: 0o600, platform: "linux" }), (e) => e.code === "conflict");
  assert.strictEqual(fs.readFileSync(f, "utf8"), "a");
});

test("core: tempPath pattern; renameWithRetry win32 EPERM x3 then ok, posix no retry", () => {
  assert.match(path.basename(core.tempPath("/a/trust.json")), /^\..+\.tmp-[0-9a-f]{16}$/);
  const orig = fs.renameSync;
  let n = 0;
  fs.renameSync = () => { if (n++ < 3) { const e = new Error("EPERM"); e.code = "EPERM"; throw e; } };
  try { core.renameWithRetry("a", "b", "win32", { count: 10, delayMs: 0 }); n = 0; assert.throws(() => core.renameWithRetry("a", "b", "linux")); } finally { fs.renameSync = orig; }
  assert.strictEqual(n, 1);
});
