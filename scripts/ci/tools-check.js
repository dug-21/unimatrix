#!/usr/bin/env node
// tools-check: installed CI tool versions must equal the justfile pins (ADR-001). In CI it also checks
// that the runner has the architecture the registry gives the job (nan-032 ADR-001 #6221) and, on Linux,
// that openssl can create the certificates without which the TLS suites skip themselves (#6232).
// Usage: node scripts/ci/tools-check.js <just> <nextest> <deny>. Exit 0 PASS, 2 ERROR.
"use strict";
const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");
const { oneLine } = require("./gate-lib.js");

// These run no TLS suite and do run on docs-only changes, which must not go red over openssl (D-031, D-033).
const OPENSSL_EXEMPT = new Set(["scope", "t1-verdict", "macos-status"]);

function stop(detail) {
  console.log(`T1-GATE tools-check ERROR ${detail}`);
  process.exit(2);
}

const allowedArchs = (cells) => [...new Set(cells.map((c) => (c.os.endsWith("-arm") ? "arm64" : "x64")))].sort();

// Pure. Is this machine one that `job` may run on? A job the registry does not have is a fault only
// in the T1 graph; elsewhere it is not checked.
function runnerCheck({ job, graph, registry, arch }) {
  const entry = job ? registry.jobs.find((j) => j.id === job) : undefined;
  const name = oneLine(job || "none");
  if (!entry) {
    if (!graph) return { checked: false, fault: null, line: null };
    return { checked: true, fault: `unknown-job ${name}`, line: `runner job=${name} expected=unknown found=${arch}` };
  }
  const allowed = allowedArchs(entry.cells);
  const found = `job=${name} expected=${allowed.join(",")} found=${arch}`;
  return { checked: true, fault: allowed.includes(arch) ? null : `wrong-arch ${found}`, line: `runner ${found}` };
}

// Pure.
const opensslApplies = ({ ci, platform, job }) => Boolean(ci) && platform === "linux" && !OPENSSL_EXEMPT.has(job);

// Uses the helper of the TLS suites, whose null result is what makes them skip.
function opensslFault() {
  try {
    const { makeCaFixture } = require("../../packages/unimatrix/test/helpers/ca-fixture.js");
    const made = makeCaFixture();
    if (!made) return "missing-tool openssl";
    fs.rmSync(made.dir, { recursive: true, force: true });
    return null;
  } catch {
    return "missing-tool openssl";
  }
}

function ver(cmd, args, re) {
  const r = spawnSync(cmd, args, { encoding: "utf8", shell: process.platform === "win32" });
  if (r.error || r.status !== 0) return null;
  const m = re.exec(r.stdout || "");
  return m ? m[1] : null;
}

// Prints every version; returns the names that differ from their pin.
function versionDrift([justV, nextestV, denyV]) {
  const checks = [["just", "just", ["--version"], /just (\S+)/, justV]];
  // Local runs always check all three; CI checks nextest/deny only where provisioned.
  if (process.env.T1_NEXTEST_DENY === "true" || !process.env.CI) {
    checks.push(["cargo-nextest", "cargo", ["nextest", "--version"], /cargo-nextest (\S+)/, nextestV]);
    checks.push(["cargo-deny", "cargo", ["deny", "--version"], /cargo-deny (\S+)/, denyV]);
  }
  const bad = [];
  for (const [name, cmd, args, re, pinned] of checks) {
    const v = ver(cmd, args, re);
    console.log(`${name} installed=${v || "missing"} pinned=${pinned}`);
    if (v !== pinned) bad.push(name);
  }
  return bad;
}

function main() {
  const pins = process.argv.slice(2, 5);
  if (pins.length < 3 || pins.some((p) => !p)) stop("usage missing pinned versions");
  const job = process.env.GITHUB_JOB || "";
  const graph = process.env.T1_GRAPH === "true";
  const faults = []; // in the order that decides the marker

  if (job || graph) {
    let r;
    try {
      const registry = JSON.parse(fs.readFileSync(path.join(__dirname, "t1-registry.json"), "utf8"));
      if (!registry || !Array.isArray(registry.jobs)) throw new Error("no jobs array");
      r = runnerCheck({ job, graph, registry, arch: process.arch });
    } catch (e) {
      stop(`registry ${oneLine(e.message)}`);
    }
    if (r.checked) console.log(r.line);
    if (r.fault) faults.push(r.fault);
  }
  if (opensslApplies({ ci: process.env.CI, platform: process.platform, job })) {
    const fault = opensslFault();
    if (fault) faults.push(fault);
  }
  const drift = versionDrift(pins);
  if (drift.length) faults.push(`version-drift ${drift.join(",")}`);

  console.log(`RUSTUP_TOOLCHAIN=${process.env.RUSTUP_TOOLCHAIN || ""}`);
  console.log(`UNIMATRIX_MODEL_CACHE=${process.env.UNIMATRIX_MODEL_CACHE || ""}`);
  if (faults.length > 1) for (const f of faults) console.log(`fault: ${f}`);
  if (faults.length) stop(faults[0]);
  console.log("T1-GATE tools-check PASS");
}

if (require.main === module) main();

module.exports = { runnerCheck, opensslApplies };
