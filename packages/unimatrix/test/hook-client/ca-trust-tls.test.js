"use strict"; // suite-mode: remote

// ca-trust-tls.test.js — vnc-050 C10 (ADR-006/007, R-01/R-08/R-09/AC-02):
// unpinned HTTPS uses Node CA verification; untrusted / wrong-host certs get
// ZERO application bytes; extra headers ride every request; reserved headers
// are always the client's. Real sockets; child processes carry
// NODE_EXTRA_CA_CERTS (read only at process start).

const { describe, it, before, after } = require("node:test");
const assert = require("node:assert");
const path = require("path");
const { spawn } = require("child_process");
const { X509Certificate } = require("crypto");
const { makeCaFixture, startByteCapture } = require("../helpers/ca-fixture.js");
const { refusedPort, startSilentTcpServer } = require("../helpers/stub-server.js");
const { computeFingerprint } = require("../../lib/hook-client/cert-pin.js");
const { assertCaOptions, applyExtraHeaders } = require("../../lib/hook-client/tls-guard.js");

const LIB = path.resolve(__dirname, "../../lib/hook-client");
const TOKEN = "tok_SENTINEL_9f8e7d";
const HDR = "hdr_SENTINEL_1a2b3c";
const fx = makeCaFixture();
const opt = fx ? {} : { skip: "openssl unavailable" };

// Run transport-http in a child with the local CA trusted; prints JSON result.
function childPost(port, extra, fn, extraEnv) {
  const script = `
    const t = require(${JSON.stringify(path.join(LIB, "transport-http.js"))});
    const a = JSON.parse(process.env.ARGS), T = { connectMs: 8000, syncMs: 9000, fnfMs: 9000 };
    (a.fn === "ping" ? t.pingForInit(a.url, a.tok, T, null, a.extra)
      : t.post({ url: a.url, token: a.tok, extraHeaders: a.extra, timeouts: T }, { type: "Ping" }, { sync: true }))
      .then((r) => { process.stdout.write(JSON.stringify(Object.assign({}, r, { body: undefined }))); });`;
  // Async spawn: spawnSync would block this process's capture server.
  return new Promise((resolve) => {
    const c = spawn(process.execPath, ["-e", script], {
      env: { ...process.env, NODE_EXTRA_CA_CERTS: fx.caPath, ...extraEnv,
        ARGS: JSON.stringify({ url: `https://127.0.0.1:${port}/v1/s/observe`, tok: TOKEN, extra, fn }) },
    });
    let stdout = "", stderr = "";
    c.stdout.on("data", (d) => { stdout += d; });
    c.stderr.on("data", (d) => { stderr += d; });
    c.on("exit", () => resolve({ res: stdout ? JSON.parse(stdout) : null, stderr, stdout }));
  });
}

// opts: { args, then, killMs } — `then` holds follow-up steps, one per reply
// line (a message to send, or a function returning one); stdin closes after.
function runBridge(port, extraEnv, eofNow, opts) {
  const { args = [path.join(LIB, "mcp-bridge.js")], then = [], killMs = 15000 } = opts || {};
  return new Promise((resolve) => {
    const started = Date.now();
    const c = spawn(process.execPath, args, {
      env: { ...process.env, HOME: fx.dir, NODE_EXTRA_CA_CERTS: fx.caPath, UNIMATRIX_PROJECT_ROOT: process.cwd(),
        UNIMATRIX_REMOTE_MCP_URL: `https://127.0.0.1:${port}/v1/s/mcp`, UNIMATRIX_REMOTE_TOKEN: TOKEN,
        UNIMATRIX_REMOTE_HEADERS: JSON.stringify({ "X-Sentinel": HDR }), ...extraEnv },
    });
    let out = "", err = "", sent = 0;
    c.stdout.on("data", (d) => {
      out += d;
      const replies = out.split("\n").length - 1;
      while (sent < replies && sent < then.length) {
        const step = then[sent++];
        c.stdin.write(JSON.stringify(typeof step === "function" ? step() : step) + "\n");
      }
      if (replies > then.length) c.stdin.end();
    });
    c.stderr.on("data", (d) => { err += d; });
    c.on("close", (code) => { clearTimeout(killer); resolve({ code, out, err, ms: Date.now() - started }); });
    c.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize",
      params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "t", version: "0" } } }) + "\n");
    if (eofNow) c.stdin.end();
    const killer = setTimeout(() => c.kill(), killMs);
  });
}

// Minimal MCP responder: DELETE → 204; the nth POST → replies[n](its JSON-RPC
// id), a raw HTTP response. The last reply repeats.
const mcpScript = (...replies) => (buf, sock) => {
  const s = buf.toString("latin1");
  const reqs = s.split(/(?=POST |DELETE )/).filter(Boolean);
  const last = reqs[reqs.length - 1];
  const he = last.indexOf("\r\n\r\n");
  if (he < 0 || sock._answered === reqs.length) return;
  const m = /content-length:\s*(\d+)/i.exec(last.slice(0, he));
  if (m && Buffer.byteLength(last.slice(he + 4), "latin1") < Number(m[1])) return;
  sock._answered = reqs.length;
  if (last.startsWith("DELETE")) { sock.end("HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n"); return; }
  const n = reqs.filter((r) => r.startsWith("POST")).length;
  const raw = replies[Math.min(n, replies.length) - 1](JSON.parse(last.slice(he + 4)).id, n);
  if (raw.stall) sock.write(raw.stall); else sock.end(raw);
};
const httpRes = (status, headers, body) => "HTTP/1.1 " + status + " X\r\n" + headers.map((h) => h + "\r\n").join("") +
  "Connection: close\r\nContent-Length: " + Buffer.byteLength(body) + "\r\n\r\n" + body;
const JSON_CT = "Content-Type: application/json";
const okInit = (id, n) => httpRes(200, [JSON_CT, "Mcp-Session-Id: sid-" + n], JSON.stringify({ jsonrpc: "2.0", id,
  result: { protocolVersion: "2025-06-18", capabilities: {}, serverInfo: { name: "s", version: "0" } } }));
const okList = (id) => httpRes(200, [JSON_CT], JSON.stringify({ jsonrpc: "2.0", id, result: { tools: [] } }));
const mcpRespond = mcpScript(okInit);
// The server's real refusals: auth.rs, slug_guard.rs, rmcp 1.7.0 tower.rs (no Content-Type).
const refuse = {
  auth401: () => httpRes(401, [JSON_CT], '{"error":"missing or invalid authorization"}'),
  slug403: () => httpRes(403, [JSON_CT], '{"error":"token not permitted for project"}'),
  host403: () => httpRes(403, [], "Forbidden: Host header is not allowed"),
  evicted404: () => httpRes(404, [], "Not Found: Session not found"),
};

describe("vnc-050 C10 CA trust branch", opt, () => {
  const servers = [];
  const cap = async (pair, respond) => { const c = await startByteCapture(pair, respond); servers.push(c); return c; };
  after(() => servers.forEach((c) => c.server.close()));

  it("guard_throws_on_reject_unauthorized_false", () => {
    assert.throws(() => assertCaOptions({ rejectUnauthorized: false }), /rejectUnauthorized:true/);
    assert.throws(() => assertCaOptions({ hostname: "h" }), /rejectUnauthorized:true/, "missing key rejected");
    assert.throws(() => assertCaOptions({ rejectUnauthorized: true, checkServerIdentity: () => undefined }), /hostname/);
    const o = { hostname: "h", rejectUnauthorized: true };
    assert.strictEqual(assertCaOptions(o), o);
  });

  it("reserved_headers_own_even_if_parser_bypassed", () => {
    const h = applyExtraHeaders({}, [["authorization", "x"], ["Mcp-Session-Id", "y"], ["X-A", "1"]]);
    assert.deepStrictEqual(h, { "X-A": "1" });
  });

  for (const [name, which] of [["untrusted_self_signed", "self"], ["ca_trusted_wrong_host", "wrong"]]) {
    it(name + "_zero_bytes_observe_post", async () => {
      const c = await cap(fx[which]);
      const { res, stderr, stdout } = await childPost(c.port, [["X-Sentinel", HDR]]);
      assert.strictEqual(res.ok, false);
      assert.strictEqual(res.failureClass, "connect");
      assert.strictEqual(c.bytes.length, 0, "zero application bytes");
      assert.ok(!(stderr + stdout).includes(TOKEN) && !(stderr + stdout).includes(HDR));
    });

    it(name + "_zero_bytes_ping_for_init", async () => {
      const c = await cap(fx[which]);
      const { res } = await childPost(c.port, [["X-Sentinel", HDR]], "ping");
      assert.strictEqual(res.ok, false);
      assert.ok(!res.message.includes(TOKEN));
      assert.strictEqual(c.bytes.length, 0);
    });

    // Zero-bytes and exit-code are independent subtests: neither masks the other.
    describe(name + "_zero_bytes_bridge", () => {
      let c, r;
      before(async () => { c = await cap(fx[which], mcpRespond); r = await runBridge(c.port); });
      it("zero_application_bytes", () => assert.strictEqual(c.bytes.length, 0));
      it("exit_1_tls_verify_message", () => {
        assert.strictEqual(r.code, 1, r.err);
        assert.match(r.err, /TLS certificate verification failed/);
      });
      it("no_secret_in_output", () => assert.ok(!(r.err + r.out).includes(TOKEN) && !(r.err + r.out).includes(HDR)));
    });

    // #1021: stdin EOF right after the request (printf | bridge) must still
    // fail loud — the bridge drains in-flight requests before exiting.
    it(name + "_bridge_eof_immediately_exits_1", async () => {
      const b = await cap(fx[which], mcpRespond);
      const r = await runBridge(b.port, {}, true);
      assert.strictEqual(b.bytes.length, 0, "zero application bytes");
      assert.strictEqual(r.code, 1, r.err);
    });
  }

  it("global_tls_override_ignored_ca_path", async () => {
    const c = await cap(fx.self);
    const { res } = await childPost(c.port, [], undefined, { NODE_TLS_REJECT_UNAUTHORIZED: "0" });
    assert.strictEqual(res.ok, false);
    assert.strictEqual(c.bytes.length, 0, "zero application bytes");
    const b = await cap(fx.self, mcpRespond);
    const r = await runBridge(b.port, { NODE_TLS_REJECT_UNAUTHORIZED: "0" });
    assert.strictEqual(r.code, 1);
    assert.strictEqual(b.bytes.length, 0);
    assert.ok(!(r.err + r.out).includes(TOKEN), "no token in output");
  });

  it("ca_branch_connects_with_extra_headers_observe_and_ping", async () => {
    const c = await cap(fx.good);
    const { res } = await childPost(c.port, [["X-Sentinel", HDR], ["Authorization", "evil"]]);
    assert.strictEqual(res.status, 204, JSON.stringify(res));
    const s = c.bytes.toString("latin1");
    assert.match(s, new RegExp("X-Sentinel: " + HDR));
    assert.match(s, new RegExp("Authorization: Bearer " + TOKEN));
    assert.ok(!s.includes("evil"));
    const c2 = await cap(fx.good, (b, sock) => {
      if (b.includes("\r\n\r\n") && /"Ping"/.test(b)) {
        const body = '{"type":"Pong","server_version":"t"}';
        sock.end("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: " + body.length + "\r\n\r\n" + body);
      }
    });
    const p = await childPost(c2.port, [["X-Sentinel", HDR]], "ping");
    assert.strictEqual(p.res.ok, true, p.res.message);
    assert.match(c2.bytes.toString("latin1"), new RegExp("X-Sentinel: " + HDR));
  });

  it("env_pair_attach_ca_headers_on_initialize_and_delete", async () => {
    const c = await cap(fx.good, mcpRespond);
    const r = await runBridge(c.port);
    assert.strictEqual(r.code, 0, r.err);
    assert.match(r.out, /"serverInfo"/);
    const s = c.bytes.toString("latin1");
    assert.match(s, /^POST \/v1\/s\/mcp/);
    assert.match(s, /DELETE \/v1\/s\/mcp/);
    assert.strictEqual(s.split("X-Sentinel: " + HDR).length - 1, 2, "header on POST and DELETE");
    assert.ok(!r.err.includes(TOKEN) && !r.err.includes(HDR));
  });

  it("bridge_http_env_url_exits_1_naming_var (F1)", async () => {
    const r = await runBridge(1, { UNIMATRIX_REMOTE_MCP_URL: "http://127.0.0.1:1/v1/s/mcp" });
    assert.strictEqual(r.code, 1);
    assert.match(r.err, /UNIMATRIX_REMOTE_MCP_URL must be an https:\/\/ URL/);
    assert.strictEqual(r.out, "");
    assert.ok(!r.err.includes(TOKEN) && !r.err.includes("127.0.0.1"));
  });

  it("bridge_bundle_conflict_exits_1_naming_var", async () => {
    const r = await runBridge(1, { UNIMATRIX_BUNDLE: "x" });
    assert.strictEqual(r.code, 1);
    assert.match(r.err, /UNIMATRIX_REMOTE_MCP_URL/);
    assert.ok(!r.err.includes(TOKEN));
  });
});

// #1081: a refused / unreachable / hung handshake must reach the client as an
// error on ITS id, plus one stderr line and exit 1 — never a silent hang.
describe("bridge failure contract through `unimatrix mcp-bridge` (#1081)", opt, () => {
  const T401 = "auth 401: token invalid or revoked";
  const T403 = "auth 403: token not permitted for slug or request refused";
  const servers = [];
  const cap = async (respond) => { const c = await startByteCapture(fx.good, respond); servers.push(c); return c; };
  after(() => servers.forEach((c) => c.server.close()));
  const args = [path.resolve(LIB, "../../bin/unimatrix.js"), "mcp-bridge"];
  const pin = (pair) => computeFingerprint(new X509Certificate(pair.cert).raw);
  const list = (id) => ({ jsonrpc: "2.0", id, method: "tools/list" });
  // A pinned child gets no CA, so only the pin can admit the server.
  const trusts = fx ? { pinned: { UNIMATRIX_REMOTE_FINGERPRINT: pin(fx.good), NODE_EXTRA_CA_CERTS: "" }, ca: {} } : { pinned: {}, ca: {} };

  // Runs the bridge; asserts reply ids, nothing disclosed, and the exit code.
  async function run(port, env, ids, code, opts) {
    const r = await runBridge(port, env, false, { args, ...opts });
    r.replies = r.out.split("\n").filter(Boolean).map((l) => JSON.parse(l));
    assert.deepStrictEqual(r.replies.map((m) => m.id), ids, r.err);
    assert.strictEqual(r.code, code, r.err);
    for (const s of [TOKEN, HDR, "127.0.0.1", "/v1/", "sid-", "missing or invalid", "for project", "Forbidden:", "Not Found:"]) {
      assert.ok(!(r.out + r.err).includes(s), "discloses " + s + ": " + r.out + r.err);
    }
    return r;
  }
  const failsWith = (m, text) => assert.strictEqual(m.error && m.error.message, text);

  for (const [trust, env] of Object.entries(trusts)) {
    for (const [name, reply, text] of [
      ["401", refuse.auth401, T401],
      ["403_slug", refuse.slug403, T403],
      ["403_rmcp_host_no_content_type", refuse.host403, T403],
      ["403_stalled_body", () => ({ stall: "HTTP/1.1 403 X\r\nContent-Type: application/json\r\nContent-Length: 99\r\n\r\n{" }), T403],
    ]) {
      it(`handshake_${name}_${trust}_error_reply_one_line_exit_1`, async () => {
        const c = await cap(mcpScript(reply));
        const r = await run(c.port, env, [1], 1);
        failsWith(r.replies[0], text);
        assert.strictEqual(r.replies[0].error.code, -32001);
        assert.strictEqual(r.err, "mcp-bridge: " + text + "\n");
        assert.ok(r.ms < 10000, "replied without waiting for the body");
      });
    }

    for (const [name, headers, text] of [
      ["unexpected_content_type", ["Content-Type: text/SERVER_TEXT"], "unexpected content-type"],
      ["malformed_json", [JSON_CT], "malformed JSON response"],
    ]) {
      it(`handshake_200_${name}_${trust}_fixed_text_one_line_exit_1`, async () => {
        const c = await cap(mcpScript(() => httpRes(200, headers, "<html>SERVER_TEXT</html>")));
        const r = await run(c.port, env, [1], 1);
        failsWith(r.replies[0], text);
        assert.strictEqual(r.err, "mcp-bridge: " + text + "\n");
        assert.ok(!(r.out + r.err).includes("SERVER_TEXT"), "no server text in the reply or on stderr");
      });
    }

    it(`handshake_connection_refused_${trust}_error_reply_one_line_exit_1`, async () => {
      const r = await run(await refusedPort(), env, [1], 1);
      failsWith(r.replies[0], "MCP endpoint unreachable");
      assert.strictEqual(r.err, "mcp-bridge: MCP endpoint unreachable (ECONNREFUSED)\n");
    });

    it(`handshake_hung_server_${trust}_times_out_at_15s_exit_1`, async () => {
      const c = await cap(() => {}); // TLS completes, no response headers ever
      const silent = await startSilentTcpServer(); // TLS never completes
      try {
        const opts = { killMs: 25000 };
        const [a, b] = await Promise.all([run(c.port, env, [1], 1, opts), run(silent.port, env, [1], 1, opts)]);
        for (const [r, phase] of [[a, "initialize"], [b, "connect"]]) {
          failsWith(r.replies[0], "MCP endpoint timed out");
          assert.match(r.err, new RegExp("^mcp-bridge: transport_timeout phase=" + phase + " [^\\n]*\\n$"));
        }
      } finally { await silent.close(); }
    });

    it(`mid_session_401_${trust}_own_ids_one_line_recovers_exit_0`, async () => {
      const c = await cap(mcpScript(okInit, refuse.auth401, refuse.auth401, okList));
      const r = await run(c.port, env, [1, 2, 3, 4], 0, { then: [list(2), list(3), list(4)] });
      failsWith(r.replies[1], T401);
      failsWith(r.replies[2], T401);
      assert.ok(r.replies[3].result, "recovers once the server accepts again");
      assert.strictEqual(r.err, "mcp-bridge: " + T401 + "\n", "one line, no re-init");
    });

    for (const status of [422, 502]) {
      it(`mid_session_${status}_stalled_html_body_${trust}_prompt_reply_one_request`, async () => {
        const c = await cap(mcpScript(okInit, () => ({ stall: `HTTP/1.1 ${status} X\r\nContent-Type: text/html\r\nContent-Length: 99\r\n\r\n<` })));
        const r = await run(c.port, env, [1, 2], 0, { then: [list(2)] });
        failsWith(r.replies[1], "MCP endpoint returned HTTP " + status);
        assert.strictEqual(r.err, "mcp-bridge: MCP endpoint returned HTTP " + status + "\n", "no re-init");
        assert.strictEqual(c.bytes.toString("latin1").split("POST ").length - 1, 2, "initialize + exactly one call, never resent");
        assert.ok(r.ms < 10000, "replied without waiting for the body");
      });
    }

    it(`mid_session_server_down_${trust}_error_reply_one_line_exit_0`, async () => {
      const c = await cap(mcpScript(okInit));
      const r = await run(c.port, env, [1, 2, 3], 0, { then: [() => { c.server.close(); return list(2); }, list(3)] });
      failsWith(r.replies[1], "MCP endpoint unreachable");
      failsWith(r.replies[2], "MCP endpoint unreachable");
      assert.strictEqual(r.err, "mcp-bridge: MCP endpoint unreachable (ECONNREFUSED)\n");
    });

    it(`evicted_session_rmcp_404_no_content_type_${trust}_reinits_once`, async () => {
      const c = await cap(mcpScript(okInit, refuse.evicted404, okInit, okList));
      const r = await run(c.port, env, [1, 2], 0, { then: [list(2)] });
      assert.ok(r.replies[1].result, "the evicted call succeeds after re-init");
      assert.strictEqual(c.bytes.toString("latin1").split('"method":"initialize"').length - 1, 2, "one re-init");
      assert.strictEqual(r.err, "mcp-bridge: session evicted (404); re-init\n", "no failure line for a healed 404");
    });
  }

  it("handshake_wrong_pin_exits_1_zero_bytes", async () => {
    const c = await cap(mcpScript(okInit));
    const r = await runBridge(c.port, { UNIMATRIX_REMOTE_FINGERPRINT: pin(fx.self) }, false, { args });
    assert.strictEqual(r.code, 1);
    assert.match(r.err, /mismatch/i);
    assert.strictEqual(c.bytes.length, 0, "zero application bytes");
    assert.ok(!(r.err + r.out).includes(TOKEN));
  });
});
