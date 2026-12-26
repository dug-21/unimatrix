'use strict';
// t1-evidence on scope-skipped runs, runKind, and tool failures (nan-031 test plan C4, RR-02 to RR-16).
// The skip run comes from fixtures/scope-skip-run.json; everything changed on top of it is synthetic.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { REPO, git, write, commit, repo, cleanup, ORIGIN_MAIN, T1_MAIN } = require('../test-support/git-fixture.js');
const { clone, load, skipRun, fullRun, runReader, ciFiles } = require('../test-support/gh-stub.js');
const { runKind, classifyJobs } = require('../t1-runs.js');
const { durationLine } = require('../t1-evidence.js');

const REGISTRY = require('../t1-registry.json');
const FULL = load('gh-run-view-jobs.json').jobs;
const SKIP = load('scope-skip-run.json').jobs;
const DOC = 'docs/research/a.txt';
const OTHER_SHA = 'c'.repeat(40);

// A repository with the real scripts/ci on its main branch, and one commit that changes `files`.
const dirs = [];
function branch(...files) {
  const dir = repo({ files: { ...ciFiles(), justfile: fs.readFileSync(path.join(REPO, 'justfile'), 'utf8'), 'crates/a.rs': 'a\n', [DOC]: 'a\n' }, prefix: 'evidence-' });
  dirs.push(dir);
  files.forEach((f) => write(dir, f, 'changed\n'));
  commit(dir);
  return { dir, sha: git(dir, 'rev-parse', 'HEAD'), base: git(dir, 'rev-parse', ORIGIN_MAIN) };
}
const docs = branch(DOC);
const code = branch(DOC, 'crates/a.rs');
test.after(() => dirs.forEach(cleanup));

const evidence = (at, records, { env, viaJust, ...stub } = {}) => runReader('t1-evidence.js', { records: [].concat(records), ...stub },
  { ciDir: path.join(at.dir, 'scripts/ci'), env, viaJust });
// The skip run on that branch, changed by `edit`.
const skip = (at = docs, edit = () => {}) => {
  const r = skipRun(at);
  edit(r);
  return r;
};
const never = (r, label) => assert.ok([1, 2].includes(r.code) && !/ (PASS|SCOPE-SKIP) /.test(r.last), `${label}: ${r.code} ${r.out}${r.err}`);

test('RR-02 proven skip, local non-code, same base -> 3 SCOPE-SKIP', () => {
  const r = evidence(docs, skip());
  assert.strictEqual(r.code, 3, r.out + r.err);
  assert.match(r.last, new RegExp(`^T1-GATE t1-evidence SCOPE-SKIP run=7001 attempt=\\d+ sha=${docs.sha} base=${docs.base} reason=all 1 path\\(s\\) allowlisted$`));
  assert.match(r.out, /^CI machinery unchanged$/m);
});

test('RR-02 values CI sets for the scope job do not reach the local classification', () => {
  const r = evidence(docs, skip(), { env: { T1_EVENT: 'workflow_dispatch', T1_REF: 'x', T1_BEFORE: 'x', GITHUB_OUTPUT: '/nonexistent/x' } });
  assert.strictEqual(r.code, 3, r.out);
});

test('exit 3 reaches the caller of just', () => {
  const r = evidence(docs, skip(), { viaJust: 't1-evidence' });
  assert.strictEqual(r.code, 3, r.out + r.err);
  assert.match(r.last, /^T1-GATE t1-evidence SCOPE-SKIP /);
});

test('RR-03 code HEAD citing a skip -> 1, deciding paths', () => {
  const r = evidence(code, skip(code));
  assert.strictEqual(r.code, 1);
  assert.match(r.out, /^ {2}path: crates\/a\.rs$/m);
  assert.match(r.last, /FAIL code-change local classification is code: 1 code path\(s\)$/);
});

test('RR-04 different base -> 1, both bases and the fix', () => {
  const r = evidence(docs, skip({ ...docs, base: OTHER_SHA }));
  assert.strictEqual(r.code, 1);
  assert.ok(r.last.endsWith(`FAIL base CI base=${OTHER_SHA} local base=${docs.base}; run: git fetch origin ${T1_MAIN}`), r.last);
});

test('RR-05 skipped push to the main branch -> 1, points to t1-main-status', () => {
  const r = evidence(docs, skip(docs, (s) => { Object.assign(s.run, { event: 'push', headBranch: T1_MAIN }); }));
  assert.strictEqual(r.code, 1);
  assert.match(r.last, /FAIL main-skip .*just t1-main-status$/);
});

test('RR-06 job list and manifest disagree, both ways -> 1', () => {
  const says = (outcome, c) => (r) => { r.manifest.outcome = outcome; r.manifest.scope.code = c; };
  const a = evidence(docs, skip(docs, says('full', 'true')));
  const full = fullRun(docs);
  says('scope-skip', 'false')(full);
  full.manifest.scope.base = docs.base;
  const b = evidence(docs, full);
  for (const r of [a, b]) {
    assert.strictEqual(r.code, 1, r.out);
    assert.match(r.last, /FAIL manifest job list and t1-gates\.json disagree/);
  }
  assert.strictEqual(evidence(docs, fullRun(docs)).code, 0);
});

const BAD_MANIFEST = {
  missing: (r) => { delete r.manifest; },
  malformed: (r) => { r.manifest = '{'; },
  'not an object': (r) => { r.manifest = 'null'; },
  'version 1': (r) => { r.manifest.version = 1; },
  'other run': (r) => { r.manifest.run_id = '9'; },
  'outcome fail': (r) => { r.manifest.outcome = 'fail'; },
  'scope failed': (r) => { r.manifest.scope.result = 'failure'; },
  'no scope': (r) => { delete r.manifest.scope; },
};

test('RR-07 unusable manifest, on a skip and on a full run -> 1 or 2', () => {
  for (const [name, edit] of Object.entries(BAD_MANIFEST)) {
    never(evidence(docs, skip(docs, edit)), `skip ${name}`);
    const full = fullRun(docs);
    edit(full);
    never(evidence(docs, full), `full ${name}`);
  }
  assert.strictEqual(evidence(docs, skip(docs, BAD_MANIFEST.missing)).code, 2);
});

test('RR-07 manifest sha other than HEAD, unless the run is a pull_request run', () => {
  for (const event of ['push', 'workflow_dispatch']) {
    never(evidence(docs, skip(docs, (r) => { r.run.event = event; r.manifest.event = event; r.manifest.sha = OTHER_SHA; })), event);
  }
  never(evidence(docs, skip(docs, (r) => { r.manifest.scope.base = 'none'; })), 'base none');
});

const FORK = { env: { T1_EVIDENCE_FORK: '1' } };
const fork = (at = docs, edit = () => {}) => skip(at, (r) => {
  r.run.event = 'pull_request';
  Object.assign(r.manifest, { event: 'pull_request', sha: OTHER_SHA });
  edit(r);
});

test('RR-07a fork skip: the manifest sha is the merge commit -> 3', () => {
  const r = evidence(docs, fork(), FORK);
  assert.strictEqual(r.code, 3, r.out + r.err);
  assert.match(r.last, new RegExp(`SCOPE-SKIP run=7001 .*sha=${docs.sha} `));
  assert.ok(r.calls.some((c) => c.includes('t1-pr.yml')));
});

test('RR-07b fork skip with one condition broken -> 1 or 2', () => {
  const m = (o) => (r) => Object.assign(r.manifest, o);
  const cases = {
    'event push': m({ event: 'push' }), 'event absent': (r) => { delete r.manifest.event; },
    'sha empty': m({ sha: '' }), 'sha short': m({ sha: 'c'.repeat(39) }), 'sha non-hex': m({ sha: 'g'.repeat(40) }),
    'sha newline': m({ sha: `${OTHER_SHA}\n` }), 'sha array': m({ sha: [OTHER_SHA] }), 'run_id': m({ run_id: '9' }),
    'head sha': (r) => { r.run.headSha = OTHER_SHA; }, base: (r) => { r.manifest.scope.base = OTHER_SHA; },
    'manifest full': m({ outcome: 'full' }),
    'jobs full': (r) => { r.jobs = FULL; },
  };
  for (const [name, edit] of Object.entries(cases)) never(evidence(docs, fork(docs, edit), FORK), name);
  never(evidence(code, fork(code), FORK), 'local code');
});

test('RR-07c the exception follows the event of the run, not T1_EVIDENCE_FORK', () => {
  const r = evidence(docs, fork(docs, (x) => { x.run.event = 'push'; }), FORK);
  assert.strictEqual(r.code, 1);
  assert.match(r.last, /FAIL manifest/);
});

test('RR-08 non-code run in which latency ran -> 1; latency failing on a full run -> 0', () => {
  const ran = skip(docs, (r) => { r.jobs.find((j) => j.name.startsWith('t1 / latency')).conclusion = 'success'; });
  assert.strictEqual(evidence(docs, ran).code, 1);
  const full = fullRun(docs);
  full.jobs.filter((j) => j.name.startsWith('t1 / latency')).forEach((j) => { j.conclusion = 'failure'; });
  assert.strictEqual(evidence(docs, full).code, 0);
});

test('RR-09 skipped jobs of an unexpanded matrix: one line per job id, no noise', () => {
  const names = ['t1 / node-package (os=${{ matrix.os }}, node=${{ matrix.node }})', 't1 / node-package', 't1 / node-package (os=, node=)'];
  for (const name of names) {
    const jobs = FULL.filter((j) => !j.name.startsWith('t1 / node-package')).concat({ name, status: 'completed', conclusion: 'skipped' });
    const c = classifyJobs(jobs, REGISTRY);
    assert.deepStrictEqual(c.blockers, ['node-package skipped (matrix not expanded)']);
    assert.strictEqual(c.rows.filter((r) => r.name.includes('node-package')).length, 1);
  }
  const r = evidence(docs, skip(docs, (s) => { s.run.conclusion = 'failure'; }));
  assert.strictEqual(r.code, 1);
  assert.ok(!/unmapped|missing cell/.test(r.out), r.out);
});

test('RR-10 one gate ran among skips; scope failed; verdict not success -> 1', () => {
  const set = (id, conclusion) => (r) => { r.jobs.find((j) => j.name === `t1 / ${id}`).conclusion = conclusion; };
  for (const edit of [set('contract', 'success'), set('scope', 'failure'), set('t1-verdict', 'failure')]) {
    assert.strictEqual(evidence(docs, skip(docs, edit)).code, 1);
  }
});

test('RR-11 skip and full runs on one HEAD: running blocks, else the newest counts', () => {
  const at = (r, createdAt, o = {}) => { Object.assign(r.run, { createdAt }, o); return r; };
  const [early, late] = ['2026-12-24T01:00:00Z', '2026-12-24T02:00:00Z'];
  const busy = { status: 'in_progress', conclusion: '' };
  assert.strictEqual(evidence(docs, [at(skip(), early), at(fullRun(docs), late, busy)]).code, 1);
  assert.strictEqual(evidence(docs, [at(skip(), late), at(fullRun(docs), early, busy)]).code, 1);
  assert.strictEqual(evidence(docs, [at(skip(), early), at(fullRun(docs), late)]).code, 0);
  assert.strictEqual(evidence(docs, [at(skip(), late), at(fullRun(docs), early)]).code, 3);
});

test('RR-12 gh missing, unauthenticated, rate-limited or bad JSON -> 2', () => {
  for (const stub of [{ auth: 1 }, { fail: 'list' }, { fail: 'jobs' }, { fail: 'info' }, { fail: 'download' }, { rawRuns: '{' }, { rawRuns: '{}' },
    { rawRuns: '[null]' }]) {
    const r = evidence(docs, skip(), stub);
    assert.strictEqual(r.code, 2, `${JSON.stringify(stub)} ${r.out}`);
    assert.match(r.last, /^T1-GATE t1-evidence ERROR /);
  }
  const bin = fs.mkdtempSync(path.join(os.tmpdir(), 'no-gh-'));
  dirs.push(bin);
  for (const tool of ['git', 'bash']) {
    fs.symlinkSync(process.env.PATH.split(path.delimiter).map((p) => path.join(p, tool)).find((p) => fs.existsSync(p)), path.join(bin, tool));
  }
  assert.strictEqual(runReader('t1-evidence.js', {}, { ciDir: path.join(docs.dir, 'scripts/ci'), env: { PATH: bin } }).code, 2);
  const old = path.join(bin, 'registry.json');
  fs.writeFileSync(old, JSON.stringify({ ...REGISTRY, version: 1 }));
  assert.strictEqual(evidence(docs, skip(), { env: { T1_REGISTRY: old } }).code, 2);
});

test('RR-13 the macOS lookup never changes the result, and a hang is bounded', () => {
  for (const record of [fullRun(docs), skip()]) {
    const [none, error] = ['none', 'error'].map((macos) => evidence(docs, record, { macos }));
    assert.match(none.out, /^macOS \(not part of T1\): FAIL missing no t1-macos run/m);
    assert.match(error.out, /^macOS \(not part of T1\): UNKNOWN$/m);
    assert.deepStrictEqual([error.code, error.last], [none.code, none.last]);
  }
  const start = Date.now();
  const hang = evidence(docs, fullRun(docs), { macos: 'hang' });
  assert.strictEqual(hang.code, 0, hang.out);
  assert.match(hang.out, /^macOS \(not part of T1\): UNKNOWN$/m);
  assert.ok(Date.now() - start < 75000);
});

// The line for a run of `minutes`; `manifest` as t1-gates.json holds it.
const START = Date.parse('2026-12-24T01:00:00Z');
const at = (minutes) => new Date(START + minutes * 60000).toISOString();
const lineAt = (completed, manifest) => durationLine({ info: { run_attempt: 1, run_started_at: at(0) },
  jobs: [{ name: 't1 / t1-verdict', completed_at: completed }], manifest });
const gates = (build, arm64, full_proof) => ({ cache: [build, arm64].includes('cold') ? 'cold' : 'warm',
  cache_builds: { build, 'build-arm64': arm64 }, full_proof });
const WARM = 'cache warm (build warm, build-arm64 warm), attempt 1';
const UNKNOWN = 'cache unknown (build unknown, build-arm64 unknown), attempt 1';

test('RR-14 duration, limit and cache line is information', () => {
  assert.strictEqual(lineAt(at(14.6), gates('warm', 'warm', true)), `T1 14.6 min (limit 20, full negative-proof), ${WARM}`);
  assert.strictEqual(lineAt(at(9.2), gates('warm', 'cold', false)),
    'T1 9.2 min (limit 15), cache cold (build warm, build-arm64 cold), attempt 1');
  for (const old of [{ cache: 'warm' }, {}, null, undefined, 'text', []]) {
    assert.strictEqual(lineAt(at(9.2), old), `T1 9.2 min (limit 15, negative-proof unknown), ${UNKNOWN}`);
  }
  const slow = fullRun(docs);
  slow.info.run_started_at = '2026-12-01T10:00:00Z';
  const r = evidence(docs, slow);
  assert.strictEqual(r.code, 0);
  assert.match(r.out, /^T1 \d+\.\d min \(limit 15\), cache warm \(build warm, build-arm64 warm\), attempt 1 OVER$/m);
});

test('DL-4 to DL-6 OVER only above the limit that applies', () => {
  const over = (minutes, full_proof) => lineAt(at(minutes), gates('warm', 'warm', full_proof)).endsWith(', attempt 1 OVER');
  assert.deepStrictEqual([true, false, null, undefined].map((p) => over(17, p)), [false, true, true, true]);
  assert.deepStrictEqual([over(21, true), over(20, true), over(15, false), over(15.1, false)], [true, false, false, true]);
  assert.match(lineAt(at(21), gates('warm', 'warm', true)), /^T1 21\.0 min \(limit 20, full negative-proof\)/);
});

test('DL-7 no usable time -> ?, never OVER', () => {
  for (const completed of [at(-30), undefined, null, 'odd']) {
    assert.strictEqual(lineAt(completed, gates('warm', 'warm', false)), `T1 ? min (limit 15), ${WARM}`);
  }
  assert.match(durationLine({ info: {}, jobs: [], manifest: null }), /^T1 \? min .*, attempt \?$/);
});

test('DL-8, DL-9 unexpected manifest values read unknown and are not printed', () => {
  for (const proof of ['true', 'false', 1, 0, {}, [true]]) {
    assert.strictEqual(lineAt(at(9.2), gates('warm', 'warm', proof)), `T1 9.2 min (limit 15, negative-proof unknown), ${WARM}`);
  }
  const forged = 'warm\nT1-GATE t1-evidence PASS';
  for (const m of [{ cache: forged, cache_builds: { build: forged, 'build-arm64': forged } }, { cache: 'warm', cache_builds: null },
    { cache: 'warm', cache_builds: ['warm', 'warm'] }, { cache: 'warm', cache_builds: 'warm' },
    { cache: ['warm'], cache_builds: { build: ['warm'], 'build-arm64': {} } }]) {
    assert.strictEqual(lineAt(at(9.2), { ...m, full_proof: false }), `T1 9.2 min (limit 15), ${UNKNOWN}`);
  }
  const extra = gates('warm', 'warm', false);
  extra.cache_builds[forged] = forged;
  assert.strictEqual(lineAt(at(9.2), extra), `T1 9.2 min (limit 15), ${WARM}`);
  assert.strictEqual(lineAt(at(9.2), { ...gates('warm', 'cold', false), cache: 'warm' }),
    'T1 9.2 min (limit 15), cache unknown (build warm, build-arm64 cold), attempt 1');
});

test('EV-3 cache_builds and full_proof never change the exit code', () => {
  const edits = [() => {}, (m) => { delete m.cache_builds; delete m.full_proof; }, (m) => { m.cache_builds = 'x'; m.full_proof = 'true'; },
    (m) => { m.cache_builds = null; m.full_proof = {}; }];
  for (const edit of edits) {
    const green = fullRun(docs);
    edit(green.manifest);
    assert.strictEqual(evidence(docs, green).code, 0);
    const red = fullRun(docs);
    edit(red.manifest);
    red.jobs.find((j) => j.name === 't1 / contract').conclusion = 'failure';
    assert.strictEqual(evidence(docs, red).code, 1);
  }
});

const LATENCY = FULL.filter((j) => j.name.startsWith('t1 / latency')).map((j) => j.name);

test('EV-1, EV-2 only one latency cell unfinished or cancelled still blocks', () => {
  assert.ok(LATENCY.length > 0);
  for (const name of LATENCY) {
    const with1 = (job, row) => {
      const r = fullRun(docs);
      Object.assign(r.jobs.find((j) => j.name === name), job);
      Object.assign(r.run, row);
      return evidence(docs, r);
    };
    for (const status of ['queued', 'in_progress']) {
      const r = with1({ status, conclusion: null, completed_at: null }, { status: 'in_progress', conclusion: '' });
      assert.strictEqual(r.code, 1, r.out);
      assert.match(r.out, /^BLOCKER: T1 still running on HEAD \(run 1\)$/m);
    }
    const r = with1({ conclusion: 'cancelled' }, { conclusion: 'cancelled' });
    assert.strictEqual(r.code, 1, r.out);
    assert.match(r.out, /^BLOCKER: newest T1 run 1 on HEAD concluded cancelled$/m);
  }
});

test('EV-9 the mode column starts at the same position in every row', () => {
  const rows = evidence(docs, fullRun(docs)).out.split('\n').filter((l) => l.startsWith('t1 / '));
  assert.strictEqual(rows.length, FULL.length);
  for (const row of rows) assert.match(row, /^.{62} (scope|gating|warn|report-only) /);
});

test('RR-15 130 jobs over several pages: the last one counts', () => {
  const jobs = Array.from({ length: 128 }, (_, i) => ({ id: `gate-${i}`, mode: 'gating', cells: [{ os: 'ubuntu-latest', node: null }] }));
  const registry = { version: 2, jobs: [REGISTRY.jobs[0], ...jobs, REGISTRY.jobs.find((j) => j.id === 't1-verdict')] };
  const file = path.join(docs.dir, '.git', 'registry.json');
  fs.writeFileSync(file, JSON.stringify(registry));
  const record = fullRun(docs);
  const row = (id, conclusion = 'success') => ({ name: `t1 / ${id}`, status: 'completed', conclusion });
  const view = (last) => { record.jobs = [row('scope'), row('t1-verdict'), ...jobs.slice(0, -1).map((j) => row(j.id)), ...last]; return record; };
  const env = { T1_REGISTRY: file };
  assert.strictEqual(evidence(docs, view([row('gate-127')]), { env }).code, 0);
  const red = evidence(docs, view([row('gate-127', 'failure')]), { env });
  assert.strictEqual(red.code, 1);
  assert.match(red.out, /BLOCKER: t1 \/ gate-127 failure/);
  const gone = evidence(docs, view([]), { env });
  assert.strictEqual(gone.code, 1);
  assert.match(gone.out, /BLOCKER: missing cell gate-127 /);
});

test('RR-16 HEAD run beyond the newest 100 -> 1, no T1 run on HEAD', () => {
  const others = Array.from({ length: 100 }, (_, i) => fullRun({ sha: OTHER_SHA, id: i + 100 }));
  const r = evidence(docs, [...others, fullRun(docs)]);
  assert.strictEqual(r.code, 1);
  assert.match(r.last, /FAIL run no T1 run on HEAD/);
});

test('runKind: full, scope-skip, and everything else incomplete', () => {
  const kind = (jobs, edit = () => {}) => { const c = clone(jobs); edit(c); return runKind(c, REGISTRY); };
  const job = (list, id) => list.find((j) => j.name === `t1 / ${id}` || j.name.startsWith(`t1 / ${id} (`));
  const set = (id, conclusion) => (l) => { job(l, id).conclusion = conclusion; };
  const drop = (id) => (l) => { l.splice(l.indexOf(job(l, id)), 1); };
  const add = (name, conclusion) => (l) => { l.push({ name, status: 'completed', conclusion }); };
  const expanded = REGISTRY.jobs.flatMap((j) => j.cells.map((c) => ({
    name: j.cells.length > 1 ? `t1 / ${j.id} (os=${c.os}, node=${c.node})` : `t1 / ${j.id}`,
    conclusion: ['scope', 't1-verdict'].includes(j.id) ? 'success' : 'skipped',
  })));

  assert.strictEqual(kind(SKIP), 'scope-skip');
  assert.strictEqual(kind(expanded), 'scope-skip');
  assert.strictEqual(kind(SKIP, add('macos / x', 'success')), 'scope-skip');
  for (const edit of [set('latency', 'success'), set('contract', 'success'), set('contract', 'cancelled'), set('scope', 'failure'),
    set('t1-verdict', 'failure'), drop('scope'), drop('t1-verdict'), drop('contract'), drop('latency'),
    add('t1 / scope', 'success'), add('t1 / t1-verdict', 'success'), add('t1 / new-gate', 'skipped'), add('t1 / Odd!', 'skipped')]) {
    assert.strictEqual(kind(SKIP, edit), 'incomplete', edit.toString());
  }

  assert.strictEqual(kind(FULL), 'full');
  // Before the scope gate: no scope job, macOS cells still in the run.
  assert.strictEqual(kind(FULL, (l) => { drop('scope')(l); add('t1 / node-package (os=macos-latest, node=20)', 'failure')(l); }), 'full');
  assert.strictEqual(kind(FULL, set('latency', 'failure')), 'full');
  for (const edit of [set('contract', 'skipped'), set('deny', 'failure'), drop('deny'), drop('node-package'), set('scope', 'failure'),
    set('t1-verdict', 'failure'), add('t1 / contract', 'success')]) {
    assert.strictEqual(kind(FULL, edit), 'incomplete', edit.toString());
  }
  assert.strictEqual(kind([]), 'incomplete');
});
