"use strict"; // suite-mode: remote
// Suite-mode declarations and their audit (nan-031 C8, ADR-005). The audit reads this file
// too, so local-only primitives in fixtures are built by concatenation.
const { describe, it } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("fs");
const os = require("os");
const path = require("path");
const { spawnSync } = require("child_process");
const { modeOf, auditSuites, PRIMITIVES, EXCEPTIONS } = require("./helpers/suite-modes.js");
const { walkTestFiles } = require("./run-hook-client.js");

const PKG = path.join(__dirname, "..");
const MARK = "// suite-mode: ";
const REQ = "req" + "uire(";
const UDS_STUB = "start" + "UdsStubServer";

const real = () =>
  [...walkTestFiles(__dirname), ...walkTestFiles(path.join(PKG, "opencode-plugin", "test"))].map((f) => ({
    rel: path.relative(PKG, f).split(path.sep).join("/"),
    text: fs.readFileSync(f, "utf8"),
  }));
/** Findings for one extra file on top of the real tree (which has none). */
const auditOne = (text, rel = "test/extra.test.js") => auditSuites([...real(), { rel, text }]);
/** The real tree with one file's text changed, or the file removed (null). */
const auditChanged = (rel, change) =>
  auditSuites(real().map((f) => (f.rel === rel ? { rel, text: change(f.text) } : f)).filter((f) => f.text !== null));

describe("modeOf", () => {
  it("SM-01: accepts both modes on lines 1 to 5, alone or after code, with CRLF", () => {
    for (const mode of ["local", "remote"]) {
      assert.deepEqual(modeOf('"use strict"; ' + MARK + mode + "\nx"), { mode });
      assert.deepEqual(modeOf("// @ts-check\r\n" + MARK + mode + "\r\nx"), { mode });
      for (let line = 0; line < 5; line++) assert.deepEqual(modeOf("\n".repeat(line) + MARK + mode), { mode });
    }
  });

  it("SM-01: rejects missing, line 6, duplicate, conflicting, misspelt and wrong-case values", () => {
    const L = MARK + "local\n";
    const R = MARK + "remote\n";
    const cases = [
      ["", "undeclared"], ['"use strict";\n', "undeclared"], ["\n\n\n\n\n" + L, "undeclared"],
      [L + L, "duplicate"], [L + R, "duplicate"], [L.trim() + " " + R, "duplicate"],
      [MARK + "locl\n", "invalid mode"], [MARK + "Local\n", "invalid mode"], [MARK + "\n", "invalid mode"],
      [MARK + "local, remote\n", "invalid mode"],
    ];
    for (const [text, error] of cases) assert.deepEqual(modeOf(text), { error }, JSON.stringify(text));
  });
});

describe("auditSuites", () => {
  it("SM-05, SM-06: the real tree has no finding", () => {
    assert.deepEqual(auditSuites(real()), []);
  });

  it("SM-06: exactly the 11 local files and the reasoned exceptions", () => {
    const local = real().filter((f) => modeOf(f.text).mode === "local").map((f) => path.posix.basename(f.rel, ".test.js"));
    assert.deepEqual(local.sort(), [
      "compat-matrix", "headless-smoke", "parity-layer2", "parity-layer2-concurrency", "parity-layer2-precompact",
      "parity-layer2-uds", "parity-uds-framing", "parity-uds-sync-stdout", "pkg-binary-copy", "transport-uds", "wiring-e2e-local",
    ]);
    // c14-opencode is absent on purpose: it uses no local-only primitive (D-044).
    assert.deepEqual(EXCEPTIONS.map((e) => path.posix.basename(e.file, ".test.js")).sort(), [
      "bridge-headless-root", "c14-claude", "c14-codex", "codex-detect", "index", "index-decoration", "init-preflight", "mcp-stdio-spawn",
    ]);
    for (const e of EXCEPTIONS) assert.ok(e.reason, e.file);
  });

  it("SM-02: names a file that is undeclared, duplicate, invalid, or local without a primitive", () => {
    const rel = "test/extra.test.js: ";
    assert.deepEqual(auditOne('"use strict";\n'), [rel + "undeclared"]);
    assert.deepEqual(auditOne(MARK + "local\n" + MARK + "local\n"), [rel + "duplicate"]);
    assert.deepEqual(auditOne(MARK + "both\n"), [rel + "invalid mode"]);
    assert.deepEqual(auditOne(MARK + "local\n"), [rel + "declared local but uses no local-only primitive"]);
  });

  it("SM-02: an exception whose file, mode or primitive is gone is stale", () => {
    const rel = "test/bridge-headless-root.test.js";
    const stale = "stale exception " + rel + " net";
    assert.deepEqual(auditChanged(rel, () => null), [stale]);
    assert.deepEqual(auditChanged(rel, () => MARK + "remote\n"), [stale]);
    assert.deepEqual(auditChanged(rel, (t) => t.replace(MARK + "remote", MARK + "local")), [stale]);
  });

  it("SM-03: transport-uds.test.js declared remote fails (AC-09)", () => {
    const rel = "test/hook-client/transport-uds.test.js";
    assert.deepEqual(auditChanged(rel, (t) => t.replace(MARK + "local", MARK + "remote")), [
      rel + ": declared remote but uses uds-stub",
      rel + ": declared remote but uses transport-uds",
      rel + ": declared remote but uses net",
    ]);
  });

  it("SM-04: each primitive triggers on its own; modules only through a require or import", () => {
    const load = (m) => ["const x = " + REQ + '"' + m + '");', "import x from '" + m + "';", "await import(" + '"' + m + '")'];
    const samples = {
      "uds-stub": ["// " + UDS_STUB, "start" + "UdsBlackholeServer()"],
      ["make" + "UdsIngress"]: ["V.make" + "UdsIngress(ctx)"],
      "real-server": load("./helpers/real-server").concat(load("../helpers/real-server.js")),
      "layer2-fixtures": load("../helpers/layer2-fixtures"),
      "fake-package": load("./helpers/fake-package.js"),
      ["E2E_" + "SERVER_BINARY"]: ["process.env.E2E_" + "SERVER_BINARY"],
      "transport-uds": load("../../lib/hook-client/transport-uds"),
      net: load("net").concat(load("node:net")),
    };
    assert.deepEqual(Object.keys(samples), PRIMITIVES.map((p) => p.name));
    for (const [name, texts] of Object.entries(samples)) {
      for (const text of texts) {
        assert.deepEqual(auditOne(MARK + "remote\n" + text), ["test/extra.test.js: declared remote but uses " + name], text);
      }
    }
    for (const text of ["// transport-uds.js and real-server", '"net"', load("./dotnet")[0], load("./net")[0]]) {
      assert.deepEqual(auditOne(MARK + "remote\n" + text), [], text);
    }
  });

  it("SM-07: known limit, a UDS opened through an unlisted primitive is not found", () => {
    assert.deepEqual(auditOne(MARK + "remote\n" + REQ + '"./helpers/some-new-helper")'), []);
  });
});

describe("mixed suites on a platform without local mode", () => {
  it("SM-11a: c14-claude and c14-codex skip the UDS ingress; local cases skip, cloud cases run", () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "suite-modes-"));
    try {
      const fake = path.join(dir, "darwin.js");
      fs.writeFileSync(fake, 'Object.defineProperty(process, "platform", { value: "darwin" });\n');
      const env = { ...process.env };
      delete env.NODE_TEST_CONTEXT;
      for (const [name, skipped] of [["c14-claude", 2], ["c14-codex", 2]]) {
        const file = path.join(__dirname, name + ".test.js");
        // Run directly, not under --test, so that only the suite itself sees the fake platform.
        const r = spawnSync(process.execPath, ["--require", fake, file], { env, encoding: "utf8", timeout: 120000 });
        assert.equal(r.status, 0, name + "\n" + r.stdout + r.stderr);
        assert.equal((r.stdout.match(/# SKIP personal-cloud goal|﹣ .*# personal-cloud goal/g) || []).length, skipped, r.stdout);
        assert.match(r.stdout, /hook_fires_cloud|cloud/, "cloud cases ran");
      }
    } finally {
      fs.rmSync(dir, { recursive: true, force: true });
    }
  });
});
