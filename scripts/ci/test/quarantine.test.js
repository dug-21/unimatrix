'use strict';
// Self-tests for scripts/ci/quarantine.js and rust-test.sh exit mapping
// (C5 test plan Q-1..Q-16; ADR-007 #6023, D-032).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');

const Q = require('../quarantine.js');

const CI_DIR = path.resolve(__dirname, '..');
const LIST = JSON.parse(fs.readFileSync(path.join(__dirname, 'fixtures', 'nextest-list.json'), 'utf8'));

function entry(over) {
  return Object.assign(
    { binary_id: 'unimatrix-store', test: 'db::tests::open_ok', issue: 1064, reason: 'flake', added: '2026-12-01' },
    over,
  );
}

function tmpdir() {
  return fs.mkdtempSync(path.join(os.tmpdir(), 'quarantine-test-'));
}

function runCli(args, files) {
  const dir = tmpdir();
  const paths = {};
  for (const [name, body] of Object.entries(files || {})) {
    paths[name] = path.join(dir, name);
    fs.writeFileSync(paths[name], body);
  }
  const resolved = args.map((a) => paths[a] || a);
  return spawnSync('node', [path.join(CI_DIR, 'quarantine.js'), ...resolved], { encoding: 'utf8' });
}

const listText = JSON.stringify(LIST);
const qDoc = (entries) => JSON.stringify({ version: 1, entries });

// ---- entry validation ----
test('Q-1 missing issue -> exit 2 naming the entry', () => {
  const e = entry();
  delete e.issue;
  const r = runCli(['validate', 'q.json', 'l.json'], { 'q.json': qDoc([e]), 'l.json': listText });
  assert.strictEqual(r.status, 2);
  assert.match(r.stdout, /entry 0 \(unimatrix-store db::tests::open_ok\): issue/);
});

test('Q-2 issue 0 -> error', () => {
  assert.match(Q.validateEntries([entry({ issue: 0 })], LIST).errors.join(), /issue must be integer > 0/);
});

test('Q-3 issue string -> error', () => {
  assert.match(Q.validateEntries([entry({ issue: '12' })], LIST).errors.join(), /issue must be integer > 0/);
});

test('Q-4 empty reason -> error', () => {
  assert.match(Q.validateEntries([entry({ reason: '  ' })], LIST).errors.join(), /reason empty/);
});

test('bad added date -> error', () => {
  assert.match(Q.validateEntries([entry({ added: '12/01/2026' })], LIST).errors.join(), /YYYY-MM-DD/);
});

test('Q-5 zero matches (prefix is not a match) -> error', () => {
  const r = Q.validateEntries([entry({ test: 'db::tests::open' })], LIST);
  assert.match(r.errors.join(), /matches 0 tests/);
});

test('Q-6 two matches -> error; exact match ignores prefix collision', () => {
  const dup = {
    'rust-suites': {
      a: LIST['rust-suites']['unimatrix-store'],
      b: LIST['rust-suites']['unimatrix-store'],
    },
  };
  assert.match(Q.validateEntries([entry()], dup).errors.join(), /matches 2 tests/);
  // open_ok vs open_ok_twice in the same binary, same name in another binary: exactly 1.
  assert.deepStrictEqual(Q.validateEntries([entry()], LIST).errors, []);
});

test('duplicate entry -> error', () => {
  assert.match(Q.validateEntries([entry(), entry()], LIST).errors.join(), /duplicate/);
});

test('unsafe characters -> error', () => {
  assert.match(Q.validateEntries([entry({ test: 'a)|b' })], LIST).errors.join(), /may not contain/);
});

test('Q-7 + Q-8 lib and integration entries both excluded', () => {
  const entries = [entry(), entry({ binary_id: 'unimatrix-store::migration', test: 'migrates_v1' })];
  const r = runCli(['validate', 'q.json', 'l.json'], { 'q.json': qDoc(entries), 'l.json': listText });
  assert.strictEqual(r.status, 0, r.stdout);
  const last = r.stdout.trim().split('\n').pop();
  assert.strictEqual(
    last,
    'FILTERSET not (binary_id(=unimatrix-store) & test(=db::tests::open_ok)) & ' +
      'not (binary_id(=unimatrix-store::migration) & test(=migrates_v1))',
  );
  assert.match(r.stdout, /quarantined=2/);
});

test('Q-9 empty entries -> all()', () => {
  const r = runCli(['validate', 'q.json', 'l.json'], { 'q.json': qDoc([]), 'l.json': listText });
  assert.strictEqual(r.status, 0);
  assert.match(r.stdout, /^FILTERSET all\(\)$/m);
});

test('Q-9 committed quarantine.json is valid', () => {
  assert.deepStrictEqual(Q.loadQuarantine(path.join(CI_DIR, 'quarantine.json')).entries.length >= 0, true);
});

test('Q-10 malformed JSON / missing version -> exit 2', () => {
  let r = runCli(['validate', 'q.json', 'l.json'], { 'q.json': '{nope', 'l.json': listText });
  assert.strictEqual(r.status, 2);
  r = runCli(['validate', 'q.json', 'l.json'], { 'q.json': '{"entries":[]}', 'l.json': listText });
  assert.strictEqual(r.status, 2);
  assert.match(r.stdout, /version/);
});

// ---- override validation (D-032) ----
const TOML = `
[test-groups]
serial = { max-threads = 1 }
# shared: static GLOBAL in unimatrix-store
[[profile.ci.overrides]]
filter = 'binary_id(=unimatrix-store) & test(=registry::tests::reset)'
test-group = 'serial'
#   [[profile.ci.overrides]]
#   filter = 'test(=commented)'
[[profile.ci.overrides]]
filter = "test(=other)"
slow-timeout = "120s"
[profile.ci.junit]
path = "junit.xml"
`;

test('parseOverrides captures blocks and ignores comments', () => {
  const ovs = Q.parseOverrides(TOML);
  assert.strictEqual(ovs.length, 2);
  assert.strictEqual(ovs[0].filter, 'binary_id(=unimatrix-store) & test(=registry::tests::reset)');
  assert.strictEqual(ovs[0].group, 'serial');
  assert.strictEqual(ovs[1].group, null);
});

test('committed nextest.toml has exactly one override: loss_rate_* output, nothing else', () => {
  const text = fs.readFileSync(path.join(CI_DIR, 'nextest.toml'), 'utf8');
  const filter = 'binary_id(=unimatrix-server::pipeline_seed_rate) & test(/^loss_rate_/)';
  const ovs = Q.parseOverrides(text);
  assert.deepStrictEqual(ovs.map((o) => [o.filter, o.group]), [[filter, null]]);
  // The parser reads only filter and test-group, so check the raw block: a retries or
  // slow-timeout key, or an override under another header spelling, must fail here.
  const lines = text.split(/\r?\n/).map((l) => l.trim()).filter((l) => l && !l.startsWith('#'));
  const headers = lines.filter((l) => l.includes('overrides'));
  assert.deepStrictEqual(headers, ['[[profile.ci.overrides]]']);
  const rest = lines.slice(lines.indexOf(headers[0]) + 1);
  const next = rest.findIndex((l) => l.startsWith('['));
  const block = next < 0 ? rest : rest.slice(0, next);
  assert.deepStrictEqual(block, [`filter = '${filter}'`, 'success-output = "final"']);
});

test('Q-11 serial filter matching 0 -> error; Q-12 >= 1 -> ok', () => {
  const ovs = Q.parseOverrides(TOML);
  assert.match(Q.validateOverrides(ovs, () => 0).join(), /matches 0 tests/);
  assert.match(Q.validateOverrides(ovs, () => -1).join(), /nextest list failed/);
  assert.deepStrictEqual(Q.validateOverrides(ovs, () => 1), []);
});

test('overrides CLI emits only serial filters; count CLI counts testcases', () => {
  let r = runCli(['overrides', 'n.toml'], { 'n.toml': TOML });
  assert.strictEqual(r.status, 0);
  assert.strictEqual(JSON.parse(r.stdout).length, 1);
  r = spawnSync('node', [path.join(CI_DIR, 'quarantine.js'), 'count'], { input: listText, encoding: 'utf8' });
  assert.strictEqual(r.stdout.trim(), '5');
});

test('classifyNextestExit', () => {
  assert.strictEqual(Q.classifyNextestExit(0), 'ok');
  assert.strictEqual(Q.classifyNextestExit(100), 'FAIL');
  assert.strictEqual(Q.classifyNextestExit(101), 'FAIL');
  assert.strictEqual(Q.classifyNextestExit(124), 'ERROR');
  assert.strictEqual(Q.classifyNextestExit(3), 'ERROR');
});

// ---- rust-test.sh exit mapping with a PATH-injected cargo stub ----
const STUB = `#!/usr/bin/env bash
case "$1 $2" in
  "nextest --version") echo "cargo-nextest 0.9.152"; exit 0 ;;
  "nextest list") cat "$STUB_LIST"; exit 0 ;;
  "nextest run")
    sleep "\${STUB_RUN_SLEEP:-0}"
    mkdir -p "$CARGO_TARGET_DIR/nextest/ci" && echo '<testsuites/>' > "$CARGO_TARGET_DIR/nextest/ci/junit.xml"
    exit "\${STUB_RUN_RC:-0}" ;;
  "test --workspace") exit "\${STUB_DOC_RC:-0}" ;;
esac
echo "stub: unexpected $*" >&2; exit 99
`;

// What rust-test.sh and gate-lib.sh call before the strace check.
const NEEDED_TOOLS = ['bash', 'node', 'timeout', 'setsid', 'dirname', 'sed'];

function linkTools(bin) {
  for (const tool of NEEDED_TOOLS) {
    const real = spawnSync('bash', ['-c', 'command -v "$1"', '_', tool], { encoding: 'utf8' }).stdout.trim();
    assert.ok(path.isAbsolute(real), `${tool}: ${real}`);
    fs.symlinkSync(real, path.join(bin, tool));
  }
}

// opts.noStrace: no strace, not even an installed one.
function runRustTest(env, opts = {}) {
  const dir = tmpdir();
  const bin = path.join(dir, 'bin');
  const ort = path.join(dir, 'ort');
  fs.mkdirSync(bin);
  fs.mkdirSync(ort);
  fs.writeFileSync(path.join(ort, 'libonnxruntime.so'), '');
  const stub = (name, body) => fs.writeFileSync(path.join(bin, name), body, { mode: 0o755 });
  stub('cargo', STUB);
  stub('sudo', '#!/usr/bin/env bash\nexit "${STUB_SUDO_RC:-0}"\n');
  // Not root, so that the sudo check also runs when this test runs as root.
  stub('id', '#!/usr/bin/env bash\necho 1000\n');
  if (opts.noStrace) linkTools(bin);
  else stub('strace', '#!/usr/bin/env bash\nexit 0\n');
  const r = spawnSync('bash', [path.join(CI_DIR, 'rust-test.sh')], {
    encoding: 'utf8',
    env: Object.assign({}, process.env, {
      PATH: opts.noStrace ? bin : `${bin}:${process.env.PATH}`,
      STUB_LIST: path.join(__dirname, 'fixtures', 'nextest-list.json'),
      ORT_LIB_LOCATION: ort,
      CARGO_TARGET_DIR: path.join(dir, 'target'),
      T1_OUT: path.join(dir, 'out'),
      CARGO_TEST_TIMEOUT_SECS: '20',
      QUARANTINE_FILE: path.join(__dirname, 'fixtures', 'quarantine-empty.json'),
    }, env),
  });
  return {
    status: r.status,
    last: r.stdout.trim().split('\n').pop(),
    stdout: r.stdout,
    built: fs.existsSync(path.join(dir, 'out', 'rust-test', 'list.json')),
  };
}

test('rust-test stub: all pass -> exit 0 PASS', () => {
  const r = runRustTest({});
  assert.strictEqual(r.status, 0, r.stdout);
  assert.match(r.last, /^T1-GATE rust-test PASS quarantined=0/);
  assert.ok(r.built);
});

for (const [id, rc] of [['Q-13', '100'], ['Q-14', '101']]) {
  test(`${id} nextest exit ${rc} -> exit 1 FAIL`, () => {
    const r = runRustTest({ STUB_RUN_RC: rc });
    assert.strictEqual(r.status, 1, r.stdout);
    assert.match(r.last, /^T1-GATE rust-test FAIL tests/);
  });
}

test('nextest infrastructure exit 3 -> exit 2 ERROR', () => {
  const r = runRustTest({ STUB_RUN_RC: '3' });
  assert.strictEqual(r.status, 2, r.stdout);
  assert.match(r.last, /^T1-GATE rust-test ERROR nextest/);
});

test('Q-15 whole-run timeout -> exit 2 ERROR, never 0', () => {
  const r = runRustTest({ STUB_RUN_SLEEP: '10', CARGO_TEST_TIMEOUT_SECS: '2' });
  assert.strictEqual(r.status, 2, r.stdout);
  assert.match(r.last, /^T1-GATE rust-test ERROR timeout/);
});

test('Q-16 nextest pass, doctest fails -> exit 1', () => {
  const r = runRustTest({ STUB_DOC_RC: '101' });
  assert.strictEqual(r.status, 1, r.stdout);
  assert.match(r.last, /^T1-GATE rust-test FAIL tests/);
});

test('missing ORT -> exit 2 prereq', () => {
  const r = runRustTest({ ORT_LIB_LOCATION: '/nonexistent' });
  assert.strictEqual(r.status, 2);
  assert.match(r.last, /^T1-GATE rust-test ERROR prereq/);
});

test('missing strace -> exit 2 prereq before anything is built', () => {
  const r = runRustTest({}, { noStrace: true });
  assert.strictEqual(r.status, 2, r.stdout);
  assert.match(r.last, /^T1-GATE rust-test ERROR prereq .*strace/);
  assert.ok(!r.built);
});

test('no passwordless sudo -> exit 2 prereq before anything is built', () => {
  const r = runRustTest({ STUB_SUDO_RC: '1' });
  assert.strictEqual(r.status, 2, r.stdout);
  assert.match(r.last, /^T1-GATE rust-test ERROR prereq .*sudo/);
  assert.ok(!r.built);
});

test('QUARANTINE_FILE override is honored (invalid file -> exit 2 quarantine)', () => {
  const dir = tmpdir();
  const bad = path.join(dir, 'q.json');
  fs.writeFileSync(bad, JSON.stringify({ version: 1, entries: [entry({ issue: 0 })] }));
  const r = runRustTest({ QUARANTINE_FILE: bad });
  assert.strictEqual(r.status, 2, r.stdout);
  assert.match(r.last, /^T1-GATE rust-test ERROR quarantine/);
  const ok = path.join(dir, 'ok.json');
  fs.writeFileSync(ok, JSON.stringify({ version: 1, entries: [entry()] }));
  const r2 = runRustTest({ QUARANTINE_FILE: ok });
  assert.strictEqual(r2.status, 0, r2.stdout);
  assert.match(r2.last, /quarantined=1/);
});
