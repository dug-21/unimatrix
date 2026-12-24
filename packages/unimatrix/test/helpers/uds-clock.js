"use strict";

// C9 uds-test-clock (nan-031, ADR-009 #6098). UDS success-path tests race the
// client's real 40 ms deadline (#6066). holdUdsDeadline() makes setTimeout calls
// with the transport's TIMEOUT_MS run at HELD_MS instead; every other delay is
// untouched. Timeout tests do not call it and keep the real constant.
// Spawned clients load this file through NODE_OPTIONS=--require (udsClockEnv).

const { TIMEOUT_MS } = require("../../lib/hook-client/transport-uds");

const HELD_MS = 10000;

function holdUdsDeadline() {
  const original = globalThis.setTimeout;
  const held = function heldSetTimeout(fn, ms, ...args) {
    return original(fn, ms === TIMEOUT_MS ? HELD_MS : ms, ...args);
  };
  Object.defineProperties(held, Object.getOwnPropertyDescriptors(original));
  globalThis.setTimeout = held;
  let restored = false;
  return function restore() {
    if (restored) return;
    if (globalThis.setTimeout !== held) {
      throw new Error("setTimeout was replaced after holdUdsDeadline");
    }
    globalThis.setTimeout = original;
    restored = true;
  };
}

function udsClockEnv(env) {
  const out = Object.assign({}, env);
  const existing = out.NODE_OPTIONS || process.env.NODE_OPTIONS || "";
  const file = __filename.replace(/\\/g, "\\\\").replace(/"/g, '\\"');
  out.NODE_OPTIONS = (existing ? existing + " " : "") + '--require "' + file + '"';
  return out;
}

if (module.parent && module.parent.id === "internal/preload") holdUdsDeadline();

module.exports = { holdUdsDeadline, udsClockEnv, HELD_MS };
