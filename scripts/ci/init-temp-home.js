'use strict';
// init-temp-home setup (ADR-009 #5990). Real `init` into one temp HOME:
//   leg L: local init with the build-once binary staged as the platform package;
//   leg C: `init --bundle` against the e2e HTTPS stub, same HOME.
// Writes <dir>/expect.json for init-temp-home-verify.sh. Never touches the real ~/.unimatrix.
// Usage: node scripts/ci/init-temp-home.js <dir>   (UNIMATRIX_BINARY required)
const fs = require('fs');
const path = require('path');
const { fail, error, ghEscape } = require('./gate-lib.js');

const REPO = path.resolve(__dirname, '..', '..');
const PKG = path.join(REPO, 'packages', 'unimatrix');
const GATE = 'init-temp-home';
const SETUP = 'init-temp-home-setup';
const { loadCert, startStub, initBundle, run } = require(path.join(PKG, 'test', 'helpers', 'e2e-harness.js'));
const { gitEnv } = require(path.join(PKG, 'test', 'helpers', 'wire-fixture.js'));
const { assertTmpHome } = require(path.join(PKG, 'test', 'helpers', 'home-guard.js'));
const { PLATFORMS } = require(path.join(PKG, 'lib', 'resolve-runtime.js'));
const { computeProjectHash } = require(path.join(PKG, 'lib', 'hook-client', 'config.js'));

const log = (m) => process.stdout.write(`[init-temp-home] ${m}\n`);
const firstLine = (s) => ghEscape(String(s || '').split('\n').find((l) => l.trim()) || 'no output');
const legFail = (check, out) => { process.stderr.write(String(out || '') + '\n'); fail(GATE, check, firstLine(out)); };

function workspaceVersion() {
  const toml = fs.readFileSync(path.join(REPO, 'Cargo.toml'), 'utf8');
  const sec = toml.split(/^\[workspace\.package\]\s*$/m)[1];
  const m = sec && sec.split(/^\[/m)[0].match(/^\s*version\s*=\s*"([^"]+)"/m);
  if (!m) error(SETUP, 'version', 'no [workspace.package] version in Cargo.toml');
  return m[1];
}

// Mirrors wire-fixture stagedCli, but the platform package carries the REAL binary.
function stagePackage(root, bin) {
  for (const n of ['bin', 'lib', 'skills', 'protocols', 'package.json']) {
    const from = path.join(PKG, n);
    if (fs.existsSync(from)) fs.cpSync(from, path.join(root, n), { recursive: true, dereference: true });
  }
  const key = `${process.platform}-${process.arch}`;
  const name = PLATFORMS[key];
  if (!name) error(SETUP, 'platform', `unsupported platform ${key}`);
  const version = JSON.parse(fs.readFileSync(path.join(PKG, 'package.json'), 'utf8')).version;
  const d = path.join(root, 'node_modules', ...name.split('/'));
  fs.mkdirSync(path.join(d, 'bin'), { recursive: true });
  fs.writeFileSync(path.join(d, 'package.json'), JSON.stringify({ name, version }));
  fs.copyFileSync(bin, path.join(d, 'bin', 'unimatrix'));
  fs.chmodSync(path.join(d, 'bin', 'unimatrix'), 0o755);
  return path.join(root, 'bin', 'unimatrix.js');
}

function gitInit(dir, env) {
  fs.mkdirSync(dir, { recursive: true });
  require('child_process').execFileSync('git', ['init', '-q'], { cwd: dir, env, stdio: 'ignore' });
}

async function main(argv) {
  const bin = process.env.UNIMATRIX_BINARY;
  if (!bin) error(SETUP, 'env', 'UNIMATRIX_BINARY unset');
  if (!fs.existsSync(bin) || !fs.statSync(bin).isFile()) error(SETUP, 'env', `UNIMATRIX_BINARY not a file: ${ghEscape(bin)}`);
  if (!argv[0]) error(SETUP, 'usage', 'usage: init-temp-home.js <dir>');
  fs.mkdirSync(argv[0], { recursive: true });
  const dir = fs.realpathSync(argv[0]); // symlinked TMPDIR safe: realpath on both hash sides
  const home = path.join(dir, 'home');
  const projL = path.join(dir, 'projL');
  const projC = path.join(dir, 'projC');
  fs.mkdirSync(home, { recursive: true });
  // initBundle re-asserts this; HOME must live under os.tmpdir() and never be the real home.
  try { assertTmpHome(home); } catch (e) { error(SETUP, 'home', e.message); }

  const env = gitEnv({ HOME: home, USERPROFILE: home });
  for (const k of Object.keys(env)) if (/^UNIMATRIX_/.test(k)) delete env[k];
  gitInit(projL, env);
  gitInit(projC, env);
  const cli = stagePackage(path.join(dir, 'pkg'), bin);

  log('leg L: local init (built binary as platform package)');
  const l = await run(process.execPath, [cli, 'init', '--project-dir', projL], { spawn: { cwd: projL, env }, timeoutMs: 180000 });
  if (l.code !== 0) legFail('leg-l', `exit ${l.code}: ${l.err || l.out}`);
  log('leg L complete');

  const cert = loadCert();
  if (!cert) error(SETUP, 'cert', 'no TLS cert material (openssl / E2E_CERT_DIR)');
  log('leg C: init --bundle against HTTPS stub (same HOME)');
  const stub = await startStub(cert);
  let c;
  try {
    c = await initBundle(cli, { stub, cert }, projC, home, { args: ['--project-dir', projC] });
  } finally {
    await stub.close();
  }
  if (c.status !== 0) legFail('leg-c', `exit ${c.status}: ${c.out}`);
  log('leg C complete');

  const expect = { projC, hash: computeProjectHash(projC), hashL: computeProjectHash(projL), version: workspaceVersion(), home };
  fs.writeFileSync(path.join(dir, 'expect.json'), JSON.stringify(expect, null, 2));
  log(`legs L + C complete; expected projectHash ${expect.hash}`);
  process.stdout.write(`T1-GATE ${SETUP} PASS\n`);
  process.exit(0);
}

main(process.argv.slice(2)).catch((e) => error(SETUP, 'exception', firstLine(e && e.stack)));
