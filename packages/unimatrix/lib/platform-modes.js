"use strict";

// The one declaration of which modes each platform supports (nan-031 ADR-004).
// Client refusals, test guards and the CI cell check all read it. No requires.
// shim-entry.js keeps its own literal check (trusted set); a test compares the two.
const PLATFORM_MODES = Object.freeze({
  linux: Object.freeze(["local", "remote"]),
  darwin: Object.freeze(["remote"]),
  win32: Object.freeze(["remote"]),
});

/** Whether `platform` supports `mode`. An unlisted platform supports remote only. */
function supportsMode(platform, mode) {
  if (!Object.prototype.hasOwnProperty.call(PLATFORM_MODES, platform)) return mode === "remote";
  return PLATFORM_MODES[platform].includes(mode);
}

module.exports = { PLATFORM_MODES, supportsMode };
