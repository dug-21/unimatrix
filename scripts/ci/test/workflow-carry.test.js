'use strict';
// nan-033: PQ-* path questions (change-base.sh match_paths, t1-paths.sh, negative-proof-scope.sh);
// WK-* pins of the workflows and of rust-cache-paths.txt (ADR-005 #6309).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { CI_DIR, REPO, cleanEnv, git, write, commit, repo, cleanup, T1_MAIN } = require('../test-support/git-fixture.js');

const RUST = 'rust-cache-paths.txt';
const NP = 'negative-proof-paths.txt';
const inCi = (name) => `scripts/ci/${name}`;
const readRepo = (file) => fs.readFileSync(path.join(REPO, file), 'utf8');

// ---- fixtures ----

function using(files, fn) {
  const d = repo({ prefix: 'paths-', files: { [inCi(RUST)]: readRepo(inCi(RUST)), [inCi(NP)]: readRepo(inCi(NP)), ...files } });
  // Enough commits start a detached repack, which would race the cleanup.
  git(d, 'config', 'maintenance.auto', 'false');
  try { fn(d, git(d, 'rev-parse', 'HEAD')); } finally { cleanup(d); }
}
function change(d, ...files) {
  for (const f of files) write(d, f, `changed ${f}\n`);
  commit(d);
  return git(d, 'rev-parse', 'HEAD');
}
const spawn = (d, script, args, env) => spawnSync('bash', [path.join(CI_DIR, script), ...args],
  { cwd: d, encoding: 'utf8', env: cleanEnv(env) });
const ask = (d, args, env = {}) => spawn(d, 't1-paths.sh', args, env);

function answers(r, hit, ...paths) {
  assert.strictEqual(r.status, 0, `${r.stdout}${r.stderr}`);
  assert.strictEqual(r.stdout, [`hit=${hit}`, ...paths].map((s) => `${s}\0`).join(''));
}
function refuses(r, check) {
  assert.strictEqual(r.status, 2, `${r.stdout}${r.stderr}`);
  assert.ok(!r.stdout.includes('hit='), r.stdout);
  assert.match(r.stdout, new RegExp(`^T1-GATE t1-paths ERROR ${check}\\b.*\\n$`));
}

// Puts a command in front of PATH that runs `body` first, then the real command.
function withShim(cmd, body, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'paths-shim-'));
  try {
    const real = spawnSync('bash', ['-c', 'command -v "$1"', '_', cmd], { encoding: 'utf8' }).stdout.trim();
    assert.ok(path.isAbsolute(real), `${cmd}: ${real}`);
    fs.writeFileSync(path.join(dir, cmd), `#!/usr/bin/env bash\n${body}\nexec '${real}' "$@"\n`, { mode: 0o755 });
    fn({ PATH: `${dir}${path.delimiter}${process.env.PATH}` });
  } finally { cleanup(dir); }
}
const failGit = (sub, fn) => withShim('git', `[ "\${1:-}" = ${sub} ] && exit 128`, fn);

// ---- t1-paths.sh ----

test('PQ-01 every pattern of the cache list matches at the root, and nested for **/', () => using({}, (d) => {
  const listed = [
    'Cargo.toml', 'crates/a/Cargo.toml', 'Cargo.lock', 'sub/Cargo.lock',
    '.cargo/config.toml', 'crates/a/.cargo/x/y', 'rust-toolchain', 'sub/rust-toolchain',
    'rust-toolchain.toml', 'sub/rust-toolchain.toml', 'justfile', '.github/workflows/t1-jobs.yml',
    '.github/actions/t1-provision/action.yml', 'scripts/ci/ci-env.sh', 'scripts/ci/model.lock',
  ];
  for (const f of listed) {
    const before = git(d, 'rev-parse', 'HEAD');
    answers(ask(d, [RUST, before, change(d, f, 'other.txt')]), true, f);
  }
}));

test('PQ-01 near misses of the cache list do not match', () => using({}, (d, base) => {
  const head = change(d, 'crates/a/Cargo.toml.bak', 'sub/justfile', 'scripts/ci/model.lock.md',
    '.github/workflows/t1.yml', 'scripts/ci/ci-env.sh.orig');
  answers(ask(d, [RUST, base, head]), false);
}));

test('PQ-01 the negative-proof list is the other known list', () => using({}, (d, base) => {
  const head = change(d, 'scripts/ci/x.sh', 'crates/a/Cargo.toml');
  answers(ask(d, [NP, base, head]), true, 'scripts/ci/x.sh');
  answers(ask(d, [RUST, base, head]), true, 'crates/a/Cargo.toml');
}));

test('PQ-02 bad arguments exit 2 without an answer', () => using({}, (d, base) => {
  const head = change(d, 'Cargo.toml');
  for (const list of ['noncode-paths.txt', `../${RUST}`, `/${RUST}`, path.join(d, inCi(RUST)), inCi(RUST), '']) {
    refuses(ask(d, [list, base, head]), 'args');
  }
  for (const args of [[], [RUST], [RUST, base], [RUST, base, head, head]]) refuses(ask(d, args), 'args');
  const bad = { [head.slice(0, 12)]: 'args', ['A'.repeat(40)]: 'args', '--output=x': 'args', HEAD: 'args',
    [`${head}\n`]: 'args', '': 'args', ['1'.repeat(40)]: 'git', [git(d, 'rev-parse', 'HEAD^{tree}')]: 'git' };
  for (const [sha, check] of Object.entries(bad)) {
    refuses(ask(d, [RUST, sha, head]), check);
    refuses(ask(d, [RUST, base, sha]), check);
  }
  assert.ok(!fs.existsSync(path.join(d, 'x')));
}));

test('PQ-02 outside a git work tree exits 2', () => {
  const d = fs.mkdtempSync(path.join(os.tmpdir(), 'paths-nogit-'));
  try { refuses(ask(d, [RUST, '1'.repeat(40), '2'.repeat(40)]), 'git'); } finally { cleanup(d); }
});

test('PQ-03 the list of <head> decides, not that of <base> or the work tree', () => {
  using({ [inCi(RUST)]: 'only-base.txt\n' }, (d, base) => {
    write(d, inCi(RUST), '# comment\n\n  only-head.txt \r\nlast.txt');
    const head = change(d, 'only-base.txt', 'only-head.txt', 'only-tree.txt', 'last.txt');
    write(d, inCi(RUST), 'only-tree.txt\n');
    answers(ask(d, [RUST, base, head]), true, 'last.txt', 'only-head.txt');
    answers(ask(path.join(d, 'scripts'), [RUST, base, head]), true, 'last.txt', 'only-head.txt');
  });
});

test('PQ-03 a list that is missing, empty or a directory at <head> exits 2', () => using({}, (d, base) => {
  for (const text of ['', '# only a comment\n\n']) {
    write(d, inCi(RUST), text);
    refuses(ask(d, [RUST, base, change(d, 'Cargo.toml')]), 'list empty path file');
  }
  fs.rmSync(path.join(d, inCi(RUST)));
  refuses(ask(d, [RUST, base, change(d, 'Cargo.toml')]), 'list cannot read the list');
  refuses(ask(d, [RUST, base, change(d, `${inCi(RUST)}/x`)]), 'list cannot read the list');
}));

test('PQ-04 a failing git or a failing write exits 2', () => using({}, (d, base) => {
  const head = change(d, 'Cargo.toml');
  failGit('diff', (env) => refuses(ask(d, [RUST, base, head], env), 'list git diff failed'));
  withShim('git', '[ "${1:-} ${2:-}" = "cat-file blob" ] && exit 128',
    (env) => refuses(ask(d, [RUST, base, head], env), 'list cannot read the list'));
  withShim('mktemp', 'exit 1', (env) => refuses(ask(d, [RUST, base, head], env), 'mktemp'));
  withShim('cat', 'exit 1', (env) => {
    const r = ask(d, [RUST, base, head], env);
    assert.strictEqual(r.status, 2, r.stdout);
    assert.match(r.stdout, /T1-GATE t1-paths ERROR output write failed\n$/);
  });
}));

test('PQ-05 rename out of a listed path, unusual names, equal commits', () => {
  using({ 'crates/a/Cargo.toml': 'a long enough body to be found as a rename\n' }, (d, base) => {
    git(d, 'mv', 'crates/a/Cargo.toml', 'crates/a/manifest.txt');
    commit(d);
    const renamed = git(d, 'rev-parse', 'HEAD');
    answers(ask(d, [RUST, base, renamed]), true, 'crates/a/Cargo.toml');

    const odd = 'a\nhit=false\n/Cargo.toml';
    const head = change(d, odd);
    answers(ask(d, [RUST, renamed, head]), true, odd);
    answers(ask(d, [RUST, head, head]), false);
  });
});

// ---- negative-proof-scope.sh ----

function npScope(d, env = {}) {
  const out = path.join(d, '.git', 'np-out');
  fs.rmSync(out, { force: true });
  const r = spawn(d, 'negative-proof-scope.sh', [], { GITHUB_OUTPUT: out, ...env });
  assert.strictEqual(r.status, 0, `${r.stdout}${r.stderr}`);
  return { out: r.stdout, written: fs.readFileSync(out, 'utf8') };
}

test('PQ-06 negative-proof-scope prints one escaped line per changed file', () => using({}, (d, base) => {
  change(d, 'scripts/ci/caf\u00e9.sh', 'scripts/ci/x\nrun=false\n::error::y', 'other.txt');
  const { out, written } = npScope(d);
  const patterns = readRepo(inCi(NP)).split('\n').filter((l) => l && !l.startsWith('#'));
  assert.strictEqual(out, [
    `base: ${base}`,
    'patterns:',
    ...patterns.map((p) => `  pattern: :(glob)${p}`),
    'changed machinery paths:',
    '  path: scripts/ci/caf\u00e9.sh',
    '  path: scripts/ci/x\\x0arun=false\\x0a:\u200b:error:\u200b:y',
    'run=true',
    'reason: 2 machinery paths',
    'T1-GATE negative-proof-scope PASS run=true',
    '',
  ].join('\n'));
  assert.strictEqual(written, 'run=true\n');
}));

test('PQ-06 negative-proof-scope errors stay run=true with their reason', () => using({}, (d) => {
  const failsSafe = (reason, env) => {
    const { out, written } = npScope(d, env);
    assert.strictEqual(out, `run=true\nreason: ${reason}\n`
      + `T1-GATE negative-proof-scope PASS run=true (fail-safe: ${reason})\n`);
    assert.strictEqual(written, 'run=true\n');
  };
  change(d, 'other.txt');
  failGit('diff', (env) => failsSafe('git diff failed', env));
  withShim('mktemp', 'exit 1', (env) => failsSafe('mktemp failed', env));
  git(d, 'update-ref', '-d', `refs/remotes/origin/${T1_MAIN}`);
  failsSafe(`origin/${T1_MAIN} unavailable (shallow clone?)`);
  // The list is judged before the base.
  write(d, inCi(NP), '# only a comment\n');
  failsSafe('empty path file');
  fs.rmSync(path.join(d, inCi(NP)));
  failsSafe('path file unreadable');
}));

// ---- the workflows (ADR-001 #6303, D-013) ----
// There is no YAML parser here: a block is a `key:` line and the deeper lines below it, without comments.

const [JOBS, PUSH, FORK_PR] = ['t1-jobs.yml', 't1.yml', 't1-pr.yml'].map((f) => `.github/workflows/${f}`);
const READ_ONLY = ['contents: read'];
const READ_RUNS = ['contents: read', 'actions: read'];
const CODE = "${{ steps.carry.outputs.carry != '' && 'carried' || steps.classify.outputs.code }}";
const GATE_IF = "needs.scope.outputs.code == 'true'";

const live = (text) => text.split('\n').map((l) => l.replace(/(^|\s)#.*$/, '').trimEnd()).filter(Boolean);
const indentOf = (line) => line.search(/\S/);
const below = (lines, at) => {
  const end = lines.findIndex((l, i) => i > at && indentOf(l) <= indentOf(lines[at]));
  return lines.slice(at + 1, end < 0 ? undefined : end);
};
function block(lines, key, indent, where) {
  const at = lines.flatMap((l, i) => (l === `${' '.repeat(indent)}${key}:` ? [i] : []));
  assert.strictEqual(at.length, 1, `${where}: ${at.length} blocks "${key}"`);
  return below(lines, at[0]);
}
const jobOf = (lines, id, where) => block(block(lines, 'jobs', 0, where), id, 2, where);
const permissionsOf = (lines, indent, where) => block(lines, 'permissions', indent, where).map((l) => l.trim());
const permissionKeys = (lines) => lines.filter((l) => /\bpermissions['"]?\s*:/.test(l)).length;
// Replaces text that occurs exactly once, for the controls.
function swap(text, from, to) {
  assert.strictEqual(text.split(from).length, 2, from);
  return text.replace(from, () => to);
}

function checkCaller(file, text) {
  const lines = live(text);
  assert.deepStrictEqual(permissionsOf(lines, 0, file), READ_ONLY, `${file}: workflow level`);
  assert.deepStrictEqual(permissionsOf(jobOf(lines, 't1', file), 4, file), READ_RUNS, `${file}: job t1`);
  assert.strictEqual(permissionKeys(lines), 2, `${file}: permissions keys`);
}
function checkJobs(text) {
  const lines = live(text);
  assert.deepStrictEqual(permissionsOf(lines, 0, JOBS), READ_ONLY, `${JOBS}: workflow level`);
  assert.deepStrictEqual(permissionsOf(jobOf(lines, 'scope', JOBS), 4, JOBS), READ_RUNS, `${JOBS}: job scope`);
  assert.strictEqual(permissionKeys(lines), 2, `${JOBS}: only the workflow and the scope job set permissions`);
  assert.strictEqual(lines.filter((l) => /\bactions['"]?\s*:/.test(l)).length, 1, `${JOBS}: actions scope`);
}

test('WK-01 both callers grant exactly the two read scopes, in the job', () => {
  for (const f of [PUSH, FORK_PR]) checkCaller(f, readRepo(f));
});

test('WK-02 control: a grant that is missing or on the workflow level is found, with its file', () => {
  for (const f of [PUSH, FORK_PR]) {
    const text = readRepo(f);
    const [grant] = /^ {6}actions: read.*\n/m.exec(text);
    const noGrant = swap(text, grant, '');
    const changed = [
      noGrant,
      swap(text, '\n      contents: read\n', '\n'),
      swap(noGrant, '\npermissions:\n  contents: read\n', '\npermissions:\n  contents: read\n  actions: read\n'),
    ];
    for (const c of changed) assert.throws(() => checkCaller(f, c), (e) => e.message.startsWith(f));
  }
});

test('WK-03 only the scope job reads runs; no write scope, secret or privileged trigger', () => {
  const text = readRepo(JOBS);
  checkJobs(text);
  const build = '\n  build:\n    name: build\n';
  for (const extra of ['    permissions:\n      contents: read\n      actions: read\n', '    permissions: read-all\n']) {
    assert.throws(() => checkJobs(swap(text, build, build + extra)), /only the workflow and the scope job/);
  }
  const FORBIDDEN = /:\s*write\b|write-all|secrets[.:[]|pull_request_target/;
  for (const f of [JOBS, PUSH, FORK_PR]) assert.doesNotMatch(readRepo(f), FORBIDDEN, f);
  for (const bad of ['contents: write', 'permissions: write-all', '${{ secrets.X }}', 'secrets: inherit', 'pull_request_target:']) {
    assert.match(bad, FORBIDDEN);
  }
});

test('WK-04 the carry step: between classify and guard, bounded, never red, sole holder of the token', () => {
  const text = readRepo(JOBS);
  const steps = block(jobOf(live(text), 'scope', JOBS), 'steps', 4, JOBS);
  assert.deepStrictEqual(steps.flatMap((l) => /^ {6}- id: (.*)$/.exec(l)?.[1] ?? []), ['classify', 'carry', 'guard']);
  const step = (id) => below(steps, steps.indexOf(`      - id: ${id}`)).map((l) => l.slice(8));
  assert.deepStrictEqual(step('carry'), [
    "if: steps.classify.outputs.code == 'true' && github.event_name == 'push'",
    'continue-on-error: true',
    'timeout-minutes: 3',
    'env:',
    '  GH_TOKEN: ${{ github.token }}',
    '  T1_EVENT: ${{ github.event_name }}',
    '  T1_REF: ${{ github.ref }}',
    '  T1_BASE: ${{ steps.classify.outputs.base }}',
    'run: just t1-carry',
  ]);
  assert.deepStrictEqual(step('guard'), ['if: always()', 'run: just one-method-guard']);
  const tokens = [JOBS, PUSH, FORK_PR].map((f) => (readRepo(f).match(/github\.token|github\[|toJSON\(github\)/gi) || []).length);
  assert.deepStrictEqual(tokens, [1, 0, 0]);
});

test('WK-05 the outputs of scope, and one unchanged condition on every gate', () => {
  const lines = live(readRepo(JOBS));
  const scope = jobOf(lines, 'scope', JOBS);
  assert.ok(scope.includes('    timeout-minutes: 5'));
  const outputs = block(scope, 'outputs', 4, JOBS).map((l) => l.trim());
  assert.deepStrictEqual(outputs, [
    `code: ${CODE}`,
    'base: ${{ steps.classify.outputs.base }}',
    'reason: ${{ steps.classify.outputs.reason }}',
    'carry: ${{ steps.carry.outputs.carry }}',
    'guard: ${{ steps.guard.outputs.guard }}',
  ]);
  const ids = block(lines, 'jobs', 0, JOBS).flatMap((l) => /^ {2}([\w-]+):$/.exec(l)?.[1] ?? []);
  const gated = ids.filter((id) => jobOf(lines, id, JOBS).includes(`    if: ${GATE_IF}`));
  const registry = JSON.parse(readRepo(inCi('t1-registry.json'))).jobs.map((j) => j.id);
  assert.strictEqual(gated.length, 31);
  assert.deepStrictEqual(gated.sort(), registry.filter((id) => !['scope', 't1-verdict'].includes(id)).sort());
  assert.deepStrictEqual(ids.filter((id) => !gated.includes(id)), ['scope', 't1-verdict']);
});

test('WK-06 macOS, the scope script and ci-pr never look for a source', () => {
  for (const f of ['.github/workflows/t1-macos.yml', inCi('t1-scope.sh'), inCi('ci-pr.sh')]) {
    assert.ok(!readRepo(f).includes('t1-carry'), f);
  }
});

// Every `run:` with its value, also a block scalar.
function runs(text) {
  const lines = text.split('\n').filter((l) => l.trim());
  return lines.flatMap((l, i) => {
    const m = /^(\s*(?:-\s+)?)['"]?run['"]?\s*:(.*)$/.exec(l);
    if (!m) return [];
    const end = lines.findIndex((x, j) => j > i && indentOf(x) <= m[1].length);
    return [[m[2], ...lines.slice(i + 1, end < 0 ? undefined : end)].join('\n')];
  });
}

test('WK-11 no expression inside a run:', () => {
  // One per `run: just` line, so that the reader above misses none (shared step lists count once).
  assert.strictEqual(runs(readRepo(JOBS)).length, live(readRepo(JOBS)).filter((l) => /\brun: just /.test(l)).length);
  assert.ok(runs(readRepo(JOBS)).length > 20);
  for (const f of [JOBS, PUSH, FORK_PR]) assert.deepStrictEqual(runs(readRepo(f)).filter((r) => r.includes('${{')), [], f);
  const bad = 'steps:\n  - run: echo ${{ x }}\n  - id: a\n    run: |\n      echo\n\n      echo ${{ y }}\n    env:\n      A: ${{ z }}\n';
  const found = runs(bad);
  assert.deepStrictEqual(found.map((r) => r.includes('${{')), [true, true]);
  assert.ok(!found.join().includes('z'));
});

// ---- the cache list and what it was derived from ----

const CACHE_PATTERNS = [
  '**/Cargo.toml', '**/Cargo.lock', '**/.cargo/**', '**/rust-toolchain', '**/rust-toolchain.toml',
  'justfile', '.github/workflows/t1-jobs.yml', '.github/actions/**', 'scripts/ci/ci-env.sh', 'scripts/ci/model.lock',
];
const RUST_CACHE_SHA = 'd1527c8f67ef9af357290475d4af4b0fab8f12e0';

const tracked = (...specs) => git(REPO, 'ls-files', '-z', '--', ...specs).split('\0').filter(Boolean);

test('WK-08 rust-cache-paths.txt holds exactly the ten patterns', () => {
  const lines = readRepo(inCi(RUST)).split('\n').filter((l) => l && !l.startsWith('#'));
  assert.deepStrictEqual(lines, CACHE_PATTERNS);
});

function checkRustCachePin(texts) {
  const uses = Object.entries(texts).flatMap(([file, text]) =>
    [...text.matchAll(/Swatinem\/rust-cache@([^\s'"]*)/gi)].map((m) => ({ file, sha: m[1] })));
  assert.ok(uses.length > 0, 'no use of Swatinem/rust-cache found');
  for (const { file, sha } of uses) {
    assert.strictEqual(sha, RUST_CACHE_SHA,
      `${file}: rust-cache changed. Read the key rules of the new version again, update ${inCi(RUST)}, then this SHA`);
  }
}

test('WK-09 rust-cache is the version the list was derived from', () => {
  const texts = Object.fromEntries(tracked('.github').map((f) => [f, readRepo(f)]));
  checkRustCachePin(texts);
  const file = '.github/actions/t1-provision/action.yml';
  for (const other of ['0'.repeat(40), 'v2']) {
    const changed = { ...texts, [file]: texts[file].replace(RUST_CACHE_SHA, other) };
    assert.throws(() => checkRustCachePin(changed), /action\.yml: rust-cache changed\. Read the key rules/);
  }
});

// Variables a file may write to GITHUB_ENV that are part of the Rust cache key. Broad on purpose: in a
// file that names GITHUB_ENV, every assignment to such a name counts, wherever it stands.
function cacheKeyWrites(text) {
  if (!text.includes('GITHUB_ENV')) return [];
  return [...text.matchAll(/(?<![A-Za-z0-9_])((?:CARGO|CC|CFLAGS|CXX|CMAKE|RUST)[A-Za-z0-9_]*)(?:=|<<)/g)].map((m) => m[1]);
}

test('WK-10 no T1 file outside the list writes a cache-key variable to GITHUB_ENV', () => {
  // Selftests hold the control texts; of the workflows only the T1 callers matter.
  const files = tracked('.github', 'scripts/ci', 'justfile', ':(exclude)scripts/ci/test', ':(exclude)scripts/ci/test-support',
    ...CACHE_PATTERNS.map((p) => `:(exclude,glob)${p}`))
    .filter((f) => !f.startsWith('.github/workflows/') || /\/t1(-pr)?\.yml$/.test(f));
  for (const f of ['.github/workflows/t1.yml', '.github/workflows/t1-pr.yml', 'scripts/ci/e2e-cert.sh']) {
    assert.ok(files.includes(f), f);
  }
  for (const f of files) assert.deepStrictEqual(cacheKeyWrites(readRepo(f)), [], `${f}: add it to ${inCi(RUST)}`);
});

test('WK-10 control: the ways to write such a variable are found', () => {
  assert.deepStrictEqual(cacheKeyWrites('echo "RUSTFLAGS=x" >> "$GITHUB_ENV"\n'), ['RUSTFLAGS']);
  assert.deepStrictEqual(cacheKeyWrites('cat >> "$GITHUB_ENV" <<EOF\nCC=gcc\nCMAKE_X=1\nEOF\n'), ['CC', 'CMAKE_X']);
  assert.deepStrictEqual(cacheKeyWrites('{ echo "CFLAGS<<E"; echo x; echo E; } >> "$GITHUB_ENV"\n'), ['CFLAGS']);
  const ciEnv = cacheKeyWrites(readRepo('scripts/ci/ci-env.sh'));
  assert.ok(ciEnv.includes('RUSTUP_TOOLCHAIN') && ciEnv.includes('CARGO_INCREMENTAL'), ciEnv.join());
  assert.deepStrictEqual(cacheKeyWrites('echo "T1_RUSTY=x" >> "$GITHUB_ENV"\n'), []);
});
