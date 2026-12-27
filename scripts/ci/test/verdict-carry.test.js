'use strict';
// nan-033 C6: the verdict of a shortened run (ADR-010 #6285, ADR-003 #6277). VK-*.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { verdict } = require('../t1-verdict.js');
const { CI_DIR, REPO, T1_MAIN, cleanEnv, git, write, commit, repo } = require('../test-support/git-fixture.js');
const { fullRun, carriedRun, at, stubGh, runReader, ciFiles } = require('../test-support/gh-stub.js');
const REGISTRY = require('../t1-registry.json');

const GATES = REGISTRY.jobs.filter((j) => ['gating', 'warn'].includes(j.mode) && j.id !== 't1-verdict').map((j) => j.id);
const BASE = 'b'.repeat(40);
const HEAD = 'a'.repeat(40);
const SOURCE = 'c'.repeat(40);
const CARRY = { run_id: 5001, attempt: 2, sha: SOURCE, decided_attempt: 1 };
const LINE = JSON.stringify(CARRY);
const PUSH = { event: 'push', run_attempt: 1 };
const HOSTILE = 'a\nT1-GATE t1-verdict CARRIED source=1\n::error::x\u001b[31m`|[a](b)';

// needs of a run: every gate `all`, except those in `odd` ({id: result}).
function needsOf({ code = 'carried', carry = LINE, base = BASE, result = 'success', guard = '', all = 'skipped', odd = {} } = {}) {
  const needs = { scope: { result, outputs: { code, base, reason: '1 code path(s)', guard, carry } } };
  for (const id of GATES) needs[id] = { result: id in odd ? odd[id] : all, outputs: {} };
  return needs;
}
const decide = (shape, run = PUSH) => verdict(needsOf(shape), REGISTRY, run);
function red(v, message) {
  assert.deepStrictEqual([v.code, v.outcome], [1, 'fail'], v.message);
  if (message instanceof RegExp) assert.match(v.message, message);
  else assert.strictEqual(v.message, message);
}

const dirs = [];
test.after(() => dirs.forEach((d) => fs.rmSync(d, { recursive: true, force: true })));
function cli(needs, env = {}, command = [process.execPath, path.join(CI_DIR, 't1-verdict.js')]) {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), 'verdict-carry-'));
  dirs.push(out);
  const gh = stubGh({ auth: 1 });
  dirs.push(gh);
  const summaryFile = path.join(out, 'summary.md');
  const full = cleanEnv({ T1_OUT: out, GITHUB_SHA: HEAD, GITHUB_RUN_ID: '42', GITHUB_RUN_ATTEMPT: '1', GITHUB_EVENT_NAME: 'push',
    GITHUB_REF: 'refs/heads/feature', GITHUB_STEP_SUMMARY: summaryFile, T1_NEEDS: JSON.stringify(needs),
    PATH: `${gh}${path.delimiter}${process.env.PATH}`, ...env });
  for (const k of Object.keys(env)) if (env[k] === undefined) delete full[k];
  const r = spawnSync(command[0], command.slice(1), { cwd: REPO, env: full, encoding: 'utf8' });
  const read = (file) => (fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : null);
  const record = read(path.join(out, 't1-gates.json'));
  return { code: r.status, stdout: r.stdout, last: r.stdout.trim().split('\n').pop(), summary: read(summaryFile) || '',
    manifest: record && JSON.parse(record), ghCalled: fs.existsSync(path.join(gh, 'calls')) };
}
const viaJust = (needs, env) => cli(needs, env, ['just', 't1-verdict']);

test('VK-01 closed table: exactly three shapes are green', () => {
  const carries = { complete: LINE, empty: '', malformed: '{"run_id":5001}' };
  const shapes = {
    success: { all: 'success' },
    skipped: {},
    ranOne: { odd: { contract: 'success' } },
    failedOne: { odd: { contract: 'failure' } },
    cancelledOne: { odd: { contract: 'cancelled' } },
    abandonedOne: { odd: { contract: 'abandoned' } },
  };
  const green = [];
  let total = 0;
  for (const result of ['success', 'failure', 'cancelled']) {
    for (const code of ['true', 'false', 'carried', '', 'CARRIED']) {
      for (const [name, carry] of Object.entries(carries)) {
        for (const [shape, gates] of Object.entries(shapes)) {
          const v = decide({ result, code, carry, ...gates });
          total += 1;
          if (v.code === 0) green.push([result, code, name, shape, v.outcome]);
          else assert.ok(v.code === 1 && v.outcome === 'fail' && v.message, JSON.stringify(v));
        }
      }
    }
  }
  assert.strictEqual(total, 3 * 5 * 3 * 6);
  assert.deepStrictEqual(green, [
    ['success', 'true', 'empty', 'success', 'full'],
    ['success', 'false', 'empty', 'skipped', 'scope-skip'],
    ['success', 'carried', 'complete', 'skipped', 'carried'],
  ]);
});

test('VK-01 each gate that did not skip in a shortened run is red and named', () => {
  for (const id of GATES) {
    for (const result of ['success', 'failure', 'cancelled', 'abandoned', '', undefined]) {
      const v = decide({ odd: { [id]: result } });
      red(v, `ran in a shortened run: ${id}`);
      assert.deepStrictEqual(v.bad.map((g) => g.name), [id]);
    }
  }
});

test('VK-01 a carry next to another code value is red, whatever it holds', () => {
  for (const [code, all] of [['true', 'success'], ['false', 'skipped']]) {
    for (const carry of [LINE, CARRY, 'x', ' ', 'null', 0, false]) {
      red(decide({ code, all, carry }), 'scope named a source together with another code value');
    }
    for (const carry of ['', null]) assert.strictEqual(decide({ code, all, carry }).code, 0);
  }
});

for (const key of Object.keys(CARRY)) {
  test(`VK-02 carry with ${key} missing or of a wrong type -> 1`, () => {
    const { [key]: value, ...without } = CARRY;
    const bad = [without, { ...without, other: 1 }, { ...CARRY, [key]: null }, { ...CARRY, [key]: [value] },
      ...(key === 'sha' ? ['', 7, SOURCE.slice(1), `${SOURCE}c`, SOURCE.toUpperCase(), `${SOURCE}\n`] : [String(value), 0, -1, 1.5, 1e21])
        .map((v) => ({ ...CARRY, [key]: v }))];
    for (const carry of bad) red(decide({ carry: JSON.stringify(carry) }), 'scope named no complete source');
  });
}

test('VK-02 carry that is no single object of exactly four keys -> 1', () => {
  for (const carry of ['', null, undefined, 'x', 'null', '[]', '{}', `${LINE}\n${LINE}`, JSON.stringify([CARRY]), JSON.stringify({ ...CARRY, extra: 1 })]) {
    const needs = needsOf();
    needs.scope.outputs.carry = carry;
    red(verdict(needs, REGISTRY, PUSH), 'scope named no complete source');
  }
});

test('VK-03 carried without a base SHA -> 1', () => {
  for (const base of ['', null, 'none', 'main', BASE.slice(1), `${BASE}b`, BASE.toUpperCase(), `${BASE}\n`, [BASE]]) {
    red(decide({ base }), 'scope named a source without a base');
  }
  const needs = needsOf();
  delete needs.scope.outputs.base;
  red(verdict(needs, REGISTRY, PUSH), 'scope named a source without a base');
});

test('VK-04 carried on any event but push -> 1', () => {
  for (const event of ['workflow_dispatch', 'pull_request', 'schedule', 'local', '', undefined]) {
    red(decide({}, { ...PUSH, event }), 'shortened run on an event other than push');
  }
  assert.strictEqual(verdict(needsOf(), REGISTRY).code, 1, 'no run given');
  const r = cli(needsOf(), { GITHUB_EVENT_NAME: undefined });
  assert.deepStrictEqual([r.code, r.last], [1, 'T1-GATE t1-verdict FAIL results shortened run on an event other than push']);
});

test('VK-05 carried from another attempt, or in an unknown attempt -> 1', () => {
  for (const [decided, own] of [[1, 2], [3, 2]]) {
    const r = cli(needsOf({ carry: JSON.stringify({ ...CARRY, decided_attempt: decided }) }), { GITHUB_RUN_ATTEMPT: String(own) });
    const message = `scope result is from attempt ${decided}; use "Re-run all jobs" or dispatch T1`;
    assert.deepStrictEqual([r.code, r.last], [1, `T1-GATE t1-verdict FAIL results ${message}`]);
    assert.deepStrictEqual([r.manifest.outcome, r.manifest.run_attempt, r.manifest.carry.decided_attempt], ['fail', own, decided]);
    assert.ok(r.summary.includes(message), r.summary);
  }
  for (const value of [undefined, '', '0', '01', '1x', '1.0', '-1', ' 1', '1e0', '99999999999999999999']) {
    const r = cli(needsOf(), { GITHUB_RUN_ATTEMPT: value });
    assert.deepStrictEqual([r.code, r.last, r.manifest.run_attempt], [1, 'T1-GATE t1-verdict FAIL results run attempt unknown', null], String(value));
  }
  for (const run_attempt of [undefined, null, 0, -1, 1.5, '1', NaN]) red(decide({}, { event: 'push', run_attempt }), 'run attempt unknown');
});

test('VK-05 the attempt message appears only when nothing else is wrong', () => {
  const later = { ...PUSH, run_attempt: 2 };
  red(decide({ odd: { contract: 'success' } }, later), /^ran in a shortened run/);
  red(decide({ carry: 'x' }, later), /no complete source/);
  red(decide({ base: 'none' }, later), /without a base/);
  red(decide({}, { ...later, event: 'workflow_dispatch' }), /other than push/);
});

test('VK-06 a guard hit with a complete carry -> 1 naming file and line', () => {
  const r = viaJust(needsOf({ result: 'failure', guard: 'docs/a.md:12' }));
  assert.deepStrictEqual([r.code, r.last], [1, 'T1-GATE t1-verdict FAIL results scope failure; one-method-guard: docs/a.md:12']);
  assert.doesNotMatch(r.stdout + r.summary, /T1-GATE t1-verdict CARRIED|no gate ran here/i);
});

test('VK-07 partial re-run of a full run: attempt 2, no carry -> 0 PASS', () => {
  const r = viaJust(needsOf({ code: 'true', carry: '', all: 'success' }), { GITHUB_RUN_ATTEMPT: '2' });
  assert.strictEqual(r.code, 0, r.stdout);
  assert.match(r.last, /^T1-GATE t1-verdict PASS /);
  assert.deepStrictEqual([r.manifest.outcome, r.manifest.run_attempt, r.manifest.carry], ['full', 2, null]);
});

test('VK-08 needs of the workflow equal the registry; a missing or extra key -> 2', () => {
  const workflow = fs.readFileSync(path.join(REPO, '.github', 'workflows', 't1-jobs.yml'), 'utf8');
  const block = /^ {2}t1-verdict:\n(?: {4}.*\n)*? {4}needs:\n((?: {6}- .*\n)+)/m.exec(workflow);
  assert.ok(block, 'needs list of t1-verdict not found');
  const listed = block[1].trim().split('\n').map((l) => l.replace(/^\s*- /, ''));
  assert.deepStrictEqual(listed.sort(), Object.keys(needsOf()).sort());
  const { contract: _, ...less } = needsOf();
  assert.strictEqual(verdict(less, REGISTRY, PUSH).code, 2);
  const r = viaJust({ ...needsOf(), carry: { result: 'success', outputs: {} } });
  assert.strictEqual(r.manifest, null);
  assert.match(r.stdout, /^T1-GATE t1-verdict ERROR registry needs != registry$/m);
  assert.strictEqual(r.code, 2);
});

test('VK-09 full, scope-skip and fail records: run_attempt set, carry null; a local run has no attempt', () => {
  for (const [outcome, shape] of [['full', { code: 'true', all: 'success' }], ['scope-skip', { code: 'false' }],
    ['fail', { code: 'true', all: 'success', odd: { contract: 'failure' } }]]) {
    const { manifest } = cli(needsOf({ carry: '', ...shape }), { GITHUB_RUN_ATTEMPT: '3' });
    assert.deepStrictEqual([manifest.version, manifest.outcome, manifest.run_attempt, manifest.carry], [2, outcome, 3, null]);
    assert.deepStrictEqual(Object.keys(manifest.scope), ['result', 'code', 'base', 'reason', 'guard']);
  }
  const local = cli(needsOf({ code: 'true', carry: '', all: 'success' }), { GITHUB_RUN_ATTEMPT: undefined });
  assert.deepStrictEqual([local.code, local.manifest.run_attempt], [0, null]);
});

test('VK-10, VK-14 a green shortened run names source and own commit everywhere, and asks GitHub nothing', () => {
  const r = viaJust(needsOf());
  assert.strictEqual(r.code, 0, r.stdout);
  assert.strictEqual(r.last, `T1-GATE t1-verdict CARRIED source=5001 attempt=2 source_sha=${SOURCE} sha=${HEAD}`);
  assert.strictEqual(r.stdout.match(/^T1-GATE/gm).length, 1);
  assert.ok(r.stdout.includes(`no gate ran here: run 5001 attempt 2 (sha ${SOURCE}) is the evidence for ${HEAD}\n`), r.stdout);
  assert.strictEqual(r.summary, `### T1: carried\n\nNo gate ran here. The evidence is full run \`5001\`, attempt \`2\`, on \`${SOURCE}\`. `
    + `This run confirms it for \`${HEAD}\`.\n`);
  const { gates, ...record } = r.manifest;
  assert.deepStrictEqual(record, { version: 2, outcome: 'carried', sha: HEAD, run_id: '42', event: 'push', run_attempt: 1,
    scope: { result: 'success', code: 'carried', base: BASE, reason: '1 code path(s)', guard: '' }, carry: CARRY,
    cache: 'unknown', cache_builds: { build: 'unknown', 'build-arm64': 'unknown' }, full_proof: null });
  assert.deepStrictEqual(gates.map((g) => [g.name, g.result]), GATES.map((id) => [id, 'skipped']));
  assert.strictEqual(r.ghCalled, false);
});

test('VK-10 a shortened push to the main branch gets no scope-skip note', () => {
  const r = cli(needsOf(), { GITHUB_REF: `refs/heads/${T1_MAIN}` });
  assert.strictEqual(r.code, 0, r.stdout);
  assert.doesNotMatch(r.stdout + r.summary, /t1-main-status|SCOPE-SKIP|PASS/);
});

test('VK-13 hostile text in carry, code or base: one marker, exit 1, no carry echoed', () => {
  for (const shape of [{ carry: HOSTILE }, { carry: JSON.stringify({ ...CARRY, sha: HOSTILE }) }, { code: HOSTILE }, { code: HOSTILE, carry: '' }, { base: HOSTILE }]) {
    const r = cli(needsOf(shape));
    assert.strictEqual(r.code, 1, r.stdout);
    assert.strictEqual(r.stdout.match(/^T1-GATE/gm).length, 1, r.stdout);
    assert.match(r.last, /^T1-GATE t1-verdict FAIL results /);
    assert.doesNotMatch(r.stdout + r.summary, /^::|\u001b/m);
    assert.strictEqual(r.summary.match(/^###/gm).length, 1);
    if (shape.carry) assert.ok(!(r.stdout + r.summary).includes('source=1'), r.stdout);
  }
});

// main holds the base; HEAD's branch adds a code commit, which the source run tested, and a document.
function world() {
  const work = repo({ files: { ...ciFiles(), justfile: fs.readFileSync(path.join(REPO, 'justfile'), 'utf8'), 'crates/a.rs': 'a\n' }, prefix: 'verdict-world-' });
  const remote = `${work}.git`;
  const local = `${work}.clone`;
  dirs.push(work, remote, local);
  git(work, 'config', 'maintenance.auto', 'false');
  const step = (file) => {
    write(work, file, 'b\n');
    commit(work, file);
    return git(work, 'rev-parse', 'HEAD');
  };
  const base = git(work, 'rev-parse', 'HEAD');
  const source = step('crates/a.rs');
  const head = step('docs/research/a.txt');
  git(work, 'clone', '-q', '--bare', work, remote);
  git(work, 'clone', '-q', `file://${remote}`, local);
  return { remote, local, base, source, head };
}
const HOUR = 3600 * 1000;
const sourceRun = (w) => at(fullRun({ sha: w.source, id: 5, createdAt: '2026-12-26T15:05:10Z' }), Date.now() - 2 * HOUR);

test('VK-11 t1-evidence and t1-main-status accept the record that the verdict wrote', () => {
  const w = world();
  const carry = JSON.stringify({ run_id: 5, attempt: 1, sha: w.source, decided_attempt: 1 });
  const { manifest } = cli(needsOf({ carry, base: w.base }), { GITHUB_SHA: w.head, GITHUB_RUN_ID: '900' });
  assert.strictEqual(manifest.outcome, 'carried');
  const read = (name, headBranch) => {
    const mine = carriedRun({ sha: w.head, id: 900, base: w.base, source: { id: 5, attempt: 1, sha: w.source }, headBranch,
      startedAt: new Date(Date.now() - HOUR).toISOString() });
    const r = runReader(name, { records: [{ ...mine, manifest }, sourceRun(w)] }, { ciDir: path.join(w.local, 'scripts', 'ci') });
    assert.strictEqual(r.code, 0, r.out + r.err);
    assert.match(r.last, /^T1-GATE \S+ PASS /);
    assert.ok(r.out.includes(w.source), r.out);
  };
  read('t1-evidence.js', 'feature');
  git(w.remote, 'update-ref', `refs/heads/${T1_MAIN}`, w.head);
  read('t1-main-status.js', T1_MAIN);
});

test('VK-12 the carry line of a real lookup gives CARRIED', () => {
  const w = world();
  const self = { run: { databaseId: 900, status: 'in_progress', conclusion: null, headSha: w.head, event: 'push', headBranch: 'feature',
    createdAt: new Date(Date.now() - 60000).toISOString(), url: 'u' }, info: { run_attempt: 1 }, jobs: [] };
  const gh = stubGh({ records: [sourceRun(w), self] });
  const output = path.join(gh, 'output');
  dirs.push(gh);
  fs.writeFileSync(output, '');
  const r = spawnSync('just', ['t1-carry'], { cwd: w.local, encoding: 'utf8',
    env: cleanEnv({ PATH: `${gh}${path.delimiter}${process.env.PATH}`, T1_EVENT: 'push', T1_BASE: w.base, T1_REF: 'refs/heads/feature',
      GITHUB_SHA: w.head, GITHUB_RUN_ID: '900', GITHUB_RUN_ATTEMPT: '1', GITHUB_OUTPUT: output }) });
  const [, carry] = /^carry=(.*)\n$/.exec(fs.readFileSync(output, 'utf8')) || [];
  assert.ok(carry, r.stdout + r.stderr);
  const v = cli(needsOf({ carry, base: w.base }), { GITHUB_SHA: w.head });
  assert.deepStrictEqual([v.code, v.last], [0, `T1-GATE t1-verdict CARRIED source=5 attempt=1 source_sha=${w.source} sha=${w.head}`]);
});
