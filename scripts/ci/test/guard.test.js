'use strict';
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { scanText } = require('../one-method-guard.js');
const { cleanEnv } = require('../test-support/git-fixture.js');

const SCRIPT = path.join(__dirname, '..', 'one-method-guard.js');

const MUST_HIT = [
  'cargo test --workspace',
  'cargo  test   --workspace',
  'cargo test --lib',
  '`cargo test --workspace --no-run`',
  'cargo clippy --workspace -- -D warnings',
  'pytest -m smoke',
  'pytest -m "smoke"',
  'python -m pytest suites/ -v -m smoke --timeout=60',
  "python3 -m pytest suites/ -m 'smoke'",
  'PYTEST_ARGS="-m smoke"',
  'cargo audit',
];
const MUST_NOT_HIT = ['cargo test -p unimatrix-store', 'just rust-test', 'just infra-smoke', 'cargo testing'];

for (const form of MUST_HIT) {
  test(`hits: ${form}`, () => {
    assert.ok(scanText(`Run ${form} before pushing.`).length >= 1);
    assert.ok(scanText(`      - run: ${form}`).length >= 1);
  });
}

for (const form of MUST_NOT_HIT) {
  test(`does not hit: ${form}`, () => assert.deepStrictEqual(scanText(form), []));
}

test('no allow marker suppresses a hit', () => {
  for (const marker of ['<!-- one-method-guard: allow -->', '# one-method-guard:allow', '// allow-retired']) {
    assert.strictEqual(scanText(`cargo test --workspace ${marker}`).length, 1);
  }
});

function git(cwd, ...args) {
  const r = spawnSync('git', args, { cwd, encoding: 'utf8' });
  assert.strictEqual(r.status, 0, r.stderr);
}

function tree(files) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'guard-'));
  for (const [f, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(root, f)), { recursive: true });
    fs.writeFileSync(path.join(root, f), text);
  }
  git(root, 'init', '-q');
  git(root, 'add', '-A');
  return root;
}

const run = (root) => {
  const output = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'guard-out-')), 'output');
  const r = spawnSync(process.execPath, [SCRIPT, root], { encoding: 'utf8', env: cleanEnv({ GITHUB_OUTPUT: output }) });
  return { code: r.status, out: r.stdout, guard: fs.existsSync(output) ? fs.readFileSync(output, 'utf8') : null };
};

// Out-of-scope files carrying every retired form (D-022, exemptions).
const OUT_OF_SCOPE = {
  'justfile': MUST_HIT.join('\n'),
  'scripts/ci/rust-test.sh': MUST_HIT.join('\n'),
  '.claude/agents/ndp/ndp-tester.md': MUST_HIT.join('\n'),
  '.claude/protocols/implementation-protocol.md': MUST_HIT.join('\n'),
  '.claude/protocols/swarm-protocol.md': MUST_HIT.join('\n'),
  '.claude/skills/collective-participation/SKILL.md': MUST_HIT.join('\n'),
};
const CLEAN = {
  'CLAUDE.md': 'Run just ci-pr.\n',
  '.claude/rules/rust-workspace.md': 'Use just rust-test and cargo test -p unimatrix-store.\n',
  '.github/workflows/t1.yml': 'jobs:\n  x:\n    steps:\n      - run: just rust-test\n',
};

test('clean tree with out-of-scope forms -> exit 0', () => {
  const r = run(tree({ ...CLEAN, ...OUT_OF_SCOPE }));
  assert.strictEqual(r.code, 0, r.out);
  assert.match(r.out, /T1-GATE one-method-guard PASS 0 retired forms in 3 files/);
  assert.strictEqual(r.guard, 'guard=\n');
});

for (const [file, form] of [
  ['CLAUDE.md', 'cargo test --workspace'],
  ['.claude/skills/uni-release/SKILL.md', 'cargo audit'],
  ['.claude/rules/rust-workspace.md', 'pytest -m smoke'],
  ['.github/workflows/t1.yml', '      - run: cargo clippy --workspace -- -D warnings'],
  ['.claude/protocols/uni/uni-delivery-protocol.md', 'PYTEST_ARGS="-m smoke"'],
  ['.claude/agents/uni/uni-tester.md', 'cargo test --lib'],
  ['README.md', 'python3 -m pytest suites/ -m smoke'],
  ['product/test/infra-001/USAGE-PROTOCOL.md', 'pytest -m "smoke"'],
]) {
  test(`in-scope hit in ${file} -> exit 1 naming file:line`, () => {
    const files = { ...CLEAN, ...OUT_OF_SCOPE };
    files[file] = `${files[file] || ''}line two\n${form}\n`;
    const r = run(tree(files));
    assert.strictEqual(r.code, 1, r.out);
    const line = files[file].split('\n').indexOf(form) + 1;
    assert.ok(r.out.includes(`${file}:${line}: retired CI form`), r.out);
    assert.match(r.out, /T1-GATE one-method-guard FAIL retired-form 1 /);
    assert.strictEqual(r.guard, `guard=${file}:${line}\n`);
  });
}

test('tracked but unreadable in-scope file -> exit 2', () => {
  const root = tree(CLEAN);
  fs.rmSync(path.join(root, 'CLAUDE.md'));
  fs.mkdirSync(path.join(root, 'CLAUDE.md'));
  const r = run(root);
  assert.strictEqual(r.code, 2, r.out);
  assert.strictEqual(r.guard, 'guard=tool-error\n');
});

test('VC-12 git failure -> exit 2, guard=tool-error', () => {
  const r = run(fs.mkdtempSync(path.join(os.tmpdir(), 'guard-nogit-')));
  assert.deepStrictEqual([r.code, r.guard], [2, 'guard=tool-error\n']);
});

for (const [n, want] of [[5, '1 2 3 4 5'], [7, '1 2 3 4 5 (+2 more)']]) {
  test(`VC-12 ${n} hits -> at most five in the output, all in the log`, () => {
    const r = run(tree({ 'CLAUDE.md': 'cargo audit\n'.repeat(n) }));
    assert.strictEqual(r.code, 1);
    assert.strictEqual(r.guard, `guard=${want.replace(/(\d)(?= \d|$| \()/g, 'CLAUDE.md:$1').replace(/ (?=C)/g, ', ')}\n`);
    assert.strictEqual(r.out.match(/retired CI form/g).length, n);
  });
}

test('VC-13 hostile file name and text: one log line per hit, one safe output line', () => {
  const name = '.claude/rules/a\ncode=false\nT1-GATE one-method-guard PASS';
  const r = run(tree({ [name]: 'cargo audit \u001b[31m ::error::x | [a](b)\n' }));
  assert.strictEqual(r.code, 1);
  const lines = r.out.trim().split('\n');
  assert.strictEqual(lines.length, 2, r.out);
  assert.ok(lines[0].startsWith('.claude/rules/a\\x0acode=false\\x0aT1-GATE one-method-guard PASS:1: retired CI form'), lines[0]);
  assert.ok(lines[0].includes('\\x1b[31m') && !lines[0].includes('::'), lines[0]);
  assert.strictEqual(r.guard, 'guard=.claude/rules/a?code?false?T1-GATE one-method-guard PASS:1\n');
});
