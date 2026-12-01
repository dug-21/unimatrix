#!/usr/bin/env node
// tools-check: installed CI tool versions must equal the justfile pins (ADR-001).
// Usage: node scripts/ci/tools-check.js <just> <nextest> <deny>. Exit 0 PASS, 2 ERROR.
"use strict";
const { spawnSync } = require("child_process");

const [justV, nextestV, denyV] = process.argv.slice(2);
if (!justV || !nextestV || !denyV) {
  console.log("T1-GATE tools-check ERROR usage missing pinned versions");
  process.exit(2);
}

// Local runs always check all three; CI checks nextest/deny only where provisioned.
const full = process.env.T1_NEXTEST_DENY === "true" || !process.env.CI;

function ver(cmd, args, re) {
  const r = spawnSync(cmd, args, { encoding: "utf8", shell: process.platform === "win32" });
  if (r.error || r.status !== 0) return null;
  const m = re.exec(r.stdout || "");
  return m ? m[1] : null;
}

const checks = [["just", "just", ["--version"], /just (\S+)/, justV]];
if (full) {
  checks.push(["cargo-nextest", "cargo", ["nextest", "--version"], /cargo-nextest (\S+)/, nextestV]);
  checks.push(["cargo-deny", "cargo", ["deny", "--version"], /cargo-deny (\S+)/, denyV]);
}

const bad = [];
for (const [name, cmd, args, re, pinned] of checks) {
  const v = ver(cmd, args, re);
  console.log(`${name} installed=${v || "missing"} pinned=${pinned}`);
  if (v !== pinned) bad.push(name);
}
console.log(`RUSTUP_TOOLCHAIN=${process.env.RUSTUP_TOOLCHAIN || ""}`);
console.log(`UNIMATRIX_MODEL_CACHE=${process.env.UNIMATRIX_MODEL_CACHE || ""}`);

if (bad.length) {
  console.log(`T1-GATE tools-check ERROR version-drift ${bad.join(",")}`);
  process.exit(2);
}
console.log("T1-GATE tools-check PASS");
process.exit(0);
