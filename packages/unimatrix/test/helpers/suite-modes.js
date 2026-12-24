"use strict";
// Suite mode of each Node test file, and the audit of those declarations (nan-031 ADR-005).
// Pure: callers read the files. Known limit: a UDS opened through a primitive that is not
// listed here is not found.

const HEAD_LINES = 5;
const MARK = "// suite-mode:";

/** @returns {{mode: "local"|"remote"}|{error: string}} */
function modeOf(text) {
  const values = [];
  for (const line of text.split("\n").slice(0, HEAD_LINES)) {
    const parts = line.split(MARK);
    for (const p of parts.slice(1)) values.push(p.trim());
  }
  if (values.length === 0) return { error: "undeclared" };
  if (values.length > 1) return { error: "duplicate" };
  if (values[0] !== "local" && values[0] !== "remote") return { error: "invalid mode" };
  return { mode: values[0] };
}

const LOAD = "(?:\\brequire(?:\\.resolve)?\\s*\\(|\\bimport\\s*\\(|\\bimport|\\bfrom)\\s*";
/** Matches a require or import of a helper or lib module by base name, at any path. */
const moduleRe = (name) => new RegExp(LOAD + "([\"'`])(?:[^\"'`\\n]*/)?" + name + "(?:\\.js)?\\1");

// Identifiers count anywhere in the text, comments included; modules need a require or import.
const PRIMITIVES = [
  { name: "uds-stub", re: /\b(?:startUdsStubServer|startUdsBlackholeServer)\b/ },
  { name: "makeUdsIngress", re: /\bmakeUdsIngress\b/ },
  { name: "real-server", re: moduleRe("real-server") },
  { name: "layer2-fixtures", re: moduleRe("layer2-fixtures") },
  { name: "fake-package", re: moduleRe("fake-package") },
  { name: "E2E_SERVER_BINARY", re: /\bE2E_SERVER_BINARY\b/ },
  { name: "transport-uds", re: moduleRe("transport-uds") },
  { name: "net", re: new RegExp(LOAD + "([\"'`])(?:node:)?net\\1") },
];

// `remote` files that may use a local-only primitive. One entry per file and primitive.
const EXCEPTIONS = [
  { file: "test/hook-client/index.test.js", primitive: "transport-uds", reason: "loaded, no socket opened" },
  { file: "test/hook-client/index-decoration.test.js", primitive: "transport-uds", reason: "encodes a frame, no socket opened" },
  { file: "test/c14-claude.test.js", primitive: "makeUdsIngress", reason: "local cases carry linuxLocal" },
  { file: "test/c14-codex.test.js", primitive: "makeUdsIngress", reason: "local cases carry linuxLocal" },
  { file: "test/codex-detect.test.js", primitive: "fake-package", reason: "cases guarded by supported" },
  { file: "test/init-preflight.test.js", primitive: "fake-package", reason: "cases guarded by supported" },
  { file: "test/mcp-stdio-spawn.test.js", primitive: "fake-package", reason: "cases guarded by supported" },
  { file: "test/bridge-headless-root.test.js", primitive: "net", reason: "TCP listener, no UDS" },
];

/**
 * @param {{rel: string, text: string}[]} files  rel is relative to the package, with "/"
 * @returns {string[]} findings; empty when every declaration is right
 */
function auditSuites(files) {
  const findings = [];
  const seen = new Map();
  for (const { rel, text } of files) {
    const m = modeOf(text);
    const used = PRIMITIVES.filter((p) => p.re.test(text)).map((p) => p.name);
    seen.set(rel, { mode: m.mode, used });
    if (m.error) {
      findings.push(rel + ": " + m.error);
    } else if (m.mode === "local") {
      if (used.length === 0) findings.push(rel + ": declared local but uses no local-only primitive");
    } else {
      for (const p of used) {
        if (!EXCEPTIONS.some((e) => e.file === rel && e.primitive === p)) {
          findings.push(rel + ": declared remote but uses " + p);
        }
      }
    }
  }
  for (const e of EXCEPTIONS) {
    const f = seen.get(e.file);
    if (!f || f.mode !== "remote" || !f.used.includes(e.primitive)) {
      findings.push("stale exception " + e.file + " " + e.primitive);
    }
  }
  return findings;
}

module.exports = { modeOf, auditSuites, PRIMITIVES, EXCEPTIONS };
