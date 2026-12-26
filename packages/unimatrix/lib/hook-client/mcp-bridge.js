"use strict";

// mcp-bridge.js (C2 entry, Scope A — ADR-001/002/004). Pure-Node-stdlib
// stdio<->Streamable-HTTP MCP bridge. argv: `node <bridge> [projectHash]`.
// Resolves the credential via remote-resolve.js (bundle > env > store; token
// NEVER on the command line / logged — NFR-06), holds a pinned or CA-verified
// HTTPS connection to mcp_url, proxies stdio JSON-RPC. FAIL-LOUD (persistent, not fail-open).

const ps = require("../project-state");
const { resolveRemote, ResolveError } = require("./remote-resolve.js");
const { StdioFramer } = require("./mcp-bridge/stdio-frame.js");
const { HttpSession } = require("./mcp-bridge/http-session.js");
const { Lifecycle } = require("./mcp-bridge/lifecycle.js");

function isNonEmptyString(v) {
  return typeof v === "string" && v.length > 0;
}

// Resolve + validate the credential the bridge owns. Returns an HttpSession or
// exits non-zero (loud, token-free). `deps` injectable for tests.
function buildSession(projectHash, deps) {
  const errOut = (deps && deps.errOut) || ((s) => process.stderr.write(s));
  const exit = (deps && deps.exit) || ((c) => process.exit(c));

  const env = (deps && deps.env) || process.env;
  const fail = (m) => { errOut("mcp-bridge: " + m + "\n"); exit(1); return null; };
  let r;
  try {
    r = resolveRemote(env, { projectHash, cwd: deps && deps.cwd });
  } catch (e) {
    if (e instanceof ResolveError) return fail(e.message);
    throw e;
  }
  const m = r.mcp;
  if (m === null) return fail("no MCP credential (set UNIMATRIX_BUNDLE, UNIMATRIX_REMOTE_MCP_URL + UNIMATRIX_REMOTE_TOKEN, or run init --bundle)");
  if (!/^https:/.test(m.url) || !isNonEmptyString(m.token)) return fail("credential missing https mcp_url or token");
  // Null fingerprint = CA trust (ADR-006 supersedes vnc-039 ADR-005 refusal).
  return HttpSession.create({ mcpUrl: m.url, token: m.token, pinnedFp: m.pinnedFp, extraHeaders: r.headers, exit, errOut });
}

// Wire the framer/lifecycle/session and run until stdin EOF. `deps` injectable.
function run(session, deps) {
  const stdin = (deps && deps.stdin) || process.stdin;
  const stdout = (deps && deps.stdout) || process.stdout;
  const exit = (deps && deps.exit) || ((c) => process.exit(c));

  const framer = new StdioFramer(stdin, stdout);
  // Forward deps so the lifecycle's errOut floor + injectable clock are wired
  // (N3: run() previously built Lifecycle with no deps → stderr-only, untestable).
  const lifecycle = new Lifecycle(session, deps);

  // #1021: requests arriving before initialize resolves wait for it (else they
  // go session-less -> id:null); on EOF, drain in-flight requests (a TLS verify
  // failure exits 1 there) before teardown + exit 0 after stdout flushes.
  const pending = new Set();
  let init = null;
  framer.onMessage((msg) => {
    const isInit = msg && msg.method === "initialize";
    const gate = init;
    const p = (async () => {
      if (!isInit && gate) await gate;
      const response = await lifecycle.handle(msg);
      if (response !== null) framer.write(response);
    })().catch(() => {}); // pin mismatch already exited loud; keep bridge alive otherwise
    if (isInit) init = p;
    pending.add(p);
    p.then(() => pending.delete(p));
  });

  stdin.on("end", async () => {
    while (pending.size) await Promise.all([...pending]);
    try {
      await session.teardown();
    } catch (_err) {
      // best-effort
    }
    const code = init && !session.protocolVersion ? 1 : 0;
    try { stdout.write("", () => exit(code)); } catch (_e) { exit(code); }
  });
}

function main(argv, deps) {
  argv = argv || process.argv;
  const errOut = (deps && deps.errOut) || ((s) => process.stderr.write(s));
  const exit = (deps && deps.exit) || ((c) => process.exit(c));
  const env = (deps && deps.env) || process.env;
  const projectHash = argv[2];
  const headless = ps.headlessEnvSet(env);
  // D-052/D-053: headless launch outside UNIMATRIX_PROJECT_ROOT = not a project.
  if (!isNonEmptyString(projectHash) && headless && !ps.headlessRootContains(env, (deps && deps.cwd) || process.cwd())) {
    exit(0);
    return;
  }
  // Headless (FR-21): bundle or env MCP URL alone needs no projectHash.
  if (!isNonEmptyString(projectHash) && !headless) {
    errOut("usage: unimatrix mcp-bridge <projectHash>\n");
    exit(2);
    return;
  }
  const session = buildSession(projectHash, deps);
  if (session === null) return; // buildSession already exited loud
  run(session, deps);
}

if (require.main === module) {
  main();
}

module.exports = { main, buildSession, run, isNonEmptyString };
