'use strict';
// t1-macos-leg.sh with stub `just` and `node` on PATH (test plan C5, MW-20 to MW-25).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn, spawnSync } = require('child_process');
const { CI_DIR, cleanEnv } = require('../test-support/git-fixture.js');
const { macosOutcome } = require('../t1-macos.js');

const HOOK = 'node-hook-client';
const PKG = 'node-package';
const WIRE = 'node-wiring-e2e';


// `cases` maps a recipe to shell code run by the stub `just`.
function setup({ version = 'v20.1.0', cases = {}, limit } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'leg-'));
  const bin = path.join(dir, 'bin');
  fs.mkdirSync(bin);
  const stub = (name, body) => fs.writeFileSync(path.join(bin, name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
  stub('node', `echo ${version}`);
  stub('just', `echo "$1 cert=$E2E_CERT_DIR deadline=$T1_DEADLINE_EPOCH_MS" >> "${dir}/calls"
case "$1" in
${Object.entries(cases).map(([k, v]) => `  ${k}) ${v} ;;`).join('\n')}
  e2e-cert) echo noise; echo "$2" ;;
esac`);
  let script = path.join(CI_DIR, 't1-macos-leg.sh');
  if (limit !== undefined) {
    const text = fs.readFileSync(script, 'utf8');
    const changed = text.replace(/^LIMIT_S=270$/m, `LIMIT_S=${limit}`);
    assert.notStrictEqual(changed, text);
    script = path.join(dir, 't1-macos-leg.sh');
    fs.writeFileSync(script, changed);
    fs.copyFileSync(path.join(CI_DIR, 'gate-lib.sh'), path.join(dir, 'gate-lib.sh'));
  }
  const env = cleanEnv({ PATH: `${bin}${path.delimiter}${process.env.PATH}`, GITHUB_OUTPUT: path.join(dir, 'output'), RUNNER_TEMP: dir });
  delete env.E2E_CERT_DIR;
  const lines = (f) => (fs.existsSync(path.join(dir, f)) ? fs.readFileSync(path.join(dir, f), 'utf8').split('\n').filter(Boolean) : []);
  return { dir, script, env, outputs: () => lines('output'), calls: () => lines('calls') };
}

function leg(opts = {}, args = ['20']) {
  const s = setup(opts);
  const r = spawnSync('bash', [s.script, ...args], { env: s.env, encoding: 'utf8', timeout: 30000 });
  const out = r.stdout.trim().split('\n');
  return { ...s, code: r.status, last: out[out.length - 1], err: r.stderr };
}

test('MW-20, MW-23 suites run in order with a certificate and a 270 s deadline', () => {
  const before = Date.now();
  const r = leg();
  assert.strictEqual(r.code, 0, r.err);
  assert.strictEqual(r.last, 'T1-GATE t1-macos-leg PASS node=20');
  assert.deepStrictEqual(r.outputs(), [HOOK, PKG, WIRE].map((s) => `${s}=success`));
  assert.deepStrictEqual(r.calls().map((c) => c.split(' ')[0]), [HOOK, PKG, 'e2e-cert', WIRE]);
  assert.ok(r.calls()[3].includes(`cert=${r.dir}/e2e-cert `), r.calls()[3]);
  const deadline = /deadline=(\d{13})$/.exec(r.calls()[0])[1];
  assert.ok(Math.abs(Number(deadline) - before - 270000) < 5000, deadline);
});

test('MW-20 Node 18 and 22 have no wiring suite', () => {
  for (const v of ['18', '22']) {
    const r = leg({ version: `v${v}.0.0` }, [v]);
    assert.deepStrictEqual([r.code, r.outputs()], [0, [`${HOOK}=success`, `${PKG}=success`]]);
  }
});

test('MW-20a certificate failure -> wiring not-run, exit 2', () => {
  const r = leg({ cases: { 'e2e-cert': 'exit 2' } });
  assert.strictEqual(r.code, 2);
  assert.deepStrictEqual(r.outputs(), [`${HOOK}=success`, `${PKG}=success`, `${WIRE}=not-run`]);
  assert.strictEqual(r.last, `T1-GATE t1-macos-leg ERROR not-run node=20 ${WIRE}`);
});

test('MW-21 a failing suite does not stop the next', () => {
  const r = leg({ cases: { [HOOK]: 'exit 1' } });
  assert.strictEqual(r.code, 1);
  assert.deepStrictEqual(r.outputs(), [`${HOOK}=failure`, `${PKG}=success`, `${WIRE}=success`]);
  assert.strictEqual(r.last, `T1-GATE t1-macos-leg FAIL suites node=20 failed: ${HOOK}`);
});

test('MW-22 wrong Node major, missing or invalid argument -> 2, nothing run', () => {
  for (const [version, args] of [['v22.1.0', ['20']], ['v2.0.0', ['20']], ['v20.1.0', []], ['v20.1.0', ['']], ['v20.1.0', ['20x']]]) {
    const r = leg({ version }, args);
    assert.deepStrictEqual([r.code, r.outputs(), r.calls()], [2, [], []], r.last);
  }
});

test('MW-25 past the deadline the rest is not-run, for every version', () => {
  for (const v of ['18', '20', '22', '24']) {
    const r = leg({ version: `v${v}.0.0`, limit: 1, cases: { [HOOK]: 'sleep 2; exit 1' } }, [v]);
    assert.strictEqual(r.code, 1);
    const rest = [PKG, ...(v === '20' || v === '24' ? [WIRE] : [])];
    assert.deepStrictEqual(r.outputs(), [`${HOOK}=failure`, ...rest.map((s) => `${s}=not-run`)]);
    assert.strictEqual(r.last, `T1-GATE t1-macos-leg FAIL suites node=${v} failed: ${HOOK} not-run: ${rest.join(' ')}`);
  }
});

test('MW-24 killed in the second suite: the first outcome is kept, the rest reads as not run', async () => {
  const s = setup({ cases: { [PKG]: 'exec sleep 30' } });
  const child = spawn('bash', [s.script, '20'], { env: s.env, stdio: 'ignore', detached: true });
  const closed = new Promise((resolve) => { child.on('close', resolve); });
  const until = Date.now() + 15000;
  while (s.calls().length < 2 && Date.now() < until) await new Promise((resolve) => { setTimeout(resolve, 20); });
  process.kill(-child.pid, 'SIGKILL');
  await closed;
  assert.deepStrictEqual(s.outputs(), [`${HOOK}=success`]);
  const v = macosOutcome({
    scope: { result: 'success', code: 'true' },
    job: { result: 'failure', started: 'success' },
    legs: [{ node: '20', suite: HOOK, raw: 'success' }, { node: '20', suite: PKG, raw: '' }],
  });
  assert.deepStrictEqual([v.outcome, v.reason], ['missing', `not run: node=20 ${PKG}`]);
});
