'use strict';
// Selftest for negative-proof-scope.sh (C8, ADR-011 #6021). Cases NP-S1..NP-S11
// from test-plan/negative-proof.md, run against a fixture git repo built in tmp.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');

const CI = path.join(__dirname, '..');
const SCRIPT = path.join(CI, 'negative-proof-scope.sh');
const PATHS = path.join(CI, 'negative-proof-paths.txt');

const GIT_ENV = {
  GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t',
  GIT_CONFIG_NOSYSTEM: '1', GIT_CONFIG_GLOBAL: '/dev/null',
};

function git(dir, ...args) {
  const r = spawnSync('git', args, { cwd: dir, encoding: 'utf8', env: { ...process.env, ...GIT_ENV } });
  if (r.status !== 0) throw new Error(`git ${args.join(' ')}: ${r.stderr}`);
  return r.stdout.trim();
}

function write(dir, rel, body) {
  const p = path.join(dir, rel);
  fs.mkdirSync(path.dirname(p), { recursive: true });
  fs.writeFileSync(p, body);
}

// Fixture: main has the paths file + one machinery file; HEAD is a feature branch.
// origin/main is a ref pointing at the main commit (no remote needed).
function fixture({ withOrigin = true } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'np-scope-'));
  git(dir, 'init', '-q', '-b', 'main');
  write(dir, 'scripts/ci/negative-proof-paths.txt', fs.readFileSync(PATHS, 'utf8'));
  write(dir, 'scripts/ci/a.sh', 'echo a\n');
  write(dir, 'README.md', 'r\n');
  git(dir, 'add', '-A');
  git(dir, 'commit', '-q', '-m', 'base');
  if (withOrigin) git(dir, 'update-ref', 'refs/remotes/origin/main', 'HEAD');
  git(dir, 'checkout', '-q', '-b', 'feature');
  return dir;
}

function commit(dir, msg = 'c') {
  git(dir, 'add', '-A');
  git(dir, 'commit', '-q', '--allow-empty', '-m', msg);
}

function run(dir, env = {}) {
  const clean = { ...process.env };
  for (const k of ['NP_EVENT', 'NP_REF', 'NP_BEFORE', 'GITHUB_OUTPUT']) delete clean[k];
  const r = spawnSync('bash', [SCRIPT], { cwd: dir, encoding: 'utf8', env: { ...clean, ...GIT_ENV, ...env } });
  assert.strictEqual(r.status, 0, `scope must never exit non-zero: ${r.stdout}${r.stderr}`);
  const m = r.stdout.match(/^run=(true|false)$/m);
  assert.ok(m, `no run= line: ${r.stdout}`);
  return { run: m[1], out: r.stdout };
}

function cleanup(dir) { fs.rmSync(dir, { recursive: true, force: true }); }

test('NP-S1 unrelated change -> run=false, base logged, no-op marker', () => {
  const d = fixture();
  try {
    write(d, 'README.md', 'changed\n');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'false');
    assert.match(r.out, /^base: [0-9a-f]{40}$/m);
    assert.match(r.out, /^T1-GATE negative-proof PASS no-op \(base=[0-9a-f]{40}, 0 machinery paths\)$/m);
  } finally { cleanup(d); }
});

test('NP-S2 scripts/ci change -> run=true, path logged', () => {
  const d = fixture();
  try {
    write(d, 'scripts/ci/infra-smoke.sh', 'x\n');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /^ {2}path: scripts\/ci\/infra-smoke\.sh$/m);
    assert.match(r.out, /^T1-GATE negative-proof-scope PASS run=true$/m);
  } finally { cleanup(d); }
});

const FAMILIES = [
  '.github/x', 'justfile', 'product/test/infra-001/suites/x.py', 'packages/unimatrix/lib/a.js',
  'packages/unimatrix/bin/b.js', 'packages/unimatrix/test/helpers/c.js', 'packages/unimatrix/package.json',
];
for (const f of FAMILIES) {
  test(`NP-S3 glob family ${f} -> run=true`, () => {
    const d = fixture();
    try {
      write(d, f, 'x\n');
      commit(d);
      assert.strictEqual(run(d).run, 'true');
    } finally { cleanup(d); }
  });
}

test('NP-S4 rename machinery file out of scope -> run=true (--no-renames)', () => {
  const d = fixture();
  try {
    fs.mkdirSync(path.join(d, 'docs'));
    git(d, 'mv', 'scripts/ci/a.sh', 'docs/a.sh');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /path: scripts\/ci\/a\.sh/);
  } finally { cleanup(d); }
});

test('NP-S5 no origin/main -> run=true fail-safe with reason', () => {
  const d = fixture({ withOrigin: false });
  try {
    write(d, 'README.md', 'changed\n');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /^reason: origin\/main unavailable/m);
    assert.match(r.out, /fail-safe/);
  } finally { cleanup(d); }
});

test('NP-S5b no merge-base (unrelated history) -> run=true', () => {
  const d = fixture();
  try {
    git(d, 'checkout', '-q', '--orphan', 'orphan');
    write(d, 'README.md', 'o\n');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /reason: no merge-base/);
  } finally { cleanup(d); }
});

test('NP-S6 main push with zero before sha -> run=true', () => {
  const d = fixture();
  try {
    write(d, 'README.md', 'changed\n');
    commit(d);
    const r = run(d, { NP_EVENT: 'push', NP_REF: 'refs/heads/main', NP_BEFORE: '0'.repeat(40) });
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /reason: no before sha/);
  } finally { cleanup(d); }
});

test('NP-S6b main push with valid before sha diffs against before', () => {
  const d = fixture();
  try {
    const before = git(d, 'rev-parse', 'HEAD');
    write(d, 'README.md', 'changed\n');
    commit(d);
    const r = run(d, { NP_EVENT: 'push', NP_REF: 'refs/heads/main', NP_BEFORE: before });
    assert.strictEqual(r.run, 'false');
    assert.ok(r.out.includes(`base: ${before}`));
  } finally { cleanup(d); }
});

test('NP-S7 paths file unreadable -> run=true', () => {
  const d = fixture();
  try {
    fs.rmSync(path.join(d, 'scripts/ci/negative-proof-paths.txt'));
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.match(r.out, /reason: path file unreadable/);
  } finally { cleanup(d); }
});

test('NP-S8 changed file named ::error::x is logged inert', () => {
  const d = fixture();
  try {
    write(d, 'scripts/ci/::error::x', 'x\n');
    commit(d);
    const r = run(d);
    assert.strictEqual(r.run, 'true');
    assert.ok(r.out.includes('  path: scripts/ci/:​:error:​:x'), r.out);
    assert.ok(!/::error::/.test(r.out), 'raw workflow command leaked');
  } finally { cleanup(d); }
});

test('NP-S9 GITHUB_OUTPUT receives run=', () => {
  const d = fixture();
  try {
    const out = path.join(d, '..', `${path.basename(d)}.ghout`);
    write(d, 'justfile', 'x\n');
    commit(d);
    run(d, { GITHUB_OUTPUT: out });
    assert.strictEqual(fs.readFileSync(out, 'utf8'), 'run=true\n');
    fs.rmSync(out);
    write(d, 'README.md', 'y\n');
    git(d, 'checkout', '-q', '-b', 'f2', 'origin/main');
    write(d, 'README.md', 'y\n');
    commit(d);
    run(d, { GITHUB_OUTPUT: out });
    assert.strictEqual(fs.readFileSync(out, 'utf8'), 'run=false\n');
    fs.rmSync(out);
  } finally { cleanup(d); }
});

test('NP-S10 empty commit -> run=false', () => {
  const d = fixture();
  try {
    commit(d, 'empty');
    assert.strictEqual(run(d).run, 'false');
  } finally { cleanup(d); }
});

test('NP-S11 packages/unimatrix/test outside helpers -> run=false (glob boundary)', () => {
  const d = fixture();
  try {
    write(d, 'packages/unimatrix/test/other.test.js', 'x\n');
    commit(d);
    assert.strictEqual(run(d).run, 'false');
  } finally { cleanup(d); }
});

test('REPO paths file is exactly the FR-48 glob list', () => {
  const lines = fs.readFileSync(PATHS, 'utf8').split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('#'));
  assert.deepStrictEqual(lines, [
    '.github/**', 'justfile', 'scripts/ci/**', 'product/test/infra-001/**', 'packages/unimatrix/lib/**',
    'packages/unimatrix/bin/**', 'packages/unimatrix/test/helpers/**', 'packages/unimatrix/package.json',
  ]);
});

test('REGRESSION negative-proof.sh never roots init-temp-home dirs at RUNNER_TEMP (NFR-05)', () => {
  const src = fs.readFileSync(path.join(CI, 'negative-proof.sh'), 'utf8');
  const code = src.split('\n').filter((l) => !l.trim().startsWith('#')).join('\n');
  assert.ok(!/RUNNER_TEMP/.test(code), 'RUNNER_TEMP used in negative-proof.sh');
  assert.match(code, /mktemp -d "\$\{TMPDIR:-\/tmp\}\/np\.XXXXXX"/);
});
