'use strict';
// nan-033 run access (RA-): t1-gh.js and t1-runs.js against the stub `gh`.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');
const { reader } = require('../t1-gh.js');
const { gateIds, parseCarry, manifestAgrees } = require('../t1-runs.js');
const { load, skipRun, fullRun, carriedRun, stubGh } = require('../test-support/gh-stub.js');
const { CI_DIR, cleanEnv, cleanup } = require('../test-support/git-fixture.js');

const REGISTRY = require('../t1-registry.json');
const SHA = 'a'.repeat(40);
const BASE = 'b'.repeat(40);
const T0 = Date.parse('2026-12-20T00:00:00Z');
const SECOND = 1000;
const HOUR = 3600 * SECOND;

const throwing = { onError: (check, detail) => { throw new Error(`${check}: ${detail}`); } };
const row = (id, ms, extra = {}) => ({ run: { databaseId: id, status: 'completed', conclusion: 'success', event: 'push',
  headSha: SHA, headBranch: 'b', treeId: BASE, createdAt: new Date(ms).toISOString(), url: 'u', ...extra } });
const rowsEvery = (n, step) => Array.from({ length: n }, (_, i) => row(i + 1, T0 + i * step));
const ids = (list) => list.map((r) => r.databaseId).sort((a, b) => a - b);
const upTo = (n) => Array.from({ length: n }, (_, i) => i + 1);

// Runs fn(gh, dir) in this process with the stub first on PATH; `script` replaces the stub's answers.
function withGh({ script, options = throwing, ...stub }, fn) {
  const dir = stubGh(stub);
  const PATH = process.env.PATH;
  if (script) fs.writeFileSync(path.join(dir, 'gh.js'), script);
  process.env.PATH = `${dir}${path.delimiter}${PATH}`;
  try {
    return fn(reader('ra-gate', options), dir);
  } finally {
    process.env.PATH = PATH;
    cleanup(dir);
  }
}

// Created ranges and pages of the run list requests, in order.
const requests = (dir) => fs.readFileSync(path.join(dir, 'calls'), 'utf8').trim().split('\n').map((l) => {
  const q = new URL(JSON.parse(l)[1], 'http://x/').searchParams;
  const [from, to] = q.get('created').split('..');
  return { from, to, page: Number(q.get('page')), size: q.get('per_page') };
});

// Each member that starts a process: how to call it, the stub step it reaches.
const CALLS = {
  run: ['list', (gh) => gh.run('gh', ['run', 'list'])],
  runs: ['list', (gh) => gh.runs('t1.yml')],
  jobs: ['jobs', (gh) => gh.jobs(1)],
  runInfo: ['info', (gh) => gh.runInfo(1)],
  runRows: ['rows', (gh) => gh.runRows({ from: T0, to: T0 + HOUR })],
  allJobs: ['alljobs', (gh) => gh.allJobs(1)],
  attempts: ['attempt', (gh) => gh.attempts(1, 1)],
};

test('RA-01 reader without options: exit 2 with the marker of the gate, and no time limit on any call', () => {
  const dir = stubGh({ records: [fullRun({ sha: SHA })], fail: 'list' });
  const child = (body) => spawnSync(process.execPath, ['-e', `
    const cp = require('child_process'), real = cp.spawnSync;
    cp.spawnSync = (c, a, o) => { console.log('limit', o.timeout, o.killSignal); return real(c, a, o); };
    const gh = require(${JSON.stringify(path.join(CI_DIR, 't1-gh.js'))}).reader('ra-gate');
    ${body}; console.log('alive');`], { encoding: 'utf8', env: cleanEnv({ PATH: `${dir}${path.delimiter}${process.env.PATH}` }) });
  try {
    const failed = child("gh.runs('t1.yml')");
    assert.strictEqual(failed.status, 2, failed.stderr);
    assert.strictEqual(failed.stdout,
      'limit undefined undefined\nT1-GATE ra-gate ERROR gh gh run list failed: HTTP 403: API rate limit exceeded\n');
    const missing = child('gh.attempts(1, 2)');
    assert.strictEqual(missing.status, 2, missing.stderr);
    assert.match(missing.stdout, /T1-GATE ra-gate ERROR gh gh api .*attempts\/2 failed: HTTP 404: Not Found\n$/);
    const good = child('gh.auth(); gh.jobs(1); gh.runInfo(1); gh.manifest(1)');
    assert.strictEqual(good.status, 0, good.stderr);
    assert.strictEqual(good.stdout, `${'limit undefined undefined\n'.repeat(4)}alive\n`);
  } finally {
    cleanup(dir);
  }
});

test('RA-02 a throwing onError: every failing call throws and the process lives on', () => {
  for (const [name, [fail, call]] of Object.entries(CALLS)) {
    withGh({ records: [fullRun({ sha: SHA })], fail }, (gh) => {
      assert.throws(() => call(gh), /^Error: gh: gh .* failed: HTTP 403/, name);
    });
  }
  withGh({ auth: 1 }, (gh) => assert.throws(() => gh.auth(), /^Error: prereq: BLOCKER gh unavailable/));
  withGh({ fail: 'download' }, (gh) => {
    assert.match(gh.manifest(1).error, /^cannot download t1-gates of run 1: HTTP 403/, 'its caller decides');
  });
  const before = process.env.T1_REGISTRY;
  process.env.T1_REGISTRY = path.join(CI_DIR, 'no-such-registry.json');
  try {
    assert.throws(() => reader('ra-gate', throwing).registry(), /^Error: registry: cannot load registry/);
  } finally {
    if (before === undefined) delete process.env.T1_REGISTRY;
    else process.env.T1_REGISTRY = before;
  }
});

test('RA-02 a hanging call ends at timeoutMs, in every member', () => {
  const options = { ...throwing, timeoutMs: 700 };
  const timed = (name, fn) => {
    const start = Date.now();
    fn();
    assert.ok(Date.now() - start < 10 * SECOND, `${name} took ${Date.now() - start} ms`);
  };
  // Ignores TERM. It ends by itself, so that a member without the limit is red here and does not hang.
  const script = "process.on('SIGTERM',()=>{});setTimeout(()=>process.exit(0),15000);";
  for (const [name, [, call]] of Object.entries(CALLS)) {
    withGh({ script, options }, (gh) => timed(name, () => assert.throws(() => call(gh), /^Error: gh: gh .* failed: timed out$/, name)));
  }
  withGh({ script, options }, (gh) => timed('auth', () => assert.throws(() => gh.auth(), /^Error: prereq/)));
  withGh({ script, options }, (gh) => timed('manifest', () => {
    assert.strictEqual(gh.manifest(1).error, 'cannot download t1-gates of run 1: timed out');
  }));
});

test('RA-03 a run list that does not match total_count, or is malformed, is an error', () => {
  const from = T0;
  const to = T0 + HOUR;
  const records = rowsEvery(3, SECOND);
  const list = (stub) => withGh({ records, ...stub }, (gh) => gh.runRows({ from, to }));
  assert.deepStrictEqual(ids(list({})), [1, 2, 3]);
  assert.throws(() => list({ totalCount: 4 }), /list: run list incomplete: 3 of 4/);
  assert.throws(() => list({ totalCount: 2 }), /list: run list incomplete: 3 of 2/);
  assert.throws(() => list({ dropIds: [2] }), /list: run list incomplete: 2 of 3/);

  const good = { id: 1, run_attempt: 1, head_sha: SHA };
  const page = (o) => JSON.stringify({ total_count: 1, workflow_runs: [good], ...o });
  assert.strictEqual(list({ rawRows: page({}) }).length, 1, 'the unedited page is accepted');
  for (const rawRows of ['', 'null', '[]', '<html>', page({ total_count: '1' }), page({ total_count: -1 }), page({ total_count: null }),
    page({ workflow_runs: null }), page({ workflow_runs: [null] }), page({ workflow_runs: [[]] }),
    ...[{ id: '1' }, { id: 0 }, { run_attempt: null }, { run_attempt: 1.5 }, { head_sha: SHA.toUpperCase() }, { head_sha: '--upload-pack=x' }]
      .map((bad) => page({ workflow_runs: [{ ...good, ...bad }] }))]) {
    assert.throws(() => list({ rawRows }), /^Error: json: /, rawRows);
  }
  for (const range of [{ from: NaN, to }, { from, to: undefined }, { from: to, to: from }]) {
    withGh({ records }, (gh) => assert.throws(() => gh.runRows(range), /list: invalid time range/));
  }
});

test('RA-03 total_count that changes between two pages is an error', () => {
  const script = `const n=Number(/&page=(\\d+)/.exec(process.argv[3])[1]);
    const rows=Array.from({length:n===1?100:1},(_,i)=>({id:n*1000+i,run_attempt:1,head_sha:'${SHA}'}));
    console.log(JSON.stringify({total_count:n===1?101:102,workflow_runs:rows}));`;
  withGh({ script }, (gh) => assert.throws(() => gh.runRows({ from: T0, to: T0 + HOUR }), /list: run list changed while it was read/));
});

test('RA-04 a row served twice while another is lost: matching row count, still an error', () => {
  withGh({ records: rowsEvery(101, SECOND), dupIds: [2], dropIds: [1] }, (gh, dir) => {
    assert.throws(() => gh.runRows({ from: T0, to: T0 + HOUR }), /list: run list incomplete: 100 of 101/);
    assert.deepStrictEqual(requests(dir).map((q) => q.page), [1, 2]);
  });
});

test('RA-05 139 runs on two pages: the one on page 2 is found, with every field mapped', () => {
  const records = rowsEvery(139, SECOND);
  Object.assign(records[0].run, { conclusion: 'failure', updatedAt: '2026-12-20T00:30:00Z', headRepo: 'fork/r' });
  records[0].info = { run_attempt: 2, run_started_at: '2026-12-20T00:20:00Z' };
  delete records[1].run.treeId;
  withGh({ records }, (gh, dir) => {
    const rows = gh.runRows({ from: T0 + 1, to: T0 + HOUR - 1 });
    assert.deepStrictEqual(ids(rows), upTo(139), 'from is rounded down, to is rounded up');
    assert.deepStrictEqual(rows.find((r) => r.databaseId === 1), {
      databaseId: 1, attempt: 2, status: 'completed', conclusion: 'failure', event: 'push', headSha: SHA, headBranch: 'b', treeId: BASE,
      path: '.github/workflows/t1.yml', repo: 'o/r', headRepo: 'fork/r', createdAt: '2026-12-20T00:00:00.000Z',
      startedAt: '2026-12-20T00:20:00Z', updatedAt: '2026-12-20T00:30:00Z', url: 'u',
    });
    assert.strictEqual(rows.find((r) => r.databaseId === 2).treeId, null);
    assert.deepStrictEqual(requests(dir), [1, 2].map((page) => (
      { from: '2026-12-20T00:00:00Z', to: '2026-12-20T01:00:00Z', page, size: '100' })));
  });
});

test('RA-06 1,000 runs or more are read in ranges without gap or overlap; 999 are not split', () => {
  const read = (n) => withGh({ records: rowsEvery(n, SECOND) }, (gh, dir) => {
    const to = T0 + (n - 1) * SECOND;
    assert.deepStrictEqual(ids(gh.runRows({ from: T0, to })), upTo(n));
    return requests(dir);
  });
  assert.strictEqual(new Set(read(999).map((q) => q.from + q.to)).size, 1);
  const [whole, ...parts] = read(1000);
  const ranges = [...new Set(parts.map((q) => `${q.from} ${q.to}`))].map((x) => x.split(' ').map(Date.parse));
  assert.deepStrictEqual(ranges.length, 2);
  assert.strictEqual(ranges[0][0], Date.parse(whole.from));
  assert.strictEqual(ranges[1][0], ranges[0][1] + SECOND);
  assert.strictEqual(ranges[1][1], Date.parse(whole.to));
  withGh({ records: [], totalCount: 1000 }, (gh, dir) => {
    assert.throws(() => gh.runRows({ from: T0, to: T0 + 3 * SECOND }), /list: 1000 or more runs in one second/);
    assert.strictEqual(requests(dir).length, 3, 'four seconds, two, one');
  });
});

test('RA-06 a run listed in two ranges is an error', () => {
  const script = `const [,a,b]=/created=([^.]+)\\.\\.([^&]+)/.exec(process.argv[3]);
    console.log(JSON.stringify({total_count:a===b?1:1000,workflow_runs:[{id:7,run_attempt:1,head_sha:'${SHA}'}]}));`;
  withGh({ script }, (gh) => assert.throws(() => gh.runRows({ from: T0, to: T0 + SECOND }), /list: a run is listed twice/));
});

test('RA-07 manifest reads only a regular t1-gates.json of limited size', () => {
  const outside = fs.mkdtempSync(path.join(require('os').tmpdir(), 'ra-outside-'));
  const secret = path.join(outside, 'x.json');
  fs.writeFileSync(secret, '{"from":"outside"}');
  const artifact = (body) => withGh({ script: `const fs=require('fs'),a=process.argv;const dir=a[a.indexOf('-D')+1];
    const file=dir+'/t1-gates.json';${body}` }, (gh) => gh.manifest(1));
  try {
    assert.deepStrictEqual(artifact(`fs.writeFileSync(file,'{"a":1}');fs.writeFileSync(dir+'/other.json','{"b":2}');`), { manifest: { a: 1 } });
    assert.deepStrictEqual(artifact("fs.writeFileSync(dir+'/other.json','{}');"), { manifest: null }, 'no such file');
    assert.deepStrictEqual(artifact("fs.writeFileSync(file,'{');"), { manifest: null }, 'not JSON');
    assert.deepStrictEqual(artifact("fs.writeFileSync(file,'{\"a\":1}'+' '.repeat(60*1024*1024));"), { manifest: null }, '60 MB of valid JSON');
    assert.deepStrictEqual(artifact(`fs.symlinkSync(${JSON.stringify(secret)},file);`), { manifest: null }, 'link to a file outside');
    assert.deepStrictEqual(artifact('fs.mkdirSync(file);'), { manifest: null }, 'directory');
  } finally {
    cleanup(outside);
  }
});

test('RA-08 attempts of a real re-run (52004967031): each with its own result, time and jobs', () => {
  const record = load('rerun-run.json');
  const id = record.run.databaseId;
  withGh({ records: [record] }, (gh) => {
    const got = gh.attempts(id, 2);
    assert.deepStrictEqual(got, record.attempts.map((a, i) => ({ attempt: i + 1, ...a })));
    assert.deepStrictEqual(got.map((a) => a.conclusion), ['failure', 'success']);
    assert.notStrictEqual(got[0].updatedAt, got[1].updatedAt);
    // The run is older than today's registry (#1133), so runKind is not asked here.
    const failed = got.map((a) => a.jobs.filter((j) => j.conclusion !== 'success').map((j) => j.name));
    assert.deepStrictEqual(failed, [['t1 / node-wiring-e2e (os=windows-latest, node=24)', 't1 / t1-verdict'], []]);
    assert.strictEqual(gh.allJobs(id).length, got[0].jobs.length + got[1].jobs.length);
    assert.throws(() => gh.attempts(id, 3), /HTTP 404/);
    for (const count of [0, -1, 1.5, null, '2']) assert.throws(() => gh.attempts(id, count), /json: malformed attempt count/);
  });
  withGh({ script: "console.log('{\"run_attempt\":2}');" }, (gh) => {
    assert.throws(() => gh.attempts(id, 1), /json: attempt does not match/);
  });
});

const CARRY = { run_id: 5, attempt: 2, sha: SHA, decided_attempt: 1 };

test('RA-09 parseCarry: the validated object, or null', () => {
  assert.deepStrictEqual(parseCarry(CARRY), CARRY);
  assert.deepStrictEqual(parseCarry(JSON.stringify(CARRY)), CARRY);
  const bad = [undefined, null, '', 'null', 'x', '[]', [CARRY], 7, true, {}, { ...CARRY, extra: 1 },
    `${JSON.stringify(CARRY)}\n${JSON.stringify(CARRY)}`, JSON.stringify(CARRY) + ' '.repeat(1000)];
  for (const key of Object.keys(CARRY)) {
    const { [key]: _, ...without } = CARRY;
    bad.push(without, { ...without, other: 1 }, { ...CARRY, [key]: null }, { ...CARRY, [key]: [CARRY[key]] });
    if (key !== 'sha') bad.push(...['1', 0, -1, 1.5, 1e21, NaN, Number.MAX_SAFE_INTEGER + 1].map((v) => ({ ...CARRY, [key]: v })));
  }
  for (const sha of [SHA.toUpperCase(), SHA.slice(1), `${SHA}a`, `${SHA}\n`, '--upload-pack=x', 7]) bad.push({ ...CARRY, sha });
  for (const value of bad) {
    assert.strictEqual(parseCarry(value), null, JSON.stringify(value));
    if (value && typeof value === 'object') assert.strictEqual(parseCarry(JSON.stringify(value)), null);
  }
});

test('RA-15 manifestAgrees as carried: only a complete record of a push run', () => {
  const { run, manifest } = carriedRun({ sha: SHA, base: BASE, source: { id: 5, attempt: 1, sha: BASE }, startedAt: '2026-12-20T00:00:00Z' });
  const agrees = (g, r = {}) => manifestAgrees({ ...manifest, ...g }, { ...run, ...r }, 'carried');
  assert.strictEqual(agrees({}), true);
  for (const event of ['workflow_dispatch', 'pull_request']) {
    assert.strictEqual(agrees({ event }, { event }), false, event);
    assert.strictEqual(agrees({ event }), false, `record says ${event}`);
    assert.strictEqual(agrees({}, { event }), false, `run says ${event}`);
  }
  for (const g of [{ carry: null }, { carry: undefined }, { carry: { ...manifest.carry, sha: 'x' } }, { sha: BASE }, { run_id: '1' },
    { outcome: 'full' }, { outcome: 'scope-skip' }, { version: 1 }, { run_attempt: null }, { run_attempt: 0 }, { run_attempt: '1' },
    ...[{ code: 'true' }, { code: 'false' }, { base: '' }, { base: null }, { result: 'failure' }].map((s) => ({ scope: { ...manifest.scope, ...s } }))]) {
    assert.strictEqual(agrees(g), false, JSON.stringify(g));
  }
  for (const kind of ['full', 'scope-skip']) assert.strictEqual(manifestAgrees(manifest, run, kind), false, kind);
});

test('RA-15 full and scope-skip records: as before without the new fields, refused with a carry', () => {
  for (const [kind, other, record] of [['full', 'scope-skip', fullRun({ sha: SHA })], ['scope-skip', 'full', skipRun({ sha: SHA, base: BASE })]]) {
    const { run_attempt: _, carry: __, ...old } = record.manifest;
    for (const g of [record.manifest, old]) {
      assert.strictEqual(manifestAgrees(g, record.run, kind), true, kind);
      assert.strictEqual(manifestAgrees(g, record.run, other), false);
      assert.strictEqual(manifestAgrees(g, record.run, 'carried'), false);
    }
    assert.strictEqual(manifestAgrees({ ...record.manifest, carry: CARRY }, record.run, kind), false, `${kind} with a carry`);
  }
});

test('RA-16 gateIds: every gating and warn job, without scope, latency and the verdict', () => {
  const want = REGISTRY.jobs.map((j) => j.id).filter((id) => !['scope', 'latency', 't1-verdict'].includes(id));
  assert.strictEqual(want.length, REGISTRY.jobs.length - 3);
  assert.deepStrictEqual(gateIds(REGISTRY), want);
});
