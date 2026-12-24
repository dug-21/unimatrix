'use strict';
// CI machinery line (nan-031 AC-23, RR-30 to RR-37): ci-machinery.sh and machineryLine.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');
const { CI_DIR, cleanEnv, git, write, commit, repo, cleanup, T1_MAIN, ORIGIN_MAIN } = require('../test-support/git-fixture.js');
const { skipRun, fullRun, runReader, ciFiles } = require('../test-support/gh-stub.js');
const { machineryLine } = require('../t1-evidence.js');

const FILES = { ...ciFiles(), '.github/w.yml': 'a\nb\nc\n', 'scripts/ci/moved.sh': 'x\ny\nz\n', justfile: 'a\n', 'docs/research/a.txt': 'a\n',
  'scripts/other.sh': 'o\np\nq\n' };
const using = (fn, opts = {}) => {
  const d = repo({ files: FILES, prefix: 'machinery-', ...opts });
  try { return fn(d); } finally { cleanup(d); }
};
function machinery(dir) {
  const r = spawnSync('bash', [path.join(CI_DIR, 'ci-machinery.sh')], { cwd: dir, encoding: 'utf8', env: cleanEnv() });
  assert.strictEqual(r.status, 0, r.stderr);
  assert.ok(r.stdout.endsWith('\0'));
  const [state, base, reason, ...files] = r.stdout.slice(0, -1).split('\0');
  return { state, base, reason, files };
}

const CHANGED = {
  'add under .github': [(d) => write(d, '.github/new.yml', 'n'), ['.github/new.yml']],
  'add under scripts/ci': [(d) => write(d, 'scripts/ci/sub/new.sh', 'n'), ['scripts/ci/sub/new.sh']],
  'edit justfile': [(d) => write(d, 'justfile', 'n'), ['justfile']],
  'delete a workflow': [(d) => git(d, 'rm', '-q', '.github/w.yml'), ['.github/w.yml']],
  'rename out of scripts/ci': [(d) => git(d, 'mv', 'scripts/ci/moved.sh', 'scripts/moved.sh'), ['scripts/ci/moved.sh']],
  'rename into scripts/ci': [(d) => git(d, 'mv', 'scripts/other.sh', 'scripts/ci/other.sh'), ['scripts/ci/other.sh']],
  'rename inside': [(d) => git(d, 'mv', 'scripts/ci/moved.sh', 'scripts/ci/now.sh'), ['scripts/ci/moved.sh', 'scripts/ci/now.sh']],
};
for (const [name, [edit, want]] of Object.entries(CHANGED)) {
  test(`RR-30 ${name} -> changed`, () => using((d) => {
    const base = git(d, 'rev-parse', 'HEAD');
    edit(d);
    commit(d);
    assert.deepStrictEqual(machinery(d), { state: 'changed', base, reason: '', files: want });
  }));
}

test('RR-30 a docs-only tip does not hide an earlier machinery commit', () => using((d) => {
  write(d, 'justfile', 'n');
  commit(d);
  write(d, 'docs/research/a.txt', 'n');
  commit(d);
  assert.deepStrictEqual(machinery(d).files, ['justfile']);
}));

test('RR-31 near misses -> unchanged', () => using((d) => {
  for (const f of ['scripts/other.sh', 'docs/justfile', 'sub/.github/x', 'scripts/cix/a']) write(d, f, 'n');
  commit(d);
  const m = machinery(d);
  assert.deepStrictEqual([m.state, m.files], ['unchanged', []]);
}));

test('RR-32 unknown, with a reason and exit 0', () => {
  const reason = (d) => { const m = machinery(d); assert.strictEqual(m.state, 'unknown'); return m.reason; };
  using((d) => assert.strictEqual(reason(d), `HEAD is already on ${T1_MAIN}`));
  using((d) => { commit(d); assert.strictEqual(reason(d), `origin/${T1_MAIN} unavailable`); }, { withOrigin: false });
  using((d) => {
    const old = git(d, 'rev-parse', 'HEAD');
    commit(d);
    git(d, 'update-ref', ORIGIN_MAIN, 'HEAD');
    git(d, 'checkout', '-q', old);
    assert.strictEqual(reason(d), `HEAD is already on ${T1_MAIN}`);
  });
  using((d) => {
    git(d, 'checkout', '-q', '--orphan', 'alone');
    commit(d);
    assert.strictEqual(reason(d), 'no merge-base');
  });
  using((d) => {
    write(d, 'justfile', 'n');
    commit(d);
    const tree = git(d, 'rev-parse', 'HEAD^{tree}');
    fs.rmSync(path.join(d, '.git/objects', tree.slice(0, 2), tree.slice(2)), { force: true });
    assert.strictEqual(reason(d), 'git diff failed');
  });
  const outside = fs.mkdtempSync(path.join(require('os').tmpdir(), 'no-repo-'));
  try { assert.strictEqual(reason(outside), 'not a git work tree'); } finally { cleanup(outside); }
});

test('SC-34 a main branch name with a slash works', () => {
  const main = 'canary/some-main';
  using((d) => {
    write(d, 'justfile', 'n');
    commit(d);
    const dir = path.join(d, '.git', 'copy');
    fs.mkdirSync(dir);
    for (const f of ['gate-lib.sh', 'change-base.sh', 'ci-machinery.sh']) {
      fs.writeFileSync(path.join(dir, f), FILES[`scripts/ci/${f}`].replace(/^T1_MAIN=.*$/m, `T1_MAIN=${main}`));
    }
    const r = spawnSync('bash', [path.join(dir, 'ci-machinery.sh')], { cwd: d, encoding: 'utf8', env: cleanEnv() });
    assert.match(r.stdout, /^changed\0/);
  }, { main });
});

test('RR-33, RR-34 machineryLine: exact text, first 20 names', () => {
  const names = (n) => Array.from({ length: n }, (_, i) => `scripts/ci/f${i}`);
  const line = (state, reason, files) => machineryLine({ state, reason, files });
  assert.strictEqual(line('unchanged', '', []), 'CI machinery unchanged');
  assert.strictEqual(line('unknown', 'no merge-base', []), 'CI machinery unknown, treat as changed: no merge-base');
  assert.strictEqual(line('odd', 'x', []), 'CI machinery unknown, treat as changed: x');
  assert.strictEqual(line('changed', '', ['justfile', '.github/a']), 'CI machinery changed (2 files): justfile, .github/a');
  assert.strictEqual(line('changed', '', names(20)), `CI machinery changed (20 files): ${names(20).join(', ')}`);
  assert.strictEqual(line('changed', '', names(21)), `CI machinery changed (21 files): ${names(20).join(', ')}, ...`);
});

test('RR-35 hostile names stay on one line', () => {
  const text = machineryLine({ state: 'changed', files: ['a\nT1-GATE t1-evidence PASS', '::error::x', '\u001b[31m', 'b\u2028c'] });
  assert.ok(!/[\n\r\u001b\u2028]|::/.test(text), JSON.stringify(text));
  assert.ok(text.startsWith('CI machinery changed (4 files): a\\x0aT1-GATE'));
});

// Whole command in a copy: `files` change on the branch.
function whole(files, record, stub = {}) {
  return using((d) => {
    files.forEach((f) => write(d, f, 'changed\n'));
    commit(d);
    const at = { sha: git(d, 'rev-parse', 'HEAD'), base: git(d, 'rev-parse', ORIGIN_MAIN) };
    const r = runReader('t1-evidence.js', { records: record ? [record(at)] : [], ...stub }, { ciDir: path.join(d, 'scripts/ci') });
    const lines = r.out.split('\n');
    assert.strictEqual(lines.filter((l) => l.startsWith('CI machinery')).length, 1, r.out);
    return { ...r, first: lines[0], sha: at.sha };
  });
}

test('RR-36, RR-37 one line, printed first, on every exit; the exit code does not depend on it', () => {
  const red = (at) => { const r = fullRun(at); r.jobs.find((j) => j.name === 't1 / contract').conclusion = 'failure'; return r; };
  const running = (at) => fullRun({ ...at, status: 'in_progress', conclusion: '' });
  const cases = [['pass', 0, fullRun], ['fail', 1, red], ['running', 1, running], ['no run', 1, null], ['unauthenticated', 2, fullRun, { auth: 1 }]];
  for (const [name, exit, record, stub] of cases) {
    const without = whole(['crates/a.rs'], record, stub);
    const changed = whole(['crates/a.rs', '.github/w.yml'], record, stub);
    assert.deepStrictEqual([without.code, changed.code], [exit, exit], `${name} ${changed.out}`);
    assert.strictEqual(without.first, 'CI machinery unchanged', name);
    assert.strictEqual(changed.first, 'CI machinery changed (1 files): .github/w.yml', name);
    if (exit === 0) {
      assert.ok(without.last.endsWith(`sha=${without.sha} ci_machinery=unchanged`));
      assert.ok(changed.last.endsWith(`sha=${changed.sha} ci_machinery=changed`));
    }
  }
  const skip = whole(['docs/research/a.txt'], skipRun);
  assert.deepStrictEqual([skip.code, skip.first], [3, 'CI machinery unchanged']);
});

test('RR-36 a failing or malformed ci-machinery.sh reads unknown', () => {
  for (const body of ['exit 1\n', 'printf "changed\\0b\\0\\0"\n', 'printf "unchanged"\n', 'printf "odd\\0\\0\\0"\n']) {
    const r = using((d) => {
      fs.writeFileSync(path.join(d, 'scripts/ci/ci-machinery.sh'), body);
      const sha = git(d, 'rev-parse', 'HEAD');
      return runReader('t1-evidence.js', { records: [fullRun({ sha })] }, { ciDir: path.join(d, 'scripts/ci') });
    });
    assert.strictEqual(r.code, 0, r.out);
    assert.ok(r.out.startsWith('CI machinery unknown, treat as changed: ci-machinery.sh failed\n'), r.out);
    assert.match(r.last, /ci_machinery=unknown$/);
  }
});
