'use strict';
// tools-check: runner architecture (nan-032 ADR-001 #6221), openssl, version pins. The architecture is
// only ever passed to the pure function; process cases use registry ids that fit this machine.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { runnerCheck, opensslApplies } = require('../tools-check.js');
const { REPO, write, cleanEnv, cleanup } = require('../test-support/git-fixture.js');
const { ciFiles } = require('../test-support/gh-stub.js');

const REGISTRY = require('../t1-registry.json');
const IDS = REGISTRY.jobs.map((j) => j.id);
const EXEMPT = ['scope', 't1-verdict', 'macos-status'];
const HELPER = 'packages/unimatrix/test/helpers/ca-fixture.js';
const PINS = ['1.2.3', '4.5.6', '7.8.9'];
const PASS = 'T1-GATE tools-check PASS';
const NO_OPENSSL = 'T1-GATE tools-check ERROR missing-tool openssl';
const LINUX = { skip: process.platform !== 'linux' && 'the openssl check applies to Linux only' };

const expected = (id) => (id === 'latency' ? 'arm64,x64' : id.endsWith('-arm64') ? 'arm64' : 'x64');
const fits = (id, arch = process.arch) => expected(id).split(',').includes(arch);
const [NATIVE, FOREIGN] = process.arch === 'arm64' ? ['rust-test-arm64', 'rust-test'] : ['rust-test', 'rust-test-arm64'];
const check = (job, arch, graph = true) => runnerCheck({ job, graph, registry: REGISTRY, arch });

const root = fs.mkdtempSync(path.join(os.tmpdir(), 'tools-check-'));
test.after(() => cleanup(root));

// A copy of scripts/ci, with the given text as the certificate helper (null: no helper).
function copy(name, helper) {
  const dir = path.join(root, name);
  for (const [f, text] of Object.entries(ciFiles())) write(dir, f, text);
  if (helper !== null) write(dir, HELPER, helper);
  return dir;
}
const WITH_HELPER = copy('with', fs.readFileSync(path.join(REPO, HELPER), 'utf8'));
const NO_HELPER = copy('without', null);
const THROWING = copy('throwing', "throw new Error('loaded');\n");

// PATH directories that hold only stubs: just and cargo with the given just version, and openssl.
function bin(name, { just = PINS[0], openssl } = {}) {
  const dir = path.join(root, `bin-${name}`);
  const stub = (cmd, body) => { write(dir, cmd, `#!/bin/sh\n${body}\n`); fs.chmodSync(path.join(dir, cmd), 0o755); };
  stub('just', `echo "just ${just}"`);
  stub('cargo', `case "$1" in nextest) echo "cargo-nextest ${PINS[1]}" ;; deny) echo "cargo-deny ${PINS[2]}" ;; esac`);
  if (openssl) stub('openssl', openssl);
  return dir;
}
const realOpenssl = process.env.PATH.split(path.delimiter).map((p) => path.join(p, 'openssl')).find((p) => fs.existsSync(p));
const BIN = {
  none: bin('none'),
  fails: bin('fails', { openssl: 'exit 1' }),
  noSign: bin('no-sign', { openssl: `[ "$1 $2" = "x509 -req" ] && exit 1\nexec "${realOpenssl}" "$@"` }),
  real: bin('real', { openssl: `exec "${realOpenssl}" "$@"` }),
  drift: bin('drift', { just: '0.0.1' }),
};

let runs = 0;
function tools(env, { dir = WITH_HELPER, path: PATH = BIN.none, pins = PINS } = {}) {
  const tmp = path.join(root, `tmp-${runs++}`);
  fs.mkdirSync(tmp);
  const r = spawnSync(process.execPath, [path.join(dir, 'scripts/ci/tools-check.js'), ...pins],
    { encoding: 'utf8', env: cleanEnv({ TMPDIR: tmp, PATH, ...env }) });
  const lines = r.stdout.trimEnd().split('\n');
  return { code: r.status, out: r.stdout + r.stderr, lines, last: lines[lines.length - 1], left: fs.readdirSync(tmp) };
}
const expectRun = (r, code, last) => assert.deepStrictEqual([r.code, r.last], [code, last], r.out);

test('T-1, T-1a, T-4 every registry job accepts exactly its own architectures', () => {
  assert.strictEqual(IDS.filter((id) => expected(id) === 'arm64').length, 11);
  for (const id of IDS) {
    for (const arch of expected(id).split(',')) {
      for (const graph of [true, false]) {
        assert.deepStrictEqual(check(id, arch, graph),
          { checked: true, fault: null, line: `runner job=${id} expected=${expected(id)} found=${arch}` });
      }
    }
  }
});

test('T-2, T-3 every other job and architecture is wrong-arch, with and without the graph', () => {
  for (const id of IDS.filter((x) => x !== 'latency')) {
    const arch = expected(id) === 'arm64' ? 'x64' : 'arm64';
    for (const graph of [true, false]) {
      assert.strictEqual(check(id, arch, graph).fault, `wrong-arch job=${id} expected=${expected(id)} found=${arch}`);
    }
  }
  assert.match(check('latency', 'ia32').fault, /^wrong-arch job=latency expected=arm64,x64 found=ia32$/);
});

test('T-3a a runner of the wrong architecture stops the job', () => {
  for (const env of [{}, { T1_GRAPH: 'true' }]) {
    const r = tools({ GITHUB_JOB: FOREIGN, ...env });
    expectRun(r, 2, `T1-GATE tools-check ERROR wrong-arch job=${FOREIGN} expected=${expected(FOREIGN)} found=${process.arch}`);
    assert.ok(r.lines.includes(`runner job=${FOREIGN} expected=${expected(FOREIGN)} found=${process.arch}`), r.out);
  }
  const ok = tools({ GITHUB_JOB: NATIVE, T1_GRAPH: 'true' });
  expectRun(ok, 0, PASS);
  assert.ok(ok.lines.includes(`runner job=${NATIVE} expected=${process.arch} found=${process.arch}`), ok.out);
});

test('T-5 an unknown or missing job id is a fault only in the T1 graph', () => {
  for (const job of [undefined, '', 't1', 'macos-status']) {
    const env = job === undefined ? {} : { GITHUB_JOB: job };
    const name = job || 'none';
    assert.deepStrictEqual(check(job, 'x64', false), { checked: false, fault: null, line: null });
    assert.strictEqual(check(job, 'x64').fault, `unknown-job ${name}`);
    expectRun(tools({ ...env, T1_GRAPH: 'true' }), 2, `T1-GATE tools-check ERROR unknown-job ${name}`);
    for (const graph of [{}, { T1_GRAPH: 'false' }]) {
      const r = tools({ ...env, ...graph });
      expectRun(r, 0, PASS);
      assert.doesNotMatch(r.out, /^runner /m);
    }
  }
});

test('T-6 no openssl: every checked job this machine can run, and a run without a job id', LINUX, () => {
  const ids = IDS.filter((id) => !EXEMPT.includes(id) && fits(id));
  assert.ok(ids.length >= 12 && ids.includes(NATIVE), ids.join());
  for (const id of ids) expectRun(tools({ CI: 'true', GITHUB_JOB: id, T1_GRAPH: 'true' }), 2, NO_OPENSSL);
  expectRun(tools({ CI: 'true' }), 2, NO_OPENSSL);
});

test('T-6, T-10 to T-12 openssl applies to every job but three, in CI on Linux only', () => {
  const applies = (o) => opensslApplies({ ci: 'true', platform: 'linux', job: '', ...o });
  assert.deepStrictEqual([...IDS, 'macos-remote', 'macos-status', ''].filter((job) => !applies({ job })).sort(), [...EXEMPT].sort());
  for (const platform of ['darwin', 'win32']) assert.strictEqual(applies({ platform }), false);
  for (const ci of [undefined, '']) assert.strictEqual(applies({ ci }), false);
});

test('T-7, T-8 openssl that fails, or fails only to sign', LINUX, () => {
  assert.ok(realOpenssl, 'openssl not on PATH');
  for (const stub of [BIN.fails, BIN.noSign]) {
    expectRun(tools({ CI: 'true', GITHUB_JOB: NATIVE, T1_GRAPH: 'true' }, { path: stub }), 2, NO_OPENSSL);
  }
});

test('T-9 working openssl passes and leaves nothing behind', LINUX, () => {
  assert.ok(realOpenssl, 'openssl not on PATH');
  const r = tools({ CI: 'true', GITHUB_JOB: NATIVE, T1_GRAPH: 'true' }, { path: BIN.real });
  expectRun(r, 0, PASS);
  assert.deepStrictEqual(r.left, []);
});

test('T-10 to T-12 where openssl is not checked the helper is not even loaded', () => {
  for (const dir of [NO_HELPER, THROWING]) {
    expectRun(tools({}, { dir }), 0, PASS);
    expectRun(tools({ CI: 'true', GITHUB_JOB: 'macos-status' }, { dir }), 0, PASS);
    for (const job of ['scope', 't1-verdict']) {
      const r = tools({ CI: 'true', GITHUB_JOB: job, T1_GRAPH: 'true' }, { dir });
      const fault = check(job, process.arch).fault;
      expectRun(r, fault ? 2 : 0, fault ? `T1-GATE tools-check ERROR ${fault}` : PASS);
      assert.doesNotMatch(r.out, /missing-tool/);
    }
  }
});

test('T-13 a helper that is absent or throws is a fault, never a pass', LINUX, () => {
  for (const dir of [NO_HELPER, THROWING]) {
    expectRun(tools({ CI: 'true', GITHUB_JOB: NATIVE }, { dir, path: BIN.real }), 2, NO_OPENSSL);
  }
});

test('T-14 every fault is printed; the marker names the first', LINUX, () => {
  const faults = (r) => r.lines.filter((l) => l.startsWith('fault: ')).map((l) => l.slice(7));
  const wrong = check(FOREIGN, process.arch).fault;
  const all = tools({ CI: 'true', GITHUB_JOB: FOREIGN }, { path: BIN.drift });
  expectRun(all, 2, `T1-GATE tools-check ERROR ${wrong}`);
  assert.deepStrictEqual(faults(all), [wrong, 'missing-tool openssl', 'version-drift just']);
  const two = tools({ CI: 'true', GITHUB_JOB: NATIVE }, { path: BIN.drift });
  expectRun(two, 2, NO_OPENSSL);
  assert.deepStrictEqual(faults(two), ['missing-tool openssl', 'version-drift just']);
  const drift = tools({}, { path: BIN.drift });
  expectRun(drift, 2, 'T1-GATE tools-check ERROR version-drift just');
  assert.deepStrictEqual(faults(drift), []);
});

test('T-15 a hostile job id cannot forge a marker', () => {
  const r = tools({ GITHUB_JOB: `x\n${PASS}\n::error::y`, T1_GRAPH: 'true' });
  assert.strictEqual(r.code, 2);
  assert.strictEqual(r.lines.filter((l) => l.startsWith('T1-GATE')).length, 1, r.out);
  assert.match(r.last, /^T1-GATE tools-check ERROR unknown-job x\\x0a/);
  assert.doesNotMatch(r.out, /::error::/);
});

test('an unusable registry stops a job that has to be checked, and only that', () => {
  const dir = copy('registry', null);
  for (const text of ['{', 'null', '{"version":2}', '{"jobs":[{"id":"x"}]}']) {
    write(dir, 'scripts/ci/t1-registry.json', text);
    for (const env of [{ GITHUB_JOB: 'x' }, { GITHUB_JOB: 'x', T1_GRAPH: 'true' }]) {
      const r = tools(env, { dir });
      assert.strictEqual(r.code, 2, r.out);
      assert.match(r.last, /^T1-GATE tools-check ERROR registry \S/);
    }
    expectRun(tools({}, { dir }), 0, PASS);
  }
});

test('missing pins are a usage error', () => {
  for (const pins of [[], PINS.slice(0, 2), ['', ...PINS.slice(1)]]) {
    expectRun(tools({}, { pins }), 2, 'T1-GATE tools-check ERROR usage missing pinned versions');
  }
});
