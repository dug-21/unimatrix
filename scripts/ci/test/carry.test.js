'use strict';
// nan-033 C2: `just t1-carry` end to end (CY-). Entry, result, failures and time limit. The source rules
// are in carry-rules.test.js, what the push itself decides in carry-push.test.js. Run records are synthetic; times are relative to now, because the lookup has
// no clock override.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { git, cleanup, T1_MAIN } = require('../test-support/git-fixture.js');
const { SELF, carryRepo } = require('../test-support/gh-stub.js');

const REGISTRY = require('../t1-registry.json');
const HOUR = 3600 * 1000;
const GATE = 't1 / rust-test';
const MAIN = `refs/heads/${T1_MAIN}`;

let w;
test.before(() => { w = carryRepo(); });
test.after(() => w && w.close());

const failedGate = (r) => {
  r.jobs.find((j) => j.name === GATE).conclusion = 'failure';
  return r;
};
const failedRun = (o, ago) => failedGate(w.run({ conclusion: 'failure', ...o }, ago));

// Runs fn(dir) with a directory of commands {name: script}. `real` in a script is the real command.
function withCommands(commands, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'carry-shim-'));
  try {
    for (const [name, body] of Object.entries(commands)) {
      const real = spawnSync('bash', ['-c', 'command -v "$1"', '_', name], { encoding: 'utf8' }).stdout.trim();
      fs.writeFileSync(path.join(dir, name), `#!/usr/bin/env bash\nreal='${real}'\nhere='${dir}'\n${body}\n`, { mode: 0o755 });
    }
    return fn(dir);
  } finally { cleanup(dir); }
}

// ---- entry ----

test('CY-01 a document commit on a full run: on a branch and as a push to the main branch', () => {
  assert.strictEqual(w.hit().summary, '');
  w.hit({ ref: MAIN });
});

test('CY-02 events and commits that are never looked up make no gh call', () => {
  for (const [env, reason] of [
    ...['workflow_dispatch', 'pull_request', 'schedule', ''].map((e) => [{ T1_EVENT: e }, /^event is not push$/]),
    ...['none', '', 'abc', w.base.toUpperCase(), `${w.base}0`, `${w.base}\n`].map((b) => [{ T1_BASE: b }, /^no base sha$/]),
    ...[w.source, '', undefined].map((s) => [{ GITHUB_SHA: s }, /^GITHUB_SHA is not HEAD$/]),
  ]) assert.deepStrictEqual(w.full({ env }, reason).calls, [], JSON.stringify(env));
});

test('CY-02 a run id or attempt that is no number: full run', () => {
  for (const name of ['GITHUB_RUN_ID', 'GITHUB_RUN_ATTEMPT']) {
    for (const value of ['', '0', '-1', '1e3', '01', '9'.repeat(17)]) {
      w.full({ env: { [name]: value } }, new RegExp(`^lookup error: env: ${name} is not a run number$`));
    }
  }
});

test('CY-03 no variable, commit text or branch name shortens a run that must be full', () => {
  // With the decoy the failed gate would not count, and the source would qualify.
  const decoy = path.join(w.tmp, 'registry.json');
  const lax = { ...REGISTRY, jobs: REGISTRY.jobs.map((j) => (j.id === 'rust-test' ? { ...j, mode: 'report-only' } : j)) };
  fs.writeFileSync(decoy, JSON.stringify(lax));
  const records = () => [failedGate(w.run())];
  const carry = JSON.stringify({ run_id: 5, attempt: 1, sha: w.source, decided_attempt: 1 });
  for (const env of [
    {}, { T1_REGISTRY: decoy }, { T1_OUT: w.tmp }, { carry }, { T1_CARRY: carry }, { T1_CARRY_RUN: '5' },
    { T1_CARRY_SHA: w.source }, { T1_BEFORE: w.source }, { GH_REPO: 'o/other' }, { GH_HOST: 'example.invalid' },
  ]) w.full({ records: records(), env }, /^no source among 1 run\(s\); newest: not a full run$/);
  const head = w.step(w.head, { 'docs/research/b.txt': 'x\n' }, '[carry] carried=true');
  w.full({ records: records(), head, ref: 'refs/heads/carried', self: w.self(head, { headBranch: 'carried' }) }, /not a full run$/);
});

test('CY-03 the repository of the clone is asked, whatever the environment names', () => {
  const env = { T1_REGISTRY: '/nonexistent', GH_REPO: 'o/other', GH_HOST: 'example.invalid' };
  const names = path.join(w.tmp, 'env');
  withCommands({ timeout: `env > '${names}'; exec "$real" "$@"` }, (dir) => w.hit({ env, path: dir }));
  assert.doesNotMatch(fs.readFileSync(names, 'utf8'), /^(T1_REGISTRY|GH_REPO|GH_HOST)=/m);
});

// ---- result ----

test('CY-17 the wrapper publishes nothing but one valid line after exit 0', () => {
  const line = JSON.stringify({ run_id: 5, attempt: 1, sha: w.source, decided_attempt: 1 });
  const script = (body) => ({ 't1-carry.js': `const line='${line}';const out=(t)=>require('fs').writeSync(1,t);\n${body}\n` });
  const wrong = /^lookup result has a wrong shape$/;
  const count = /^lookup gave no single-line result$/;
  w.hit({ files: script("out(line+'\\n')") });
  for (const [body, reason] of [
    ["out(line+'\\n');process.exit(1)", /^\{"run_id":5,/],
    ["out(line+'\\n');process.exit(7)", /^\{"run_id":5,/],
    ["out(line+'\\n'+line+'\\n')", count],
    ["out(line+'\\n\\n')", count],
    ['out(line)', count],
    ['', count],
    ["out(line+'\\nx')", wrong],
    ["out('{\"run_id\":5}\\n')", wrong],
    ["out(line.replace('}',',\"x\":1}')+'\\n')", wrong],
    ["out(line.replace('5','\"5\"')+'\\n')", wrong],
    ["out('x'.repeat(1<<20)+'\\n')", wrong],
    ["out('x'.repeat(1<<20)+'\\n');process.exit(1)", /^x{300}$/],
    ["out(line+'\\n');process.kill(process.pid,'SIGSEGV')", /^\{"run_id":5,/],
    ["process.kill(process.pid,'SIGSEGV')", /^lookup failed \(exit 139\)$/],
    ['process.exit(1)', /^lookup failed \(exit 1\)$/],
  ]) w.full({ files: script(body) }, reason);
});

test('CY-19 GITHUB_OUTPUT unset or not writable: exit 0, and nothing claims a shortened run', () => {
  w.full({ env: { GITHUB_OUTPUT: undefined } }, /^GITHUB_OUTPUT unset$/);
  const r = w.full({ env: { GITHUB_OUTPUT: w.tmp } }, /^cannot write GITHUB_OUTPUT$/);
  assert.doesNotMatch(r.log, /carried=true|^carry=/m);
});

test('CY-24 a summary that cannot be written changes nothing', () => {
  const records = [w.run({ sha: w.base })];
  for (const file of [w.tmp, undefined]) w.full({ records, env: { GITHUB_STEP_SUMMARY: file } }, /code differs$/);
});

test('CY-26 at most 20 refusals are printed', () => {
  const records = Array.from({ length: 25 }, (_, i) => w.run({ id: 100 + i, headRepo: 'fork/r' }));
  const r = w.full({ records }, /^no source among 25 run\(s\); newest: run is from another repository$/);
  assert.strictEqual(r.err.match(/^run \d+ attempt 1 /gm).length, 20);
  assert.match(r.err, /^\.\.\. and 5 more$/m);
});

test('CY-26 the search stops at a candidate that a run disqualifies', () => {
  const r = w.full({ records: [w.run({ id: 4 }, 3 * HOUR), w.run(), failedRun({ id: 6 }, HOUR)] }, /^no source among 3 /);
  assert.match(r.err, /^run 5 .*: run 6 failed on the same code$/m);
  assert.doesNotMatch(r.err, /^run 4 /m);
});

// ---- time limit: real processes ----

const LIMIT = 2;
const alive = (pid) => {
  try { process.kill(pid, 0); } catch (_) { return false; }
  // A killed process that nobody has reaped yet is gone too.
  const stat = `/proc/${pid}/stat`;
  return !fs.existsSync(stat) || !/^\d+ \(.*\) Z/.test(fs.readFileSync(stat, 'utf8'));
};
// The grandchild ignores TERM, keeps stdout and stderr, and ends by itself so that a missing limit is red.
const GRANDCHILD = 'bash -c \'trap "" TERM; echo $$ >> "$0"; for i in $(seq 40); do sleep 0.5; done\' "$here/pids" &\n'
  + 'echo $$ >> "$here/pids"; wait';

function timesOut(o, pidsOf) {
  let pids = [];
  try {
    const r = w.full({ ...o, env: { T1_CARRY_LIMIT_S: String(LIMIT) } }, /^lookup reached its time limit of 2 s$/);
    assert.ok(r.ms >= LIMIT * 1000 && r.ms <= (LIMIT + 5 + 3) * 1000, `${r.ms} ms`);
    pids = pidsOf(r);
    assert.ok(pids.length > 0, 'nothing hung');
    // The kernel ends a killed process shortly after kill returns.
    for (let i = 0; i < 20 && pids.some(alive); i++) spawnSync('sleep', ['0.05']);
    assert.deepStrictEqual(pids.filter(alive), []);
  } finally {
    for (const pid of pids.filter(alive)) process.kill(pid, 'SIGKILL');
  }
}

test('CY-14 a hanging gh: full run within the limit, and no process is left', () => {
  timesOut({ stub: { hang: 'rows' } }, (r) => r.pids);
});

const pidsIn = (dir) => () => fs.readFileSync(path.join(dir, 'pids'), 'utf8').trim().split('\n').map(Number);

test('CY-14 a hanging git fetch: full run within the limit, and no process is left', () => {
  withCommands({ git: `case " $* " in *" fetch "*) ${GRANDCHILD};; esac\nexec "$real" "$@"` }, (dir) => {
    timesOut({ path: dir, records: [w.run({ sha: 'e'.repeat(40) })] }, pidsIn(dir));
  });
});

test('CY-14 a child that keeps the result file and stderr of the lookup open', () => {
  withCommands({ hang: GRANDCHILD }, (dir) => {
    const files = { 't1-carry.js': "require('child_process').spawnSync('hang',[],{stdio:'inherit'});" };
    timesOut({ path: dir, files }, pidsIn(dir));
  });
});

test('CY-18 the limit can only be lowered, and KILL follows after 5 s', () => {
  withCommands({ timeout: 'echo "$1 $2" >> "$here/args"; exec "$real" "$@"' }, (dir) => {
    const limits = [[undefined, 120], ['0', 120], ['-1', 120], ['121', 120], ['1e2', 120], ['abc', 120], ['', 120], ['08', 120],
      ['60', 60], ['120', 120]];
    const files = { 't1-carry.js': 'process.exit(1)' };
    for (const [value] of limits) w.full({ path: dir, files, env: { T1_CARRY_LIMIT_S: value } }, /^lookup failed/);
    assert.deepStrictEqual(fs.readFileSync(path.join(dir, 'args'), 'utf8').trim().split('\n'), limits.map(([, s]) => `--kill-after=5 ${s}`));
  });
});

// ---- failures ----

test('CY-15 gh fails at any step: full run', () => {
  // The failed run makes the lookup read attempts; attempt 2 of this run makes it read its earlier jobs.
  const records = () => [w.run(), failedRun({ id: 6, sha: w.base }, HOUR)];
  w.hit({ records: records() });
  const sameCode = [w.run(), failedRun({ id: 6 }, HOUR)];
  for (const [fail, reason, list] of [
    ['rows', /^lookup error: gh: gh api .* failed: HTTP/],
    ['jobs', /^lookup error: gh: gh api .* failed: HTTP/],
    ['attempt', /^lookup error: gh: gh api .* failed: HTTP/, sameCode],
    ['download', /cannot download t1-gates of run 5: HTTP/, [w.run()]],
  ]) w.full({ records: list || records(), stub: { fail } }, reason);
  const self = w.self(w.head);
  self.info.run_attempt = 2;
  w.full({ self, stub: { fail: 'alljobs' } }, /^lookup error: gh: gh api .* failed: HTTP/);
  for (const status of [401, 403, 404, 429, 500]) {
    w.full({ stub: { fail: 'rows', failText: `gh: x (HTTP ${status})` } }, new RegExp(`HTTP ${status}`));
  }
});

test('CY-15 a missing command: full run', () => {
  const tools = ['bash', 'git', 'node', 'timeout', 'just', 'dirname', 'sed', 'mktemp', 'rm', 'wc', 'tr', 'cat'];
  for (const [gone, reason] of [['gh', /^lookup error: gh: .*ENOENT/], ['node', /^missing node$/], ['timeout', /^missing timeout$/],
    ['mktemp', /^mktemp failed$/]]) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'carry-path-'));
    try {
      for (const t of tools.filter((x) => x !== gone)) {
        const real = t === 'node' ? process.execPath : spawnSync('bash', ['-c', 'command -v "$1"', '_', t], { encoding: 'utf8' }).stdout.trim();
        fs.symlinkSync(real, path.join(dir, t));
      }
      w.full({ env: { PATH: dir } }, reason);
    } finally { cleanup(dir); }
  }
});

test('CY-16 unusable answers and a crash of the lookup: full run', () => {
  for (const [rawRows, reason] of [['not json', /unparsable/], ['', /unparsable/], ['[]', /not an object/], ['{}', /total_count/],
    ['{"total_count":1,"workflow_runs":{}}', /not a list/]]) w.full({ stub: { rawRows } }, reason);
  w.full({ files: { 't1-carry.js': "throw new Error('x');" } }, /^lookup failed \(exit 1\)$/);
  w.full({ files: { 't1-source.js': 'syntax error' } }, /^lookup failed \(exit 1\)$/);
});

test('CY-23 the number of requests does not grow with old failures', () => {
  const calls = (failures) => {
    const forks = Array.from({ length: 109 }, (_, i) => w.run({ id: 1000 + i, headRepo: 'fork/r' }, HOUR));
    const old = Array.from({ length: failures }, (_, i) => failedRun({ id: 2000 + i }, 24 * HOUR));
    return w.hit({ records: [w.run(), ...forks, ...old] }).calls.map((c) => c.join(' '));
  };
  const pages = (list) => list.filter((c) => /workflows\/t1\.yml\/runs/.test(c)).length;
  const [some, many] = [calls(40), calls(80)];
  assert.ok(some.length <= 6, some.join('\n'));
  assert.strictEqual(many.length - pages(many), some.length - pages(some));
});

test('CY-22 hostile text reaches no marker, command or annotation', () => {
  const evil = 'x\u001b[31m::error::y%0A T1-GATE t1-carry PASS carried=true';
  const lines = `a\nT1-GATE t1-carry PASS carried=true\n::error::${evil}`;
  const clean = (r) => {
    assert.doesNotMatch(r.log, /^::|::error::|\u001b/m);
    assert.doesNotMatch(JSON.stringify(r.calls), /upload-pack|1e99|7;id|::/);
  };
  clean(w.full({ stub: { fail: 'rows', failText: evil } }, /HTTP|failed/));
  const source = w.run({ headBranch: lines, url: lines });
  clean(w.hit({ records: [source] }));
  source.jobs.push({ ...source.jobs[0], name: `t1 / ${lines}` });
  clean(w.full({ records: [source] }, /job list has blockers$/));
  const record = (change) => {
    const r = w.run();
    Object.assign(r.manifest, change);
    return [r];
  };
  for (const change of [{ sha: '--upload-pack=x' }, { run_id: lines }, { outcome: lines }]) clean(w.full({ records: record(change) }, /does not agree/));
  clean(w.full({ records: [w.run({ sha: '--upload-pack=x' })] }, /malformed run row$/));
  for (const id of [-1, 1e99, '7;id']) clean(w.full({ records: [w.run({ id })] }, /malformed run row$/));
  // A changed file with a hostile name, printed as a cache-key input.
  const head = w.step(w.head, { [`${lines.replace(/\//g, '_')}/Cargo.toml`]: 'x\n' });
  const r = w.full({ head, ref: MAIN }, /^1 cache-key input\(s\) changed$/);
  clean(r);
  assert.match(r.err, /^cache-key input: a\\x0aT1-GATE /m);
});

test('CY-29 the run that asks is not in the list (slow clock): full run', () => {
  const self = w.self(w.head, { createdAt: new Date(Date.now() + HOUR).toISOString() });
  w.full({ self }, new RegExp(`^lookup error: list: run ${SELF} is not in the run list$`));
});

test('the lookup leaves the clone as it was', () => {
  w.hit();
  assert.strictEqual(git(w.local, 'status', '--porcelain'), '');
});
