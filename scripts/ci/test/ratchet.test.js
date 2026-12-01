'use strict';
// C9 size ratchet: classifier (R-15), T1 warn/enforce, --feature-gate (AC-11b, R-32), baseline determinism.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { classifyAll, rawLines } = require('../size-ratchet/classify.js');

const SCRIPT = path.join(__dirname, '..', 'check-rust-file-size.js');
const BL = 'scripts/ci/rust-size-baseline.json';

const lines = (n) => 'x\n'.repeat(n);
const kindsOf = (files) => classifyAll(Object.keys(files).sort(), (p) => files[p]).kinds;
const baseline = (files = {}, raises = []) =>
  JSON.stringify({ version: 1, limits: { prod: 500, test: 1000 }, files, approved_raises: raises }, null, 2) + '\n';

function sh(cwd, ...args) {
  const r = spawnSync('git', args, { cwd, encoding: 'utf8' });
  if (r.status !== 0) throw new Error(`git ${args.join(' ')}: ${r.stderr}`);
  return r.stdout.trim();
}

function write(dir, files) {
  for (const [p, c] of Object.entries(files)) {
    const f = path.join(dir, p);
    if (c === null) { fs.rmSync(f, { force: true }); continue; }
    fs.mkdirSync(path.dirname(f), { recursive: true });
    fs.writeFileSync(f, c);
  }
}

// Fixture repo: `base` committed and pinned as origin/main; `head` (optional) committed on top.
function repo(base, head) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ratchet-'));
  sh(dir, 'init', '-q', '-b', 'feature');
  sh(dir, 'config', 'user.email', 't@t');
  sh(dir, 'config', 'user.name', 't');
  write(dir, base);
  sh(dir, 'add', '-A');
  sh(dir, 'commit', '-q', '-m', 'base');
  const sha = sh(dir, 'rev-parse', 'HEAD');
  sh(dir, 'update-ref', 'refs/remotes/origin/main', sha);
  if (head) commit(dir, head);
  return { dir, base: sha };
}

function commit(dir, files) {
  write(dir, files);
  sh(dir, 'add', '-A');
  sh(dir, 'commit', '-q', '--allow-empty', '-m', 'head');
}

function run(dir, ...args) {
  const env = { ...process.env };
  delete env.GITHUB_STEP_SUMMARY;
  const r = spawnSync(process.execPath, [SCRIPT, ...args], { cwd: dir, encoding: 'utf8', env });
  return { code: r.status, out: r.stdout, last: r.stdout.trim().split('\n').pop() };
}

// ---------- classifier ----------

test('rawLines equals wc -l', () => {
  assert.strictEqual(rawLines(''), 0);
  assert.strictEqual(rawLines('a\nb\n'), 2);
  assert.strictEqual(rawLines('a\nb'), 1);
});

test('tests/ benches/ examples/ are test', () => {
  const k = kindsOf({ 'crates/x/tests/a.rs': '', 'crates/x/benches/b.rs': '', 'crates/x/examples/c.rs': '', 'crates/x/src/lib.rs': '' });
  assert.deepStrictEqual(Object.fromEntries(k), { 'crates/x/benches/b.rs': 'test', 'crates/x/examples/c.rs': 'test', 'crates/x/src/lib.rs': 'prod', 'crates/x/tests/a.rs': 'test' });
});

for (const [name, decl] of [
  ['cfg(test)', '#[cfg(test)]\nmod m;'],
  ['cfg(all(test, feature))', '#[cfg(all(test, feature = "x"))]\nmod m;'],
  ['cfg(any(test, fuzzing))', '#[cfg(any(test, fuzzing))]\nmod m;'],
  ['interleaved attrs and doc comment', '#[cfg(test)]\n/// docs\n#[allow(dead_code)]\npub(crate) mod m;'],
]) {
  test(`${name} out-of-line mod is test`, () => {
    assert.strictEqual(kindsOf({ 'crates/x/src/lib.rs': decl, 'crates/x/src/m.rs': '' }).get('crates/x/src/m.rs'), 'test');
  });
}

for (const [name, decl] of [
  ['cfg(not(test))', '#[cfg(not(test))]\nmod m;'],
  ['mod inside macro_rules! (documented prod)', 'macro_rules! mk { () => { #[cfg(test)] mod m; } }'],
  ['cfg(test) on a different item', '#[cfg(test)]\nfn f() {}\nmod m;'],
  ['commented-out decl', '// #[cfg(test)]\nmod m;'],
]) {
  test(`${name} is prod`, () => {
    assert.strictEqual(kindsOf({ 'crates/x/src/lib.rs': decl, 'crates/x/src/m.rs': '' }).get('crates/x/src/m.rs'), 'prod');
  });
}

test('#[path] from foo.rs and from foo/mod.rs resolves relative to the parent directory', () => {
  const decl = '#[cfg(test)]\n#[path = "t/x.rs"]\nmod m;';
  const a = kindsOf({ 'crates/x/src/lib.rs': 'mod foo;', 'crates/x/src/foo.rs': decl, 'crates/x/src/t/x.rs': '', 'crates/x/src/foo/t/x.rs': '' });
  assert.strictEqual(a.get('crates/x/src/t/x.rs'), 'test');
  assert.strictEqual(a.get('crates/x/src/foo/t/x.rs'), 'prod');
  const b = kindsOf({ 'crates/x/src/lib.rs': 'mod foo;', 'crates/x/src/foo/mod.rs': decl, 'crates/x/src/foo/t/x.rs': '', 'crates/x/src/t/x.rs': '' });
  assert.strictEqual(b.get('crates/x/src/foo/t/x.rs'), 'test');
  assert.strictEqual(b.get('crates/x/src/t/x.rs'), 'prod');
});

test('non-mod-rs child dir and transitive children of a test module', () => {
  const k = kindsOf({
    'crates/x/src/lib.rs': 'mod foo;',
    'crates/x/src/foo.rs': '#[cfg(test)] mod tests;',
    'crates/x/src/foo/tests.rs': 'mod inner;',
    'crates/x/src/foo/tests/inner.rs': '',
  });
  assert.strictEqual(k.get('crates/x/src/foo.rs'), 'prod');
  assert.strictEqual(k.get('crates/x/src/foo/tests.rs'), 'test');
  assert.strictEqual(k.get('crates/x/src/foo/tests/inner.rs'), 'test');
});

test('out-of-line mod inside an inline cfg(test) mod is test', () => {
  const k = kindsOf({ 'crates/x/src/lib.rs': '#[cfg(test)]\nmod tests {\n    mod helpers;\n}', 'crates/x/src/tests/helpers.rs': '' });
  assert.strictEqual(k.get('crates/x/src/tests/helpers.rs'), 'test');
});

test('test-ish name without cfg(test) decl is prod', () => {
  assert.strictEqual(kindsOf({ 'crates/x/src/lib.rs': 'mod tests_helpers;', 'crates/x/src/tests_helpers.rs': '' }).get('crates/x/src/tests_helpers.rs'), 'prod');
});

test('strings containing braces and mod do not confuse the scanner', () => {
  const src = 'const S: &str = "{ mod q; }";\nconst R: &str = r#"}"#;\n#[cfg(test)]\nmod m;';
  assert.strictEqual(kindsOf({ 'crates/x/src/lib.rs': src, 'crates/x/src/m.rs': '' }).get('crates/x/src/m.rs'), 'test');
});

// ---------- T1 warn / enforce ----------

const LIB = { 'crates/x/src/lib.rs': '#[cfg(test)]\nmod tests;\nmod big;\n', [BL]: baseline() };

test('unlisted prod 501 -> WARN annotation, exit 0', () => {
  const { dir } = repo(LIB, { 'crates/x/src/big.rs': lines(501) });
  const r = run(dir);
  assert.strictEqual(r.code, 0);
  assert.match(r.out, /::warning file=crates\/x\/src\/big\.rs::.*prod 501 > 500/);
  assert.strictEqual(r.last, 'T1-GATE size-ratchet WARN findings 1');
});

test('prod 500 / test 1,000 exactly -> PASS', () => {
  const { dir } = repo(LIB, { 'crates/x/src/big.rs': lines(500), 'crates/x/src/tests.rs': lines(1000) });
  assert.deepStrictEqual([run(dir).code, run(dir).last], [0, 'T1-GATE size-ratchet PASS']);
});

test('cfg(test) out-of-line module at 1,001 -> WARN at the test limit', () => {
  const { dir } = repo(LIB, { 'crates/x/src/tests.rs': lines(1001) });
  const r = run(dir);
  assert.match(r.out, /tests\.rs test 1001 > 1000/);
  assert.strictEqual(r.code, 0);
});

test('baselined file grown by 1, shrunk, stale, kind changed, R1 grew -> WARN each', () => {
  const files = {
    'crates/x/src/big.rs': { kind: 'prod', lines: 600, inline_test_mods: 0 },
    'crates/x/src/shrunk.rs': { kind: 'prod', lines: 700, inline_test_mods: 0 },
    'crates/x/src/small.rs': { kind: 'prod', lines: 600, inline_test_mods: 0 },
    'crates/x/src/gone.rs': { kind: 'prod', lines: 600, inline_test_mods: 0 },
    'crates/x/src/tests.rs': { kind: 'prod', lines: 1100, inline_test_mods: 0 },
  };
  const base = { ...LIB, 'crates/x/src/lib.rs': '#[cfg(test)]\nmod tests;\nmod big;\nmod shrunk;\nmod small;\n', [BL]: baseline(files) };
  const { dir } = repo(base, {
    'crates/x/src/big.rs': lines(600) + '#[cfg(test)]\nmod t {\n}\n',
    'crates/x/src/shrunk.rs': lines(650),
    'crates/x/src/small.rs': lines(10),
    'crates/x/src/tests.rs': lines(1100),
  });
  const r = run(dir);
  assert.strictEqual(r.code, 0);
  for (const re of [/big\.rs prod 603 > baseline 600/, /r1-grew|inline cfg\(test\) mods 1 > baseline 0/, /shrunk\.rs 650 < baseline 700; run --tighten/,
    /small\.rs prod 10 <= 500/, /gone\.rs baselined but deleted/, /tests\.rs kind prod -> test/]) assert.match(r.out, re);
});

test('baseline entry added vs merge-base without approved_raises -> WARN; with -> none', () => {
  const entry = { 'crates/x/src/big.rs': { kind: 'prod', lines: 600, inline_test_mods: 0 } };
  const { dir } = repo(LIB, { 'crates/x/src/big.rs': lines(600), [BL]: baseline(entry) });
  assert.match(run(dir).out, /big\.rs baseline added at 600 without approved_raises/);
  commit(dir, { [BL]: baseline(entry, [{ path: 'crates/x/src/big.rs', issue: 1234, lines: 600 }]) });
  assert.strictEqual(run(dir).last, 'T1-GATE size-ratchet PASS');
});

test('pure -M rename with entry moved -> no raise finding (R-32 s2)', () => {
  const entry = (p) => ({ [p]: { kind: 'prod', lines: 600, inline_test_mods: 0 } });
  const { dir } = repo({ ...LIB, 'crates/x/src/big.rs': lines(600), [BL]: baseline(entry('crates/x/src/big.rs')) });
  sh(dir, 'mv', 'crates/x/src/big.rs', 'crates/x/src/huge.rs');
  commit(dir, { 'crates/x/src/lib.rs': '#[cfg(test)]\nmod tests;\nmod huge;\n', [BL]: baseline(entry('crates/x/src/huge.rs')) });
  assert.strictEqual(run(dir).last, 'T1-GATE size-ratchet PASS');
});

test('enforce mode with a finding -> exit 1', () => {
  const { dir } = repo(LIB, { 'crates/x/src/big.rs': lines(501) });
  const r = run(dir, '--mode', 'enforce');
  assert.strictEqual(r.code, 1);
  assert.match(r.last, /^T1-GATE size-ratchet FAIL/);
});

test('malformed baseline -> exit 2 in both modes', () => {
  const { dir } = repo({ ...LIB, [BL]: '{not json' });
  for (const mode of ['warn', 'enforce']) assert.deepStrictEqual([run(dir, '--mode', mode).code, /ERROR/.test(run(dir).last)], [2, true]);
});

test('no merge-base -> exit 2 with reason', () => {
  const { dir } = repo(LIB);
  sh(dir, 'update-ref', '-d', 'refs/remotes/origin/main');
  const r = run(dir);
  assert.strictEqual(r.code, 2);
  assert.match(r.last, /merge-base/);
});

test('shallow clone -> exit 2', () => {
  const { dir: src } = repo(LIB, { 'crates/x/src/big.rs': lines(1) });
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ratchet-shallow-'));
  sh(dir, 'clone', '-q', '--depth', '1', `file://${src}`, '.');
  const r = run(dir);
  assert.strictEqual(r.code, 2);
  assert.match(r.last, /shallow/);
});

test('unreadable tracked file -> exit 2', { skip: process.platform === 'win32' || process.getuid?.() === 0 }, () => {
  const { dir } = repo(LIB, { 'crates/x/src/big.rs': lines(1) });
  fs.chmodSync(path.join(dir, 'crates/x/src/big.rs'), 0o000);
  const r = run(dir);
  assert.strictEqual(r.code, 2);
  assert.match(r.last, /unreadable file/);
});

// ---------- --feature-gate (Gate 3b, D-023, D-028) ----------

const gate = (dir, base) => run(dir, '--feature-gate', base, '--mode', 'enforce');
const raise = (p, lines) => baseline({}, [{ path: p, issue: 1234, lines }]);

test('created prod file over limit -> 1; with approved_raises -> 0', () => {
  const { dir, base } = repo(LIB, { 'crates/x/src/big.rs': lines(600) });
  const r = gate(dir, base);
  assert.strictEqual(r.code, 1);
  assert.match(r.out, /big\.rs prod 600 > 500 \(created\)/);
  assert.match(r.out, new RegExp(`^base: ${base} \\d{4}-`, 'm'));
  commit(dir, { [BL]: raise('crates/x/src/big.rs', 600) });
  assert.strictEqual(gate(dir, base).code, 0);
});

test('baselined file grown by 1 -> 1; with approved_raises -> 0', () => {
  const entry = { 'crates/x/src/big.rs': { kind: 'prod', lines: 600, inline_test_mods: 0 } };
  const { dir, base } = repo({ ...LIB, 'crates/x/src/big.rs': lines(600), [BL]: baseline(entry) }, { 'crates/x/src/big.rs': lines(601) });
  assert.match(gate(dir, base).out, /grew from 600/);
  assert.strictEqual(gate(dir, base).code, 1);
  commit(dir, { [BL]: baseline(entry, [{ path: 'crates/x/src/big.rs', issue: 1234, lines: 601 }]) });
  assert.strictEqual(gate(dir, base).code, 0);
});

test('untouched over-limit file and new under-limit file -> 0', () => {
  const { dir, base } = repo({ ...LIB, 'crates/x/src/big.rs': lines(900) }, { 'crates/x/src/small.rs': lines(400) });
  assert.deepStrictEqual([gate(dir, base).code, gate(dir, base).last], [0, 'T1-GATE size-ratchet-gate PASS']);
});

test('pure git mv of baselined over-limit file -> 0', () => {
  const { dir, base } = repo({ ...LIB, 'crates/x/src/big.rs': lines(900) });
  sh(dir, 'mv', 'crates/x/src/big.rs', 'crates/x/src/huge.rs');
  commit(dir, { 'crates/x/src/lib.rs': '#[cfg(test)]\nmod tests;\nmod huge;\n' });
  const r = gate(dir, base);
  assert.strictEqual(r.code, 0);
  assert.match(r.out, /rename, not a raise/);
});

test('AC-11b: line-conserving split leaving a created file over limit -> 1; with approved_raises -> 0 (D-028)', () => {
  const { dir, base } = repo({ ...LIB, 'crates/x/src/big.rs': lines(1300) },
    { 'crates/x/src/big.rs': lines(650), 'crates/x/src/big_part.rs': lines(650) });
  const r = gate(dir, base);
  assert.strictEqual(r.code, 1);
  assert.match(r.out, /big_part\.rs prod 650 > 500 \(created\)/);
  assert.doesNotMatch(r.out, /FAIL: crates\/x\/src\/big\.rs/);
  commit(dir, { [BL]: raise('crates/x/src/big_part.rs', 650) });
  assert.strictEqual(gate(dir, base).code, 0);
});

test('approved_raises.issue non-integer -> 2', () => {
  const { dir, base } = repo(LIB, { [BL]: baseline({}, [{ path: 'crates/x/src/big.rs', issue: '#12', lines: 600 }]) });
  assert.strictEqual(gate(dir, base).code, 2);
});

test('bad base SHA -> 2', () => {
  const { dir } = repo(LIB);
  const r = gate(dir, 'deadbeefdeadbeef');
  assert.strictEqual(r.code, 2);
  assert.match(r.last, /not a commit/);
});

test('auto with unreachable origin -> 2, never PASS on stale origin/main (SR-3)', () => {
  const { dir } = repo(LIB);
  sh(dir, 'remote', 'add', 'origin', path.join(dir, 'no-such-remote'));
  const r = run(dir, '--feature-gate', 'auto', '--mode', 'enforce');
  assert.strictEqual(r.code, 2);
  assert.match(r.last, /fetch failed/);
});

// ---------- baseline write ----------

test('--write-baseline twice is byte-identical and keeps approved_raises; --tighten lowers', () => {
  const raises = [{ path: 'crates/x/src/big.rs', issue: 7, lines: 900 }];
  const { dir } = repo({ ...LIB, 'crates/x/src/big.rs': lines(800), 'crates/x/src/tests.rs': lines(1200), [BL]: baseline({}, raises) });
  assert.strictEqual(run(dir, '--write-baseline').code, 0);
  const a = fs.readFileSync(path.join(dir, BL), 'utf8');
  run(dir, '--write-baseline');
  assert.strictEqual(fs.readFileSync(path.join(dir, BL), 'utf8'), a);
  const j = JSON.parse(a);
  assert.deepStrictEqual(Object.keys(j.files), ['crates/x/src/big.rs', 'crates/x/src/tests.rs']);
  assert.strictEqual(j.files['crates/x/src/tests.rs'].kind, 'test');
  assert.deepStrictEqual(j.approved_raises, raises);
  write(dir, { 'crates/x/src/big.rs': lines(700) });
  run(dir, '--tighten');
  assert.strictEqual(JSON.parse(fs.readFileSync(path.join(dir, BL), 'utf8')).files['crates/x/src/big.rs'].lines, 700);
});
