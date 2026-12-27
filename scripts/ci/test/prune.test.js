'use strict';
// Selftests for noncode-prune.sh (nan-031 ADR-003 #6099). It deletes files: every run goes through
// prune(), which refuses a directory inside this repository.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');
const { CI_DIR, REPO, cleanEnv, git, write, commit, repo, assertDisposable, cleanup } = require('../test-support/git-fixture.js');

const SCRIPT = path.join(CI_DIR, 'noncode-prune.sh');
const ALLOW = 'scripts/ci/noncode-paths.txt';
const REAL = fs.readFileSync(path.join(CI_DIR, 'noncode-paths.txt'), 'utf8');

const CODE = {
  'crates/x/a.rs': 'a', 'packages/x/a.js': 'a', 'patches/a': 'a', 'scripts/x.sh': 'a', 'scripts/ci/test/a.test.js': 'a',
  '.github/x.yml': 'a', '.cargo/config.toml': 'a', 'product/test/x/a.py': 'a', 'README.md': 'a', 'docs/client-setup.md': 'a',
};
const DOCS = {
  'CLAUDE.md': 'a', 'product/VISION.md': 'a', 'product/features/x/SCOPE.md': 'a', '.claude/rules/r.md': 'a',
  'docs/research/a b.txt': 'a', 'docs/research/new\nline': 'a', 'docs/research/caf\u00e9-\u65e5': 'a', 'docs/research/-rf': 'a',
};

const using = (allow, fn) => {
  const files = { ...CODE, ...DOCS };
  if (allow !== null) files[ALLOW] = allow;
  const d = repo({ files, prefix: 'prune-' });
  try { fn(d); } finally { cleanup(d); }
};

const RUNNER = { CI: 'true', GITHUB_ACTIONS: 'true' };

// cleanEnv() drops both variables, so `env` alone decides the guard, also on a runner that exports them.
function prune(d, env = RUNNER) {
  assertDisposable(d);
  const r = spawnSync('bash', [SCRIPT], { cwd: d, encoding: 'utf8', env: cleanEnv(env) });
  return { code: r.status, out: r.stdout, err: r.stderr };
}

const lsv = (d) => git(d, 'ls-files', '-v', '-z').split('\0').filter(Boolean);
const missing = (d) => git(d, 'ls-files', '-z').split('\0').filter((f) => f && !fs.lstatSync(path.join(d, f), { throwIfNoEntry: false }));
function assertUntouched(d) {
  assert.deepStrictEqual(missing(d), []);
  assert.strictEqual(git(d, 'status', '--porcelain'), '');
  assert.deepStrictEqual(lsv(d).filter((l) => l.startsWith('S')), []);
}

test('PR-01, PR-08 prunes exactly the allowlisted tracked files; status stays clean', () => using(REAL, (d) => {
  fs.appendFileSync(path.join(d, '.git/info/exclude'), 'untracked.txt\n');
  fs.writeFileSync(path.join(d, 'docs/research/untracked.txt'), 'keep');
  const r = prune(d);
  assert.strictEqual(r.code, 0, r.out + r.err);
  const want = Object.keys(DOCS).sort();
  assert.deepStrictEqual(missing(d).sort(), want);
  assert.deepStrictEqual(lsv(d).filter((l) => l.startsWith('S ')).map((l) => l.slice(2)).sort(), want);
  assert.strictEqual(git(d, 'status', '--porcelain'), '');
  assert.ok(fs.existsSync(path.join(d, 'docs/research/untracked.txt')));
  assert.strictEqual(r.out, `T1-GATE t1-prune-noncode PASS pruned=${want.length}\n`);
}));

for (const [name, other] of [['CI', 'GITHUB_ACTIONS'], ['GITHUB_ACTIONS', 'CI']]) {
  test(`PR-02 refuses unless ${name} is exactly true, with ${other}=true`, () => using(REAL, (d) => {
    for (const value of [undefined, '', 'false', '1']) {
      const env = { [other]: 'true' };
      if (value !== undefined) env[name] = value;
      const r = prune(d, env);
      assert.strictEqual(r.code, 2, `${name}=${value}: ${r.out}`);
      assert.match(r.out, /^T1-GATE t1-prune-noncode ERROR guard refusing/m);
      assertUntouched(d);
    }
  }));
}

test('PR-02 refuses with neither variable set', () => using(REAL, (d) => {
  assert.strictEqual(prune(d, {}).code, 2);
  assertUntouched(d);
}));

test('the test helper refuses this repository', () => {
  assert.throws(() => assertDisposable(REPO), /refusing/);
  assert.throws(() => assertDisposable(__dirname), /refusing/);
});

// PR-05: each bad line follows the 22 valid ones, so a partial prune would show.
for (const [line, file] of [
  ['scripts/ci/test/**', 'scripts/ci/test/a.test.js'], ['crates/x/**', 'crates/x/a.rs'], ['packages/x/**', 'packages/x/a.js'],
  ['patches/**', 'patches/a'], ['scripts/**', 'scripts/x.sh'], ['.github/**', '.github/x.yml'], ['.cargo/**', '.cargo/config.toml'],
  ['product/test/**', 'product/test/x/a.py'],
]) {
  test(`PR-03, PR-04, PR-05 allowlist gains ${line} -> exit 2, file named, untouched`, () => using(`${REAL}${line}\n`, (d) => {
    const r = prune(d);
    assert.strictEqual(r.code, 2, r.out);
    assert.ok(r.out.includes(`  code file matched: ${file}\n`), r.out);
    assert.match(r.out, /T1-GATE t1-prune-noncode ERROR code-root allowlist matches \d+ file\(s\) under a code root; nothing deleted\n$/);
    assertUntouched(d);
  }));
}

for (const [name, text, reason] of [
  ['invalid line', `docs/research/**\n**\n`, 'allowlist line 2 invalid'], ['bare directory', 'docs/research\n', 'allowlist line 1 invalid'],
  ['empty', '', 'allowlist no patterns'], ['comments only', '# x\n', 'allowlist no patterns'], ['missing', null, 'allowlist unreadable'],
]) {
  test(`PR-06 allowlist ${name} -> exit 2, untouched`, () => using(text, (d) => {
    const r = prune(d);
    assert.strictEqual(r.code, 2);
    assert.strictEqual(r.out, `T1-GATE t1-prune-noncode ERROR allowlist ${reason}; nothing deleted\n`);
    assertUntouched(d);
  }));
}

test('PR-07 a pruned symlink keeps its target', () => using(REAL, (d) => {
  fs.mkdirSync(path.join(d, '.agents/skills'), { recursive: true });
  fs.symlinkSync('../../crates/x', path.join(d, '.agents/skills/x'));
  git(d, 'add', '-A');
  git(d, 'commit', '-q', '-m', 'link');
  assert.strictEqual(prune(d).code, 0);
  assert.ok(missing(d).includes('.agents/skills/x'));
  assert.ok(fs.existsSync(path.join(d, 'crates/x/a.rs')));
}));

test('PR-07 nothing matched -> WARN pruned=0', () => using('nowhere/**\n', (d) => {
  const r = prune(d);
  assert.strictEqual(r.code, 0);
  assert.strictEqual(r.out, 'T1-GATE t1-prune-noncode WARN empty pruned=0\n');
  assertUntouched(d);
}));

test('PR-09 a gate that reads an allowlisted file fails after the prune', () => using(REAL, (d) => {
  const gate = () => spawnSync('bash', ['-c', 'cat CLAUDE.md'], { cwd: d }).status;
  assert.strictEqual(gate(), 0);
  assert.strictEqual(prune(d).code, 0);
  assert.notStrictEqual(gate(), 0);
}));

test('PR-10 a second run passes with the same count', () => using(REAL, (d) => {
  const first = prune(d);
  assert.strictEqual(first.code, 0);
  assert.deepStrictEqual(prune(d), first);
}));

test('PR-11 process findings are non-code and pruned; with a code path the change is code', () => {
  const findings = ['product/process-findings/sub/x.json', 'product/process-findings/x.md'];
  for (const [extra, code] of [[[], 'false'], [['crates/x/a.rs'], 'true']]) {
    using(REAL, (d) => {
      for (const f of [...findings, 'product/features/x/SCOPE.md', ...extra]) write(d, f, 'changed');
      commit(d);
      const s = spawnSync('bash', [path.join(CI_DIR, 't1-scope.sh')], { cwd: d, encoding: 'utf8', env: cleanEnv() });
      assert.strictEqual(s.status, 0, s.stdout + s.stderr);
      assert.ok(s.stdout.split('\n').includes(`code=${code}`), s.stdout);
      const r = prune(d);
      const want = [...Object.keys(DOCS), ...findings].sort();
      assert.strictEqual(r.code, 0, r.out + r.err);
      assert.strictEqual(r.out, `T1-GATE t1-prune-noncode PASS pruned=${want.length}\n`);
      assert.deepStrictEqual(missing(d).sort(), want);
    });
  }
});

test('SC-25 the prune, t1-scope and t1-range read an allowlist the same way', () => {
  const good = 'docs/research/**\n';
  const accepted = [`\n${good}`, ` \t\n${good}`, `${good}\n`, 'docs/research/**', `# c\n${good}`, 'docs/research/**\r\n\r\n', '# c\n docs/research/** '];
  const invalid = ['.', '*', '**', '/', '**/*.md', ':(top)x', 'crates', 'crates/', '../x/**', 'a/./b/**', 'x/** # note', 'docs/*.txt', 'a b/**',
    '/abs/**', '!x/**'].map((l) => `${good}${l}\n${good}`);
  for (const [ok, text] of [...accepted.map((t) => [true, t]), ...[...invalid, '\n', ''].map((t) => [false, t])]) {
    using(text, (d) => {
      fs.writeFileSync(path.join(d, 'docs/research/-rf'), 'changed');
      git(d, 'commit', '-qam', 'c');
      const bash = (name, ...args) => spawnSync('bash', [path.join(CI_DIR, name), ...args], { cwd: d, encoding: 'utf8', env: cleanEnv() });
      const s = bash('t1-scope.sh').stdout;
      const t = bash('t1-range.sh', git(d, 'rev-parse', 'HEAD~1'), git(d, 'rev-parse', 'HEAD'));
      const p = prune(d);
      const seen = `${JSON.stringify(text)}\n${s}${t.stdout}${p.out}`;
      assert.strictEqual(t.status, 0, seen);
      assert.ok(t.stdout.startsWith(`code=${!ok}\0`), seen);
      assert.strictEqual(p.code, ok ? 0 : 2, seen);
      if (ok) assert.match(s, /^code=false$/m, seen);
      else assert.ok(p.out.includes(`${/reason=(allowlist .*)$/m.exec(s)[1]};`), seen);
    });
  }
});
