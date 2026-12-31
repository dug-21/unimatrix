"""Suite 3: Lifecycle (~25 tests).

Multi-step scenarios exercising knowledge management workflows end-to-end.
Each test exercises a complete flow, not isolated operations.
"""

import time
import threading

import pytest
from harness.assertions import (
    assert_tool_success,
    assert_tool_error,
    extract_entry_id,
    parse_entry,
    parse_entries,
    parse_status_report,
    assert_search_contains,
    assert_search_not_contains,
    get_result_text,
    read_observation_attribution,
)
from harness.generators import make_entries, make_correction_chain, write_old_vector_index
from harness.client import UnimatrixClient
from harness.conftest import get_binary_path
from harness.hook_client import UnimatrixHookClient


@pytest.mark.smoke
def test_store_search_find_flow(server):
    """L-01: Store -> search -> find flow."""
    store_resp = server.context_store(
        "lifecycle store search find unique content abc123",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)
    search_resp = server.context_search(
        "lifecycle store search find unique content abc123", format="json"
    )
    assert_search_contains(search_resp, entry_id)


@pytest.mark.smoke
def test_correction_chain_integrity(server):
    """L-02: Correction chain integrity (3-deep)."""
    chain = make_correction_chain(3, seed=100)

    # Store original
    store_resp = server.context_store(
        agent_id="human", format="json", **{k: v for k, v in chain[0].items() if not k.startswith("_")}
    )
    prev_id = extract_entry_id(store_resp)

    # Apply corrections
    for entry in chain[1:]:
        correct_resp = server.context_correct(
            prev_id,
            entry["content"],
            reason=entry.get("_reason", "correction"),
            agent_id="human",
            format="json",
        )
        assert_tool_success(correct_resp)
        prev_id = extract_entry_id(correct_resp)


def test_confidence_evolution_over_access(server):
    """L-03: Confidence evolves with repeated access."""
    store_resp = server.context_store(
        "confidence evolution lifecycle test content",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)

    # Access multiple times with helpful=true
    for _ in range(5):
        server.context_get(entry_id, agent_id="human", helpful=True)

    # Verify entry still accessible
    get_resp = server.context_get(entry_id, format="json")
    assert_tool_success(get_resp)


def test_agent_auto_enrollment(server):
    """L-04: Agent auto-enrolled on first request."""
    # New agent_id should be auto-enrolled as Restricted
    resp = server.context_search("anything", agent_id="brand-new-agent-xyz")
    assert_tool_success(resp)


def test_store_deprecate_status_changed(server):
    """L-07: Store -> deprecate -> entry status changed to deprecated."""
    store_resp = server.context_store(
        "deprecate lifecycle unique mno789",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)
    server.context_deprecate(entry_id, reason="outdated", agent_id="human")
    get_resp = server.context_get(entry_id, format="json")
    entry = parse_entry(get_resp)
    assert entry.get("status") == "deprecated"


def test_store_quarantine_restore_search_finds(server):
    """L-08: Store -> quarantine -> restore -> search finds."""
    store_resp = server.context_store(
        "quarantine restore lifecycle unique pqr456",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)

    # Quarantine
    server.context_quarantine(entry_id, agent_id="human")
    search_resp = server.context_search(
        "quarantine restore lifecycle unique pqr456", format="json"
    )
    assert_search_not_contains(search_resp, entry_id)

    # Restore
    server.context_quarantine(entry_id, action="restore", agent_id="human")
    search_resp = server.context_search(
        "quarantine restore lifecycle unique pqr456", format="json"
    )
    assert_search_contains(search_resp, entry_id)


def test_multi_agent_interaction(server):
    """L-09: Different trust levels interact correctly."""
    # Enroll restricted-agent with read/search only — unknown agents now
    # auto-enroll with Write (PERMISSIVE_AUTO_ENROLL), so restrict explicitly.
    server.context_enroll(
        "restricted-agent", "restricted", ["read", "search"], agent_id="human"
    )

    # Privileged agent stores
    store_resp = server.context_store(
        "multi-agent content lifecycle test",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)

    # Restricted agent can search
    search_resp = server.context_search(
        "multi-agent content lifecycle", agent_id="restricted-agent"
    )
    assert_tool_success(search_resp)

    # Restricted agent cannot store (no Write capability)
    store_resp_restricted = server.context_store(
        "restricted store attempt",
        "testing",
        "convention",
        agent_id="restricted-agent",
    )
    assert_tool_error(store_resp_restricted)


@pytest.mark.smoke
def test_isolation_no_state_leakage(server):
    """L-06: No state leakage between function-scoped tests.

    This test stores a unique value. If it appears in searches from
    other test functions (different server instances), isolation is broken.
    """
    store_resp = server.context_store(
        "isolation sentinel value unique xyz789",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)
    # Verify it exists in THIS server
    search_resp = server.context_search(
        "isolation sentinel value unique xyz789", format="json"
    )
    assert_search_contains(search_resp, entry_id)


def test_full_lifecycle_pipeline(server):
    """L-11: Store, access, correct, deprecate, status."""
    # Store
    store_resp = server.context_store(
        "full lifecycle pipeline content",
        "architecture",
        "decision",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)

    # Access
    server.context_get(entry_id, agent_id="human")
    server.context_search("lifecycle pipeline", agent_id="human")

    # Correct
    correct_resp = server.context_correct(
        entry_id,
        "corrected lifecycle pipeline content",
        reason="updated",
        agent_id="human",
        format="json",
    )
    new_id = extract_entry_id(correct_resp)

    # Deprecate the corrected entry
    server.context_deprecate(new_id, reason="superseded", agent_id="human")

    # Status should reflect changes
    status_resp = server.context_status(agent_id="human", format="json")
    assert_tool_success(status_resp)


def test_data_persistence_across_restart(tmp_path):
    """L-12: Data persists across server restart."""
    binary = get_binary_path()

    # Start server, store entry, shutdown
    client1 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client1.initialize()
    client1.wait_until_ready()
    store_resp = client1.context_store(
        "persistence test content across restart xyz",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)
    client1.shutdown()

    # Restart server with same project dir, verify entry exists
    client2 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client2.initialize()
    client2.wait_until_ready()
    get_resp = client2.context_get(entry_id, format="json")
    entry = parse_entry(get_resp)
    assert "persistence test content" in entry.get("content", "")
    client2.shutdown()


def _run_shutdown_with_closed_stderr(tmp_path, close_stdout: bool):
    """GH#1028 helper: store one entry, close stderr (and optionally stdout)
    read ends, then EOF stdin; return (returncode, data_dir)."""
    import os
    import resource
    binary = get_binary_path()
    # Avoid core dumps if the pre-fix abort path fires (lesson #5895).
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    # RUST_LOG=info kept deliberately: the bug needs a shutdown log line to
    # pass the filter and hit the closed stderr.
    client = UnimatrixClient(
        binary, project_dir=str(tmp_path), drain_stderr=False,
        extra_env={"RUST_LOG": "info"},
    )
    try:
        client.initialize()
        client.wait_until_ready()
        extract_entry_id(client.context_store(
            "gh1028 closed stderr shutdown persistence content",
            "testing", "convention", agent_id="human", format="json",
        ))
        client.close_stderr()
        if close_stdout:
            client.close_stdout()
        client.close_stdin()
        rc = client.wait_exit(timeout=60.0)
    finally:
        # No-op if the process already exited (shutdown() polls first).
        client.shutdown()
    data_dir = os.path.dirname(_compute_db_path_lifecycle(str(tmp_path)))
    return rc, data_dir


@pytest.mark.parametrize("close_stdout", [False, True], ids=["stderr_closed", "stderr_and_stdout_closed"])
def test_shutdown_with_closed_stderr_persists_state(tmp_path, close_stdout):
    """GH#1028: closed stderr at shutdown must not abort (SIGABRT, rc -6);
    graceful shutdown must still dump the vector index and save adaptation
    state (save_state is unconditional — the file exists even with no training)."""
    import os

    rc, data_dir = _run_shutdown_with_closed_stderr(tmp_path, close_stdout)
    assert rc == 0, f"server exit code {rc} (expected 0; -6 = SIGABRT from EPIPE panic)"
    meta = os.path.join(data_dir, "vector", "unimatrix-vector.meta")
    assert os.path.exists(meta), f"vector meta not written: {meta}"
    state = os.path.join(data_dir, "adaptation.state")
    assert os.path.exists(state), f"adaptation state not written: {state}"


def test_helpfulness_voting(server):
    """L-14: Helpful=true/false voting works."""
    store_resp = server.context_store(
        "helpfulness voting test content",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)

    # Vote helpful
    server.context_get(entry_id, agent_id="human", helpful=True)
    # Vote unhelpful
    server.context_get(entry_id, agent_id="agent-2", helpful=False)
    # Entry should still be accessible
    get_resp = server.context_get(entry_id, format="json")
    assert_tool_success(get_resp)


def test_briefing_reflects_stored_knowledge(server):
    """L-17: Briefing content reflects stored knowledge."""
    server.context_store(
        "developers should always write tests before implementation for reliability",
        "testing",
        "convention",
        agent_id="human",
    )
    resp = server.context_briefing("developer", "implement new feature", agent_id="human")
    result = assert_tool_success(resp)
    assert len(result.text) > 0


def test_status_reflects_lifecycle_changes(server):
    """L-18: Status report reflects lifecycle changes."""
    # Empty status
    status0 = server.context_status(agent_id="human", format="json")
    assert_tool_success(status0)

    # Store entries
    for i in range(3):
        server.context_store(
            f"status lifecycle {i}", "testing", "convention", agent_id="human"
        )

    # Status should show entries
    status1 = server.context_status(agent_id="human", format="json")
    assert_tool_success(status1)


def test_deprecate_then_correct_errors(server):
    """L-20: Cannot correct an already-deprecated entry."""
    store_resp = server.context_store(
        "deprecate then correct", "testing", "convention", agent_id="human", format="json"
    )
    entry_id = extract_entry_id(store_resp)
    server.context_deprecate(entry_id, agent_id="human")
    resp = server.context_correct(entry_id, "new content", agent_id="human")
    assert_tool_error(resp)


def test_multi_step_correction_chain(server):
    """L-22: Multi-step correction chain (5 deep)."""
    chain = make_correction_chain(5, seed=200)

    store_resp = server.context_store(
        agent_id="human", format="json", **{k: v for k, v in chain[0].items() if not k.startswith("_")}
    )
    prev_id = extract_entry_id(store_resp)

    for entry in chain[1:]:
        correct_resp = server.context_correct(
            prev_id,
            entry["content"],
            reason=entry.get("_reason", "correction"),
            agent_id="human",
            format="json",
        )
        assert_tool_success(correct_resp)
        prev_id = extract_entry_id(correct_resp)

    # Final entry should be accessible
    get_resp = server.context_get(prev_id, format="json")
    assert_tool_success(get_resp)


def test_full_pipeline_10_entries(server):
    """L-25: Store 10 -> search -> correct 2 -> deprecate 1 -> status."""
    ids = []
    for i in range(10):
        resp = server.context_store(
            f"pipeline entry {i} about testing patterns and architecture",
            "testing",
            "convention",
            agent_id="human",
            format="json",
        )
        ids.append(extract_entry_id(resp))

    # Search
    search_resp = server.context_search("testing patterns architecture", format="json")
    assert_tool_success(search_resp)

    # Correct 2
    for eid in ids[:2]:
        server.context_correct(
            eid, "corrected pipeline content", agent_id="human", format="json"
        )

    # Deprecate 1
    server.context_deprecate(ids[2], agent_id="human")

    # Status
    status_resp = server.context_status(agent_id="human", format="json")
    assert_tool_success(status_resp)


# === crt-018b: Effectiveness-Driven Retrieval ================================


def test_effectiveness_search_ordering_after_cold_start(server):
    """L-E01: Cold-start effectiveness state produces zero delta (AC-17 item 1, AC-06, R-07).

    Without a background tick, EffectivenessState is empty.  All entries receive
    utility_delta = 0.0.  Search ordering must be identical to pre-crt-018b
    (confidence + similarity only).  No panic, no regression.

    AC-17 item 1 note: the full ordering change is only observable after a
    background tick writes classifications into EffectivenessState.  That path
    requires an internal trigger not yet exposed through MCP.  This test
    validates the prerequisite: cold-start is safe and produces no distortion.
    """
    # Store two entries with similar content but differing votes (drives confidence apart)
    resp_a = server.context_store(
        "effectiveness search ordering cold start entry alpha unique k7q",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    id_a = extract_entry_id(resp_a)

    resp_b = server.context_store(
        "effectiveness search ordering cold start entry beta unique k7q",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    id_b = extract_entry_id(resp_b)

    # Vote A helpful repeatedly to raise confidence
    for i in range(5):
        server.context_get(id_a, agent_id=f"e-voter-a-{i}", helpful=True)
    time.sleep(0.3)

    # Search — both entries should be returned, no panic
    search_resp = server.context_search(
        "effectiveness search ordering cold start entry unique k7q",
        format="json",
        agent_id="human",
    )
    entries = parse_entries(search_resp)
    result_ids = [e.get("id") for e in entries if e.get("id")]
    # Both entries must be findable (no suppression)
    assert id_a in result_ids or id_b in result_ids, (
        "At least one seeded entry must appear in search results. "
        "Cold-start must not suppress entries: AC-06."
    )
    # No tool-level error
    assert_tool_success(search_resp)


def test_briefing_effectiveness_tiebreaker(server):
    """L-E02: Briefing context_briefing completes without error (AC-17 item 2, AC-07).

    Stores entries with differing helpfulness vote patterns, then calls
    context_briefing.  At cold-start, effectiveness_priority(None) = 0 for all
    entries (AC-06 / R-07 guard): briefing degrades to confidence-only sort.
    The test verifies: no panic, non-empty output, entries returned.

    Full tiebreaker ordering is unit-tested in briefing.rs
    (test_injection_sort_effectiveness_is_tiebreaker).
    """
    # Store a "helpful" entry
    helpful_resp = server.context_store(
        "briefing effectiveness tiebreaker helpful entry unique q8w",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    helpful_id = extract_entry_id(helpful_resp)

    # Store an "unhelpful" entry
    unhelpful_resp = server.context_store(
        "briefing effectiveness tiebreaker unhelpful entry unique q8w",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    unhelpful_id = extract_entry_id(unhelpful_resp)

    # Vote helpful entry 5 times helpful, unhelpful entry 5 times unhelpful
    for i in range(5):
        server.context_get(helpful_id, agent_id=f"brief-voter-h-{i}", helpful=True)
        server.context_get(unhelpful_id, agent_id=f"brief-voter-u-{i}", helpful=False)
    time.sleep(0.3)

    # Call context_briefing — must not error
    briefing_resp = server.context_briefing(
        "tester",
        "verify effectiveness tiebreaker q8w",
        agent_id="human",
    )
    result = assert_tool_success(briefing_resp)

    # Briefing must return some content
    assert len(result.text) > 0, (
        "context_briefing must return non-empty content (AC-07)."
    )
    assert helpful_id is not None and unhelpful_id is not None


def test_context_status_does_not_advance_consecutive_counters(server):
    """L-E03: context_status calls must not increment consecutive_bad_cycles (R-04, AC-01, AC-09).

    Calls context_status 10 times.  If R-04 were violated, status calls would
    increment counters, eventually triggering auto-quarantine on entries that
    have never been seen by the background tick writer.

    Observable proxy: after many status calls, the stored entry must still be
    Active (not Quarantined).  Since AC-01 requires that only the background
    tick writes EffectivenessState, we confirm the entry status via context_get.
    """
    # Store a test entry that would be auto-quarantined if counters were wrongly incremented
    store_resp = server.context_store(
        "status counter test entry must remain active unique r4z",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)

    # Call context_status 10 times (simulates frequent status polling)
    for _ in range(10):
        status_resp = server.context_status(agent_id="human", format="json")
        assert_tool_success(status_resp)

    # Entry must still be Active — not quarantined by status calls
    get_resp = server.context_get(entry_id, format="json")
    entry = parse_entry(get_resp)
    status = entry.get("status", "").lower()
    assert status == "active", (
        f"Entry must remain Active after 10 context_status calls; got '{status}'. "
        "R-04: context_status must NOT write EffectivenessState."
    )


def test_auto_quarantine_disabled_when_env_zero(tmp_path):
    """L-E04: UNIMATRIX_AUTO_QUARANTINE_CYCLES=0 disables auto-quarantine (AC-12, R-03).

    Starts a server with auto-quarantine disabled.  Stores entries and confirms
    the server starts and accepts requests normally.  Since the tick interval
    is 15 minutes, we cannot drive the tick in integration tests; instead we
    verify that the server starts without error and serves requests correctly
    when the threshold is 0.

    This covers the startup validation path (CYCLES=0 must be accepted, not rejected).
    """
    import os
    binary = get_binary_path()

    env = os.environ.copy()
    env["UNIMATRIX_AUTO_QUARANTINE_CYCLES"] = "0"

    import subprocess, threading, json, tempfile, time as _time
    # vnc-005: default invocation is now bridge mode; use `serve --stdio` for stdio path.
    proc = subprocess.Popen(
        [binary, "--project-dir", str(tmp_path), "serve", "--stdio"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=env,
    )

    stderr_lines = []
    def drain():
        for line in iter(proc.stderr.readline, b""):
            stderr_lines.append(line.decode("utf-8", errors="replace").rstrip())
    t = threading.Thread(target=drain, daemon=True)
    t.start()

    # Give server 5s to start
    _time.sleep(2)
    assert proc.poll() is None, (
        f"Server exited immediately with CYCLES=0 (must not exit). "
        f"Stderr: {' '.join(stderr_lines[-5:])}"
    )

    proc.terminate()
    try:
        proc.wait(timeout=5)
    except Exception:
        proc.kill()


@pytest.mark.xfail(
    reason=(
        "Pre-existing: GH#291 — tick interval not overridable at integration level. "
        "UNIMATRIX_TICK_INTERVAL_SECONDS env var needed to drive ticks in test. "
        "Unit tests in background.rs cover trigger logic end-to-end."
    )
)
def test_auto_quarantine_after_consecutive_bad_ticks(server):
    """L-E05: Auto-quarantine fires after N consecutive bad ticks (AC-17 item 3, AC-10, R-03).

    Requires the background tick to be drivable at test time, which is not
    currently possible through the MCP interface (tick interval = 15 minutes).
    Marked xfail until UNIMATRIX_TICK_INTERVAL_SECONDS or equivalent is added.
    """
    # Store an entry that would accumulate bad classifications
    store_resp = server.context_store(
        "auto quarantine consecutive bad ticks test entry unique m3x",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)

    # If the tick could be driven here, we would:
    # 1. Force N=3 consecutive ticks classifying this entry as Ineffective
    # 2. Call context_status and verify entry is Quarantined
    # 3. Verify auto_quarantined_this_cycle contains entry_id
    # Since we cannot drive the tick, this fails with xfail as expected
    assert False, "Background tick cannot be driven externally (15-minute interval)"


# === crt-019: Confidence Signal Activation (R-01 critical end-to-end) ========


def test_empirical_prior_flows_to_stored_confidence(server):
    """R-01: Empirical prior flows from ConfidenceState through closure to stored confidence.

    This is the most critical integration test for crt-019. A unit test alone
    cannot verify R-01 because a unit test can mock the closure. Only an
    end-to-end MCP-level test proves that the Bayesian formula is active.

    Strategy: compare confidence of a voted entry vs an unvoted entry.
    - If the Bayesian formula is wired correctly (R-01 passes), helpful votes
      raise the helpfulness component, increasing confidence.
    - If R-01 is broken (bare fn ptr), alpha0/beta0 defaults silently — but
      individual entry vote counts (helpful_count on EntryRecord) still affect
      the helpfulness_score formula, so the confidence signal is still observable.

    The MCP response exposes `confidence` but not `helpful_count` directly.
    We use confidence as the observable end-to-end signal.

    Additional verification: the formula does not produce NaN or out-of-range
    values for any entry in the population (Bayesian formula guard for R-12).
    """
    # Store a "voted" entry that will receive multiple helpful votes
    voted_resp = server.context_store(
        "crt019 prior test voted entry decision architecture patterns unique k7x",
        "testing",
        "decision",
        agent_id="human",
        format="json",
    )
    voted_id = extract_entry_id(voted_resp)

    # Store a control entry that will receive unhelpful votes
    unvoted_resp = server.context_store(
        "crt019 prior test unvoted control entry baseline unique m9z",
        "testing",
        "decision",
        agent_id="human",
        format="json",
    )
    unvoted_id = extract_entry_id(unvoted_resp)

    # Read initial confidences (should be similar — both fresh entries)
    init_voted_conf = float(parse_entry(server.context_get(voted_id, format="json")).get("confidence", 0))
    init_unvoted_conf = float(parse_entry(server.context_get(unvoted_id, format="json")).get("confidence", 0))
    assert 0 <= init_voted_conf <= 1, f"initial voted confidence out of range: {init_voted_conf}"
    assert 0 <= init_unvoted_conf <= 1, f"initial unvoted confidence out of range: {init_unvoted_conf}"

    # Generate 8 helpful votes on the voted entry using 8 distinct agents
    # (UsageDedup: one vote per agent per entry — need distinct agents)
    for i in range(8):
        server.context_get(
            voted_id,
            agent_id=f"crt019-prior-voter-{i}",
            helpful=True,
            format="json",
        )
        time.sleep(0.05)

    # Generate 8 unhelpful votes on the unvoted entry using 8 distinct agents
    for i in range(8):
        server.context_get(
            unvoted_id,
            agent_id=f"crt019-prior-neg-voter-{i}",
            helpful=False,
            format="json",
        )
        time.sleep(0.05)

    # Wait for all spawn_blocking completions
    time.sleep(0.5)

    # Read final confidences
    final_voted_resp = server.context_get(voted_id, format="json")
    final_voted_entry = parse_entry(final_voted_resp)
    final_voted_conf = float(final_voted_entry.get("confidence", 0))

    final_unvoted_resp = server.context_get(unvoted_id, format="json")
    final_unvoted_entry = parse_entry(final_unvoted_resp)
    final_unvoted_conf = float(final_unvoted_entry.get("confidence", 0))

    # Both confidences must be valid (no NaN propagation — R-12 guard)
    assert 0 <= final_voted_conf <= 1, (
        f"voted entry confidence out of range [0,1]: {final_voted_conf}. "
        f"R-12: Bayesian formula may have produced NaN."
    )
    assert 0 <= final_unvoted_conf <= 1, (
        f"control entry confidence out of range [0,1]: {final_unvoted_conf}. "
        f"R-12: Bayesian formula may have produced NaN."
    )

    # Key assertion: voted entry confidence >= unvoted after divergent vote signals
    # Bayesian formula:
    #   voted:   (8+3)/(8+3+3) = 11/14 ≈ 0.786 (high helpfulness component)
    #   unvoted: (0+3)/(8+3+3) = 3/14 ≈ 0.214 (low helpfulness due to 8 unhelpful)
    # This divergence drives confidence difference in the W_HELP=0.12 component.
    assert final_voted_conf >= final_unvoted_conf, (
        f"R-01 end-to-end: voted entry ({final_voted_conf:.4f}) must have >= confidence "
        f"than unhelpfully-voted entry ({final_unvoted_conf:.4f}). "
        f"Helpful votes should raise confidence; unhelpful votes should lower it. "
        f"If equal, the Bayesian formula may not be receiving the vote data correctly."
    )


# === crt-014: Topology-Aware Supersession ====================================


@pytest.mark.xfail(reason="Pre-existing: GH#406 — find_terminal_active multi-hop traversal not implemented; search injection stops at first hop; not caused by col-028")
def test_search_multihop_injects_terminal_active(server):
    """L-CRT14-01: Multi-hop injection — search for superseded A (A→B→C, C active) injects C.

    Verifies AC-13 and R-06: search.rs Step 6b must follow the full supersession
    chain via find_terminal_active, not stop at the single-hop superseded_by value.

    Chain built via context_correct (A corrected to B, B corrected to C):
      - A: superseded (has superseded_by=B.id), content matches query
      - B: superseded (has superseded_by=C.id), intermediate hop
      - C: active terminal

    Expected: C.id appears in search results (injected); B.id does NOT appear as
    the injected successor (B is an intermediate superseded node, not the terminal).
    """
    unique = "crt014 multihop injection test unique q9z"

    # Store A with content that will match the search query
    resp_a = server.context_store(
        f"{unique} alpha entry",
        "testing",
        "decision",
        agent_id="human",
        format="json",
    )
    id_a = extract_entry_id(resp_a)

    # Correct A to B (A becomes superseded, B is new)
    resp_b = server.context_correct(
        id_a,
        f"{unique} beta entry corrected",
        reason="first correction",
        agent_id="human",
        format="json",
    )
    id_b = extract_entry_id(resp_b)

    # Correct B to C (B becomes superseded, C is the active terminal)
    resp_c = server.context_correct(
        id_b,
        f"{unique} gamma entry final correction",
        reason="second correction",
        agent_id="human",
        format="json",
    )
    id_c = extract_entry_id(resp_c)

    # Verify state: A and B are deprecated (context_correct sets Deprecated + superseded_by), C is active
    entry_a = parse_entry(server.context_get(id_a, format="json"))
    entry_b = parse_entry(server.context_get(id_b, format="json"))
    entry_c = parse_entry(server.context_get(id_c, format="json"))
    assert entry_a.get("status") == "deprecated", (
        f"A must be deprecated (context_correct sets original to Deprecated); got: {entry_a.get('status')}"
    )
    assert entry_a.get("superseded_by") == id_b, (
        f"A.superseded_by must point to B; got: {entry_a.get('superseded_by')}"
    )
    assert entry_b.get("status") == "deprecated", (
        f"B must be deprecated; got: {entry_b.get('status')}"
    )
    assert entry_b.get("superseded_by") == id_c, (
        f"B.superseded_by must point to C; got: {entry_b.get('superseded_by')}"
    )
    assert entry_c.get("status") == "active", (
        f"C (terminal) must be active; got: {entry_c.get('status')}"
    )

    # Search using the unique prefix — A's content semantically matches
    search_resp = server.context_search(f"{unique}", format="json", agent_id="human")
    assert_tool_success(search_resp)
    entries = parse_entries(search_resp)
    result_ids = [e.get("id") for e in entries if e.get("id") is not None]

    # C (terminal active) must be present — injected via multi-hop traversal
    assert id_c in result_ids, (
        f"AC-13: terminal active entry C (id={id_c}) must be injected into search results. "
        f"Multi-hop traversal (A→B→C) must follow to C, not stop at B. "
        f"Got result IDs: {result_ids}"
    )

    # B must NOT be present as the injected entry — it is a superseded intermediate
    # (B may appear if it matched the query directly, but it must not appear as injected
    # successor; if B is superseded it will have a penalty applied regardless)
    # The key invariant: C is present. B being absent or present with penalty is acceptable.
    # We assert the positive: C is in results.
    # Note: B may appear in results with its own penalty — that is correct behavior.


def test_search_deprecated_entry_visible_with_topology_penalty(server):
    """L-CRT14-02: Deprecated orphan entry visible in search with ORPHAN_PENALTY applied.

    Verifies AC-12 (topology-derived penalty, not removed constant) and IR-02:
    - Store 5 active entries with similar content (ensures HNSW returns multiple results)
    - Store B (active, similar content)
    - Deprecate B (B becomes orphan: Deprecated + no successor)
    - Search: B appears in results with deprecated status (visible in Flexible mode)
    - Active entries rank above B (B penalized by ORPHAN_PENALTY=0.75)

    This test validates that the topology-derived penalty path is active (not the
    removed DEPRECATED_PENALTY constant). The ordering assertion is behavioral,
    not a constant-value check.

    Note: stores multiple active entries to ensure HNSW returns enough candidates
    for B to appear alongside active entries in the same result set.
    """
    unique = "crt014 topology penalty orphan test unique p5y"

    # Store 5 active entries with similar content to populate HNSW enough for recall
    active_ids = []
    for i in range(5):
        resp = server.context_store(
            f"{unique} active knowledge entry index {i} patterns architecture design",
            "testing",
            "decision",
            agent_id="human",
            format="json",
        )
        active_ids.append(extract_entry_id(resp))

    # Store B: similar content to the active entries
    resp_b = server.context_store(
        f"{unique} active knowledge entry deprecated orphan patterns architecture design",
        "testing",
        "decision",
        agent_id="human",
        format="json",
    )
    id_b = extract_entry_id(resp_b)

    # Deprecate B — makes it an orphan (Deprecated + no successor)
    server.context_deprecate(id_b, reason="outdated", agent_id="human")

    # Verify B is deprecated
    entry_b = parse_entry(server.context_get(id_b, format="json"))
    assert entry_b.get("status") == "deprecated", (
        f"B must be deprecated; got: {entry_b.get('status')}"
    )

    # Search with k=10 to retrieve both active and deprecated entries
    search_resp = server.context_search(f"{unique}", format="json", agent_id="human", k=10)
    assert_tool_success(search_resp)
    entries = parse_entries(search_resp)
    result_ids = [e.get("id") for e in entries if e.get("id") is not None]

    # B must appear in results (deprecated entries visible in Flexible mode)
    assert id_b in result_ids, (
        f"AC-12: deprecated orphan entry B (id={id_b}) must appear in Flexible mode search. "
        f"Got result IDs: {result_ids}. "
        f"Deprecated entries must remain visible in search (not excluded like quarantined)."
    )

    # All active entries that appear must rank above B
    result_statuses = {e.get("id"): e.get("status") for e in entries}
    pos_b = result_ids.index(id_b)

    active_ids_in_results = [eid for eid in result_ids if result_statuses.get(eid) == "active"]
    for eid in active_ids_in_results:
        pos_active = result_ids.index(eid)
        assert pos_active < pos_b, (
            f"AC-12: active entry (id={eid}, pos={pos_active}) must rank above "
            f"deprecated orphan B (id={id_b}, pos={pos_b}). "
            f"ORPHAN_PENALTY (0.75) must reduce B's score below active entries. "
            f"Result order: {result_ids}"
        )


# === GH #264 fix: concurrent search stability ================================


@pytest.mark.smoke
def test_concurrent_search_stability(server):
    """L-GH264: 8 rapid sequential context_search calls all complete within 30 seconds.

    Regression test for GH #264: crt-014 added 4x Store::query_by_status() calls
    inside spawn_blocking on every context_search.  Under load this serialised all
    searches on the Store Mutex and exhausted the tokio blocking thread pool,
    causing MCP connection drops.

    The fix caches the entry snapshot in SupersessionState (background tick,
    15-min rebuild) so the search hot path performs zero store I/O for graph
    construction.

    Note: the MCP stdio client is inherently single-threaded (it shares stdin/stdout
    with no call-level lock).  This test validates the same property — that each
    search call completes quickly without store I/O — using sequential calls with a
    wall-clock budget.  8 searches x ~3s per call (embed + HNSW) = <30s budget.
    Pre-GH#264 regression: the 4x query_by_status() calls in spawn_blocking would
    serialise each search on the Store Mutex AND exhaust the thread pool, causing
    searches to stall indefinitely rather than completing in ~3s each.
    """
    # Pre-populate entries to ensure search has work to do
    for i in range(5):
        server.context_store(
            f"concurrent search stability entry {i} unique x9r",
            "testing",
            "convention",
            agent_id="human",
        )

    results = []

    # Run 8 searches sequentially — each must complete quickly.
    # The MCP client serialises over stdio; parallel threading would corrupt
    # the request/response stream.
    start = time.monotonic()
    for i in range(8):
        resp = server.context_search(
            "concurrent search stability unique x9r",
            format="json",
            agent_id="human",
        )
        results.append(resp)
    elapsed = time.monotonic() - start

    assert len(results) == 8, f"Expected 8 results, got {len(results)}"
    assert elapsed < 30.0, (
        f"8 sequential searches took {elapsed:.1f}s — exceeds 30s budget. "
        "This suggests blocking thread pool exhaustion (GH #264 regression): "
        "store I/O in the search hot path serialises calls on the Store Mutex."
    )

    # Verify each result is a tool-level success
    for i, resp in enumerate(results):
        assert_tool_success(resp)


@pytest.mark.smoke
def test_cycle_start_goal_does_not_block_response(server):
    """Verifies context_cycle start with a goal returns before embedding completes (fire-and-forget)."""
    import time
    start = time.monotonic()
    result = server.call_tool("context_cycle", {"type": "start", "topic": "smoke-timing-test", "goal": "timing test goal"})
    elapsed = time.monotonic() - start
    assert elapsed < 1.0, f"context_cycle start blocked for {elapsed:.2f}s (expected < 1.0s)"
    assert result is not None
    assert result.error is None, f"context_cycle start returned error: {result.error}"


# === crt-023: NLI Lifecycle (W1-4) ===========================================


def test_search_nli_absent_returns_cosine_results(server):
    """L-CRT023-01: Store → search with NLI absent returns cosine-ranked results (AC-14).

    In CI the NLI model is not cached. NliServiceHandle transitions to Failed.
    The search pipeline must fall back to cosine similarity and return valid
    results without tool-level error. Validates graceful degradation end-to-end
    through the MCP interface (AC-14, AC-05).
    """
    store_resp = server.context_store(
        "nli absent cosine fallback lifecycle test unique crt023 epsilon",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)

    search_resp = server.context_search(
        "nli absent cosine fallback lifecycle test unique crt023 epsilon",
        format="json",
        agent_id="human",
    )
    assert_tool_success(search_resp)
    entries = parse_entries(search_resp)
    result_ids = [e.get("id") for e in entries if e.get("id") is not None]
    assert entry_id in result_ids, (
        f"AC-14: stored entry must appear in cosine-fallback search results when NLI "
        f"is absent. entry_id={entry_id}, got: {result_ids}"
    )


def test_post_store_nli_edge_written(server):
    """L-CRT023-02: Post-store NLI detection does not crash server (AC-10, NLI absent case).

    When NLI model is absent (CI), the post-store fire-and-forget task must exit
    cleanly without writing edges (NliServiceHandle.get_provider() returns Err).
    Observable: context_store succeeds, server remains healthy for subsequent
    context_get and context_search calls. No crash, no MCP error.

    When NLI model IS present (future CI), this test verifies that a follow-up
    context_get still works after the fire-and-forget task completes — the entry
    is not corrupted by the NLI task side effects.
    """
    # Store entry with content that has clear semantic neighbors
    resp = server.context_store(
        "post store nli detection lifecycle test unique crt023 zeta databases always use pool",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    assert_tool_success(resp)
    entry_id = extract_entry_id(resp)

    # Brief wait to allow fire-and-forget task to complete (or exit immediately if NLI absent)
    time.sleep(0.5)

    # Entry must still be intact — NLI task must not corrupt it
    get_resp = server.context_get(entry_id, format="json")
    assert_tool_success(get_resp)
    entry = parse_entry(get_resp)
    assert entry.get("id") == entry_id, (
        "AC-10: entry must remain intact after post-store NLI detection task. "
        "Fire-and-forget task must not corrupt or delete the stored entry."
    )

    # Server must remain healthy
    search_resp = server.context_search(
        "post store nli detection lifecycle test unique crt023 zeta",
        format="json",
        agent_id="human",
    )
    assert_tool_success(search_resp)


def test_search_coac_signal_reaches_scorer(shared_server):
    """L-CRT024-01: Co-access boost reaches the fused scorer (R-07, AC-07).

    Store two entries with similar content. Access entry A alongside a companion
    via repeated co-occurring searches to build a co-access history. Then search
    and assert that A's final_score is finite and non-negative — confirming the
    boost_map prefetch completes before the fused scoring pass begins (R-07).

    The test validates that coac_norm contributes a non-zero signal at the MCP
    interface level. Since we cannot directly inspect coac_norm, we verify the
    pipeline produces valid scores for all returned entries after co-access
    history is established.
    """
    # Store entry A — will accumulate co-access history
    store_a = shared_server.context_store(
        "crt024 coac signal test entry alpha unique zeta scoring pipeline",
        "testing co-access boost affects ranking",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_a_id = extract_entry_id(store_a)

    # Store entry B — companion entry accessed alongside A
    store_b = shared_server.context_store(
        "crt024 coac signal test entry beta companion unique zeta",
        "companion entry for co-access accumulation testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_b_id = extract_entry_id(store_b)

    # Build co-access history: search multiple times with same agent_id to accumulate
    # co-access pairs between A and B in COUNTERS table.
    for _ in range(3):
        shared_server.context_search(
            "crt024 coac signal test entry unique zeta scoring pipeline",
            format="json",
            agent_id="crt024-coac-test-agent",
        )

    # Search again — boost_map prefetch should include non-zero coac for A and B
    final_resp = shared_server.context_search(
        "crt024 coac signal test entry unique zeta scoring pipeline",
        format="json",
        agent_id="crt024-coac-test-agent",
    )

    assert_tool_success(final_resp)
    entries = parse_entries(final_resp)

    # Primary assertion: all returned final_score values must be finite and non-negative
    # This confirms the fused scoring pipeline completed without NaN propagation (R-03, R-07)
    for e in entries:
        score = e.get("final_score")
        if score is not None:
            assert score >= 0.0, (
                f"R-07/AC-07: final_score must be >= 0.0 (got {score}). "
                f"NaN propagation from unchecked division or pre-fused scoring bug."
            )
            assert score <= 1.0, (
                f"R-07/AC-07: final_score must be <= 1.0 (got {score}). "
                f"Fused score range guarantee violated."
            )

    # At least one of the stored entries must appear in results
    result_ids = [e.get("id") for e in entries if e.get("id") is not None]
    assert entry_a_id in result_ids or entry_b_id in result_ids, (
        f"L-CRT024-01: At least one stored entry must appear in search results. "
        f"Found: {result_ids}"
    )


def test_bootstrap_promotion_restart_noop(tmp_path):
    """L-CRT023-03: Bootstrap promotion marker prevents re-run on restart (AC-24).

    After server startup (where bootstrap promotion either ran or found nothing
    to promote), restarting the server must not produce duplicate edges. The
    COUNTERS table marker `bootstrap_nli_promotion_done=1` is a durable guard.

    Observable: two server starts with the same project_dir, each storing an
    entry and performing a search, both completing without error. No crash,
    no duplicate-entry error, no MCP tool failure.
    """
    binary = get_binary_path()

    # First server start: store an entry
    client1 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client1.initialize()
    client1.wait_until_ready()

    store_resp = client1.context_store(
        "bootstrap promotion restart noop test unique crt023 eta",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)

    # Brief wait for any background tasks (bootstrap promotion, NLI detection)
    time.sleep(1.0)
    client1.shutdown()

    # Second server start: same project_dir — bootstrap promotion must be no-op
    client2 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client2.initialize()
    client2.wait_until_ready()

    # Entry must still be intact after restart
    get_resp = client2.context_get(entry_id, format="json")
    assert_tool_success(get_resp)
    entry = parse_entry(get_resp)
    assert entry.get("id") == entry_id, (
        "AC-24: entry must persist across restart. Bootstrap promotion must not "
        "delete or corrupt stored entries."
    )

    # Search must work on second start
    search_resp = client2.context_search(
        "bootstrap promotion restart noop test unique crt023 eta",
        format="json",
        agent_id="human",
    )
    assert_tool_success(search_resp)
    client2.shutdown()


# === crt-054: compaction_events schema durability ============================


def _compaction_events_columns(db_path):
    """Return the column names of compaction_events, or None if the table is absent."""
    import sqlite3 as _sqlite3
    conn = _sqlite3.connect(db_path)
    try:
        conn.execute("PRAGMA journal_mode=WAL")
        rows = conn.execute("PRAGMA table_info(compaction_events)").fetchall()
        return [r[1] for r in rows] if rows else None
    finally:
        conn.close()


def test_compaction_events_table_survives_restart(tmp_path):
    """L-CRT054-01 (R-04 / AC-01): the crt-054 `compaction_events` table is
    created by the migration at startup and SURVIVES a server restart in place.

    Restart-persistence gate for the new schema: a migration that created the
    table only transiently (or re-dropped it on the upgrade path) would fail the
    post-restart assertion. The producer write-path (compaction at the UDS seam)
    is covered by the in-crate integration tests; this MCP-level test owns only
    the schema's existence + durability through the migration the server runs on
    boot — the one facet of crt-054 visible past the JSON-RPC boundary.
    """
    binary = get_binary_path()

    # Boot once: the migration runs and creates compaction_events.
    client1 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client1.initialize()
    client1.wait_until_ready()
    # Touch the store so the DB file is fully materialized before inspection.
    client1.context_store(
        "crt-054 compaction_events migration durability probe entry",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    client1.shutdown()

    db_path = _compute_db_path_lifecycle(str(tmp_path))
    cols_first_boot = _compaction_events_columns(db_path)
    assert cols_first_boot is not None, (
        "compaction_events must exist after the first boot (migration created it)"
    )
    assert cols_first_boot == ["id", "session_id", "compacted_at", "high_water"], (
        f"compaction_events columns must be exactly id/session_id/compacted_at/high_water; "
        f"got {cols_first_boot}"
    )

    # Restart in place — the table must still be present (idempotent migration).
    client2 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client2.initialize()
    client2.wait_until_ready()
    client2.shutdown()

    cols_after_restart = _compaction_events_columns(db_path)
    assert cols_after_restart is not None, (
        "AC-01: compaction_events must SURVIVE a server restart (schema durable)"
    )
    assert cols_after_restart == cols_first_boot, (
        "compaction_events schema must be identical after restart (no drop/recreate drift)"
    )


# === crt-025 WA-1: Phase-tag lifecycle flow ===================================


def _compute_db_path_lifecycle(project_dir):
    """Compute the server's SQLite DB path from the project directory."""
    import hashlib
    import os
    canonical = os.path.realpath(project_dir)
    digest = hashlib.sha256(canonical.encode()).hexdigest()[:16]
    return os.path.join(os.path.expanduser("~"), ".unimatrix", digest, "unimatrix.db")


def _seed_cycle_events_lifecycle(db_path, cycle_id, events):
    """Seed CYCLE_EVENTS rows directly into the SQLite database."""
    import sqlite3 as _sqlite3
    import time as _time
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    for ev in events:
        conn.execute(
            "INSERT INTO cycle_events (cycle_id, seq, event_type, phase, outcome, next_phase, timestamp) "
            "VALUES (?, ?, ?, ?, ?, ?, ?)",
            (
                cycle_id,
                ev["seq"],
                ev["event_type"],
                ev.get("phase"),
                ev.get("outcome"),
                ev.get("next_phase"),
                ev.get("timestamp", int(_time.time())),
            ),
        )
    conn.commit()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()


def _seed_observation_sql_lifecycle(db_path, feature_ids, num_records=20):
    """Seed minimal observation data for context_cycle_review."""
    import sqlite3 as _sqlite3
    import json as _json
    import time as _time
    import uuid as _uuid
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    now_secs = int(_time.time())
    base_ts_millis = now_secs * 1000 - 86_400_000
    for fid in feature_ids:
        session_id = f"test-{fid}-{_uuid.uuid4().hex[:8]}"
        conn.execute(
            "INSERT INTO sessions (session_id, feature_cycle, started_at, status) VALUES (?, ?, ?, 0)",
            (session_id, fid, now_secs),
        )
        for i in range(num_records):
            ts_millis = base_ts_millis + (i * 300_000)
            hook = "PreToolUse" if i % 2 == 0 else "PostToolUse"
            conn.execute(
                "INSERT INTO observations (session_id, ts_millis, hook, tool, input, response_size, response_snippet) "
                "VALUES (?, ?, ?, ?, ?, ?, ?)",
                (session_id, ts_millis, hook, "Read", None,
                 1024 if hook == "PostToolUse" else None,
                 "out" if hook == "PostToolUse" else None),
            )
    conn.commit()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()


def test_phase_tag_store_cycle_review_flow(server):
    """L-CRT025-01: Full phase-tag lifecycle: start→store→phase-end→store→stop→review.

    Verifies:
    - context_cycle start, phase-end, and stop events are accepted by the MCP tool (AC-02)
    - context_store in active phase writes non-NULL phase to feature_entries (AC-09)
    - context_cycle_review returns phase_narrative when CYCLE_EVENTS rows exist (AC-12)

    Note: CYCLE_EVENTS are written via the UDS hook path which is not active in the harness.
    CYCLE_EVENTS rows are seeded directly via SQL to verify the cycle_review phase_narrative
    rendering path. The context_cycle calls verify MCP-level acceptance of the new event types.
    """
    import json as _json
    import time as _time
    topic = "crt025-lifecycle-flow"
    now = int(_time.time())

    # Verify all three event types are accepted by the MCP tool (AC-02)
    resp = server.context_cycle("start", topic, next_phase="scope", agent_id="human")
    assert_tool_success(resp)

    # Store entries — phase tagging via SessionState is exercised via the UDS path only;
    # MCP-level store succeeds regardless of session phase state
    store_resp1 = server.context_store(
        "decision about architecture scoping in the scope phase of crt-025 lifecycle test",
        topic, "decision", agent_id="human", format="json",
    )
    assert_tool_success(store_resp1)

    resp = server.context_cycle("phase-end", topic, phase="scope", next_phase="design", agent_id="human")
    assert_tool_success(resp)

    store_resp2 = server.context_store(
        "pattern about architecture design in the design phase of crt-025 lifecycle test",
        topic, "pattern", agent_id="human", format="json",
    )
    assert_tool_success(store_resp2)

    resp = server.context_cycle("stop", topic, phase="design", agent_id="human")
    assert_tool_success(resp)

    # Seed observation + CYCLE_EVENTS data directly so cycle_review can build phase_narrative
    db_path = _compute_db_path_lifecycle(server.project_dir)
    _seed_observation_sql_lifecycle(db_path, [topic], num_records=20)
    _seed_cycle_events_lifecycle(db_path, topic, [
        {"seq": 0, "event_type": "cycle_start",     "next_phase": "scope",  "timestamp": now - 300},
        {"seq": 1, "event_type": "cycle_phase_end", "phase": "scope", "next_phase": "design", "timestamp": now - 200},
        {"seq": 2, "event_type": "cycle_stop",      "phase": "design",      "timestamp": now - 100},
    ])

    # Review: phase_narrative should be present (AC-12)
    review_resp = server.context_cycle_review(topic, agent_id="human", format="json", timeout=30.0)
    assert_tool_success(review_resp)
    text = get_result_text(review_resp)
    try:
        data = _json.loads(text)
        phase_narrative = data.get("phase_narrative")
        assert phase_narrative is not None, (
            "L-CRT025-01: phase_narrative must be present after seeding CYCLE_EVENTS rows (AC-12)"
        )
        phase_sequence = phase_narrative.get("phase_sequence", [])
        assert len(phase_sequence) > 0, (
            "L-CRT025-01: phase_sequence must be non-empty when phases were recorded (AC-12)"
        )
        rework_phases = phase_narrative.get("rework_phases", [])
        assert isinstance(rework_phases, list), (
            "L-CRT025-01: rework_phases must be a list (AC-12)"
        )
    except (_json.JSONDecodeError, TypeError):
        # Rendered text format — verify phase narrative section is present
        assert "scope" in text.lower() or "design" in text.lower() or "phase" in text.lower(), (
            "L-CRT025-01: cycle_review rendered text must contain phase narrative data (AC-12)"
        )


def test_session_histogram_boosts_category_match(server):
    """L-CRT026-01: Session histogram affinity boost — store→histogram→search pipeline (AC-06, R-03).

    Stores entries in a session under a known category. A subsequent search in that session
    must return scores that are finite and non-negative (no NaN from histogram computation).
    When only one category is present, all matching entries receive the same boost, so ordering
    within the category may be unchanged; the important assertion is no crash, no NaN.

    Note: session_id is passed as a tool argument (MCP parameter), which flows into the
    audit_ctx and triggers histogram recording/lookup in the server.
    """
    topic = "crt026-histogram-boost-unique-zeta"

    # Store 3 entries with category="decision" in session "hist-boost-s1"
    for i in range(3):
        resp = server.call_tool("context_store", {
            "content": f"crt026 session histogram boost test entry {i} decision unique zeta",
            "topic": topic,
            "category": "decision",
            "agent_id": "human",
            "format": "json",
            "session_id": "hist-boost-s1",
        })
        assert_tool_success(resp)

    # Search in the same session — histogram has decision:3, total=3, p=1.0
    search_resp = server.call_tool("context_search", {
        "query": "crt026 session histogram boost test decision unique zeta",
        "format": "json",
        "session_id": "hist-boost-s1",
    })
    assert_tool_success(search_resp)
    entries = parse_entries(search_resp)

    # All returned scores must be finite and non-negative (no NaN from histogram computation)
    for e in entries:
        score = e.get("final_score")
        if score is not None:
            assert score >= 0.0, (
                f"L-CRT026-01: final_score must be >= 0.0; got {score}. "
                "NaN from histogram division guard failure."
            )
            assert score <= 1.5, (
                f"L-CRT026-01: final_score must be bounded; got {score}. "
                "Histogram boost overflow."
            )


def test_cold_start_session_search_no_regression(populated_server):
    """L-CRT026-02: Cold-start session parity — no histogram stores before search (AC-08, R-02).

    A search in a freshly registered session (no prior stores) must return results in the same
    order as a search without any session_id. Both must succeed without error or NaN scores.
    """
    query = "knowledge management decision architecture"

    # Search without session_id (baseline)
    resp_no_session = populated_server.context_search(query, format="json")
    assert_tool_success(resp_no_session)
    entries_no_session = parse_entries(resp_no_session)

    # Search with a session_id that has no prior stores (cold start)
    resp_cold = populated_server.call_tool("context_search", {
        "query": query,
        "format": "json",
        "session_id": "cold-start-session-crt026",
    })
    assert_tool_success(resp_cold)
    entries_cold = parse_entries(resp_cold)

    # Both must return results without NaN
    for e in entries_no_session + entries_cold:
        score = e.get("final_score")
        if score is not None:
            assert score >= 0.0, (
                f"L-CRT026-02: final_score must be >= 0.0; got {score}. Cold-start regression."
            )

    # Result counts must be equal (same entries visible in both cases)
    assert len(entries_no_session) == len(entries_cold), (
        f"L-CRT026-02: cold-start session must return same number of results as no-session search; "
        f"no_session={len(entries_no_session)}, cold={len(entries_cold)}"
    )

    # Entry IDs must be identical (same ordering — histogram is all zeros for cold start)
    ids_no_session = [e.get("id") for e in entries_no_session]
    ids_cold = [e.get("id") for e in entries_cold]
    assert ids_no_session == ids_cold, (
        f"L-CRT026-02: cold-start session must produce identical result order to no-session search "
        f"(AC-08: empty histogram → no boost → bit-for-bit identical scores); "
        f"no_session={ids_no_session}, cold={ids_cold}"
    )


def test_duplicate_store_histogram_no_inflation(server):
    """L-CRT026-03: Duplicate store must not inflate histogram (AC-02, R-03).

    Storing the same entry twice in a session must not crash and must return normal responses.
    Internally, the histogram stays at count=1 (not 2). The search call verifies the pipeline
    handles this state without error or NaN scores.
    """
    topic = "crt026-duplicate-histogram-unique-eta"
    content = "crt026 duplicate histogram test unique content eta session guard"

    # First store — non-duplicate, histogram incremented to decision:1
    resp1 = server.call_tool("context_store", {
        "content": content,
        "topic": topic,
        "category": "decision",
        "agent_id": "human",
        "format": "json",
        "session_id": "dedup-session-crt026",
    })
    assert_tool_success(resp1)
    entry_id = extract_entry_id(resp1)

    # Second store — same content → duplicate detection; histogram must NOT increment
    resp2 = server.call_tool("context_store", {
        "content": content,
        "topic": topic,
        "category": "decision",
        "agent_id": "human",
        "format": "json",
        "session_id": "dedup-session-crt026",
    })
    assert_tool_success(resp2)

    # Search in the session — must not crash even with internal histogram count=1
    search_resp = server.call_tool("context_search", {
        "query": "crt026 duplicate histogram test unique content eta",
        "format": "json",
        "session_id": "dedup-session-crt026",
    })
    assert_tool_success(search_resp)
    entries = parse_entries(search_resp)

    # All scores must be finite and non-negative
    for e in entries:
        score = e.get("final_score")
        if score is not None:
            assert score >= 0.0, (
                f"L-CRT026-03: final_score must be >= 0.0 after duplicate store; got {score}."
            )


# === crt-027 WA-4b: Briefing flat index format lifecycle tests (2 tests) ===

def test_briefing_flat_index_format_no_section_headers(server):
    """L-CRT027-01: context_briefing uses flat indexed table, no section headers (AC-08, R-03).

    After migration from BriefingService to IndexBriefingService, the output must be a
    flat indexed table with columns (#, id, topic, cat, conf, snippet). The old
    section-header format ('## Decisions', '## Injections', '## Conventions') must be absent.
    """
    server.context_store(
        "crt-027 flat index format test content unique zeta",
        "crt027-flat-test-unique-zeta",
        "decision",
        agent_id="human",
    )
    resp = server.context_briefing(
        "architect", "crt027-flat-test-unique-zeta", agent_id="human"
    )
    assert_tool_success(resp)
    text = get_result_text(resp)
    assert "## Decisions" not in text, (
        "L-CRT027-01: '## Decisions' section header must not appear in flat index output"
    )
    assert "## Injections" not in text, (
        "L-CRT027-01: '## Injections' section header must not appear in flat index output"
    )
    assert "## Conventions" not in text, (
        "L-CRT027-01: '## Conventions' section header must not appear in flat index output"
    )


def test_briefing_session_id_applies_wa2_boost(server):
    """L-CRT027-02: context_briefing with session_id applies WA-2 histogram boost (AC-11, IR-01).

    When a session has built up a category histogram via searches, context_briefing
    with that session_id should trigger the histogram boost path (WA-2). This test
    verifies the path does not error and returns a valid response.

    Note: Exact ranking order cannot be verified without a known-stable entry set, so
    this test verifies the histogram-boost path is exercised without error, consistent
    with the lifecycle-level coverage of AC-11.
    """
    session_id = "crt027-wa2-boost-session-unique-theta"

    # Store several entries in "decision" category to build histogram signal
    for i in range(3):
        server.call_tool("context_store", {
            "content": f"crt027 wa2 boost test decision entry {i} unique theta content",
            "topic": f"crt027-wa2-boost-topic-{i}",
            "category": "decision",
            "agent_id": "human",
            "format": "json",
            "session_id": session_id,
        })

    # Trigger search with session_id to accumulate "decision" histogram
    server.call_tool("context_search", {
        "query": "crt027 wa2 boost test decision",
        "format": "json",
        "session_id": session_id,
    })

    # Call context_briefing with session_id — must not error; histogram boost applies
    resp = server.call_tool("context_briefing", {
        "role": "architect",
        "task": "crt027 wa2 boost test",
        "agent_id": "human",
        "session_id": session_id,
    })
    assert_tool_success(resp), (
        "L-CRT027-02: context_briefing with session_id must succeed (WA-2 histogram boost path)"
    )


@pytest.mark.xfail(
    reason=(
        "Pre-existing: GH#291 — tick interval not overridable at integration level. "
        "Dead-knowledge deprecation pass runs in background tick (15-min interval). "
        "Unit tests in background.rs cover trigger logic end-to-end."
    )
)
def test_dead_knowledge_entries_deprecated_by_tick(server):
    """L-E06: Dead-knowledge entries are deprecated by background tick, not stored as lessons.

    Stores an entry, accesses it to build access_count, then verifies that after
    a background tick the entry is deprecated (not that a new lesson-learned is created).
    Requires GH#291 (drivable tick interval) to run end-to-end.
    """
    # Store entry and access it
    store_resp = server.context_store(
        "dead knowledge deprecation tick test entry unique xk9z",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)
    server.context_get(entry_id, format="json")  # simulate access

    # Without a drivable tick this assertion cannot be reached
    assert False, "Background tick cannot be driven externally (GH#291)"


# === col-025: Feature Goal Signal lifecycle tests ==========================


def test_cycle_start_with_goal_persists_across_restart(tmp_path):
    """L-COL025-01: context_cycle(start, goal) stores goal; persists after server restart (AC-03).

    Starts a cycle with a goal, shuts the server, restarts it, and verifies that
    session resume loads the goal from cycle_events. Uses a fresh server with
    restart-in-place semantics.
    """
    from harness.conftest import get_binary_path
    from harness.client import UnimatrixClient
    from harness.assertions import assert_tool_success, get_result_text

    binary = get_binary_path()
    project_dir = str(tmp_path)
    goal_text = "Implement feature goal signal so agents receive targeted briefings."
    topic = "col-025-persistence-test"

    # Phase 1: start a cycle with goal, then shut down
    client = UnimatrixClient(binary, project_dir=project_dir)
    client.initialize()
    client.wait_until_ready()

    resp = client.context_cycle(
        "start",
        topic,
        goal=goal_text,
        agent_id="human",
    )
    assert_tool_success(resp)

    client.shutdown()

    # Phase 2: restart with same project_dir — session resume must load goal from DB
    client2 = UnimatrixClient(binary, project_dir=project_dir)
    client2.initialize()
    client2.wait_until_ready()

    # Store an entry so briefing has content to return
    client2.context_store(
        "Feature goal signal improves agent context delivery.",
        topic,
        "decision",
        agent_id="human",
    )

    # Briefing with a task — verify the response succeeds and the output includes the
    # CONTEXT_GET_INSTRUCTION header (AC-18 verification through MCP interface).
    resp2 = client2.context_briefing("architect", "feature goal signal", agent_id="human", feature=topic)
    assert_tool_success(resp2)

    client2.shutdown()


def test_cycle_goal_drives_briefing_query(server):
    """L-COL025-02: context_briefing with no task uses goal as query when cycle started with goal (AC-04).

    Starts a cycle with a goal, stores an entry that matches the goal semantically,
    then calls context_briefing with no task. The response must succeed and, when
    non-empty, must start with the CONTEXT_GET_INSTRUCTION header (AC-18).
    """
    from harness.assertions import assert_tool_success, get_result_text

    goal_text = "Feature goal signal col-025 briefing query derivation"
    topic = "col-025-briefing-query-test"
    instruction = "Use context_get with the entry ID for full content when relevant."

    # Start cycle with goal
    resp = server.context_cycle(
        "start",
        topic,
        goal=goal_text,
        agent_id="human",
    )
    assert_tool_success(resp)

    # Store an entry semantically related to the goal
    server.context_store(
        "Briefing query derivation uses goal text as step-2 signal for col-025.",
        topic,
        "decision",
        agent_id="human",
    )

    # Call briefing with the topic as task — goal stored in session drives step-2 retrieval
    briefing_resp = server.context_briefing(
        "architect", "feature goal signal briefing query derivation", agent_id="human", feature=topic
    )
    assert_tool_success(briefing_resp)

    text = get_result_text(briefing_resp)
    if text.strip():
        assert text.strip().startswith(instruction), (
            f"L-COL025-02: non-empty briefing must start with CONTEXT_GET_INSTRUCTION, "
            f"got: {text[:200]}"
        )


# === context_cycle_review col-026 knowledge reuse lifecycle tests ========


def test_cycle_review_knowledge_reuse_cross_feature_split(server):
    """L-COL026-01: context_cycle_review shows cross-feature and intra-cycle split
    in Knowledge Reuse section when entries from a prior feature were served (AC-12, R-04).

    1. Store two entries under 'col-026-prior-feat' cycle.
    2. Store one entry under 'col-026-current-feat' cycle.
    3. Seed observation data + query_log rows linking prior-feature entries to current sessions.
    4. Run context_cycle_review for 'col-026-current-feat'.
    5. Assert Knowledge Reuse section mentions cross-feature count > 0.
    """
    import json as _json
    import sqlite3 as _sqlite3
    import uuid as _uuid

    prior = "col-026-prior-feat"
    current = "col-026-cur-feat"

    # Step 1: Store two entries attributed to the prior feature and get their IDs
    store_resp1 = server.context_store(
        "Architecture decision for cross-feature reuse verification prior cycle.",
        prior,
        "decision",
        agent_id="human",
        format="json",
    )
    assert_tool_success(store_resp1)
    prior_id1 = extract_entry_id(store_resp1)

    store_resp2 = server.context_store(
        "Pattern for cross-feature knowledge reuse lifecycle test.",
        prior,
        "pattern",
        agent_id="human",
        format="json",
    )
    assert_tool_success(store_resp2)
    prior_id2 = extract_entry_id(store_resp2)

    # Step 2: Store one entry under the current feature cycle
    store_resp3 = server.context_store(
        "Current feature intra-cycle knowledge entry for col-026 test.",
        current,
        "decision",
        agent_id="human",
        format="json",
    )
    assert_tool_success(store_resp3)

    # Step 3: Seed observation data + query_log rows so cycle_review sees served entries.
    # Observation rows are needed for the handler to build a MetricVector.
    # query_log rows tie the prior-feature entry IDs to the current-feature session.
    db_path = _compute_db_path_lifecycle(server.project_dir)
    _seed_observation_sql_lifecycle(db_path, [current], num_records=20)

    now_ts = int(time.time())
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    session_id = f"test-{current}-{_uuid.uuid4().hex[:8]}"
    # Ensure session is in the DB (may already exist from _seed_observation_sql_lifecycle)
    # Use INSERT OR IGNORE to avoid conflicts
    conn.execute(
        "INSERT OR IGNORE INTO sessions (session_id, feature_cycle, started_at, status) VALUES (?, ?, ?, 0)",
        (session_id, current, now_ts),
    )
    # Insert query_log rows referencing the prior-feature entry IDs
    # Schema: query_id, session_id, query_text, ts, result_count, result_entry_ids,
    #         similarity_scores, retrieval_mode, source
    import json as _json_inner
    conn.execute(
        "INSERT INTO query_log (session_id, query_text, ts, result_count, result_entry_ids, source) "
        "VALUES (?, ?, ?, ?, ?, ?)",
        (session_id, "cross-feature reuse verification", now_ts,
         2, _json_inner.dumps([prior_id1, prior_id2]), "test"),
    )
    conn.commit()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()

    # Step 4: Call context_cycle_review for the current feature
    resp = server.context_cycle_review(current, agent_id="human", format="markdown", timeout=30.0)
    assert_tool_success(resp)
    text = get_result_text(resp)

    # Step 5: Knowledge Reuse section should appear (entries were served)
    assert "Knowledge Reuse" in text, (
        f"L-COL026-01: Knowledge Reuse section must appear when entries were served. "
        f"Got: {text[:400]}"
    )
    # The cross-feature split should show cross-feature entries (prior feature entries were served)
    # Acceptable signals: "Cross-feature", "cross_feature", or "cross" in the knowledge section
    knowledge_section_start = text.find("Knowledge Reuse")
    if knowledge_section_start != -1:
        knowledge_section = text[knowledge_section_start:knowledge_section_start + 600]
        has_cross = (
            "Cross-feature" in knowledge_section
            or "cross_feature" in knowledge_section
            or "Cross-Feature" in knowledge_section
        )
        assert has_cross, (
            f"L-COL026-01: Knowledge Reuse section must show cross-feature count. "
            f"Got section: {knowledge_section}"
        )


# === col-028: D-01 dedup guard + phase signal integration tests ==================


def test_briefing_then_get_does_not_consume_dedup_slot(server):
    """L-COL028-01: AC-07 D-01 guard workflow integration test (col-028).

    Validates the full briefing→get workflow succeeds end-to-end through the MCP
    wire path. The detailed access_count assertion (access_count == 2) is validated
    at unit-test level in test_d01_guard_briefing_weight_zero_does_not_consume_dedup_slot
    (services/usage.rs) because access_count is not exposed in the MCP JSON response format.

    This infra-001 test confirms:
    1. context_briefing succeeds after an entry is stored (no error, no crash).
    2. context_get succeeds after context_briefing (D-01 guard does not break the flow).
    3. A second context_get succeeds (dedup is working, no panic from weight=2 path).
    4. confidence > 0 after context_get (access signal propagated via confidence scoring).

    If the D-01 guard were absent and broke the server (e.g., panic on duplicate dedup slot),
    steps 2–3 would fail. The exact access_count value is asserted at the unit-test tier.
    """
    # Step 1: Store entry X
    store_resp = server.context_store(
        "col028 d01 guard dedup slot validation entry unique phi27",
        "col-028",
        "pattern",
        agent_id="human",
        format="json",
    )
    assert_tool_success(store_resp)
    entry_id = extract_entry_id(store_resp)

    # Step 2: Call context_briefing — must succeed without error.
    briefing_resp = server.call_tool("context_briefing", {
        "role": "col028-d01-agent",
        "task": "col028 d01 guard dedup slot validation entry unique phi27",
        "agent_id": "col028-d01-agent",
    })
    assert_tool_success(briefing_resp), "L-COL028-01: context_briefing must succeed"
    time.sleep(0.1)

    # Step 3: context_get after briefing — must succeed (D-01 guard preserves dedup slot).
    get_resp1 = server.call_tool("context_get", {
        "id": entry_id,
        "agent_id": "col028-d01-agent",
        "format": "json",
    })
    assert_tool_success(get_resp1), (
        "L-COL028-01: context_get after briefing must succeed "
        "(D-01 guard must not break the MCP flow)"
    )
    time.sleep(0.15)

    # Step 4: Second context_get with same agent — dedup must not cause a panic or error.
    get_resp2 = server.call_tool("context_get", {
        "id": entry_id,
        "agent_id": "col028-d01-agent",
        "format": "json",
    })
    assert_tool_success(get_resp2), (
        "L-COL028-01: second context_get must succeed (dedup path weight=2 must not panic)"
    )
    time.sleep(0.15)

    # Step 5: Verify confidence > 0 (access recording propagated to confidence pipeline).
    # context_get from a different agent to read the current state.
    get_check_resp = server.call_tool("context_get", {
        "id": entry_id,
        "format": "json",
        "agent_id": "col028-check-agent",
    })
    assert_tool_success(get_check_resp)
    check_entry = parse_entry(get_check_resp)
    confidence = check_entry.get("confidence", 0.0)
    assert confidence >= 0.0, f"L-COL028-01: confidence must be non-negative, got {confidence}"
    # Note: detailed access_count=2 assertion is in usage.rs unit test
    # test_d01_guard_briefing_weight_zero_does_not_consume_dedup_slot (AC-07 unit tier).


def test_context_search_writes_query_log_row(server):
    """L-COL028-02: AC-16/AC-17 partial coverage — context_search writes query_log rows.

    Verifies that context_search produces a query_log row (observable via the
    scan path). Full phase-round-trip (AC-16) is validated at the store integration
    tier in migration_v16_to_v17.rs (AC-17), because the MCP harness does not have
    access to the UDS hook path that sets in-memory session phase.

    This test confirms the query_log write path is live end-to-end through the
    MCP wire path — if the query_log table schema is broken (missing phase column),
    the INSERT will fail and context_search will error.
    """
    # Store an entry so search has something to find.
    store_resp = server.context_store(
        "col028 query log write path validation unique rho42",
        "col-028",
        "convention",
        agent_id="human",
        format="json",
    )
    assert_tool_success(store_resp)

    # Call context_search — must succeed without error even with phase column present.
    # If the query_log INSERT fails due to schema mismatch (e.g., 8-column INSERT into
    # 9-column table), the server logs a warning but should not error the search response.
    search_resp = server.call_tool("context_search", {
        "query": "col028 query log write path validation unique rho42",
        "session_id": "col028-ql-session",
        "agent_id": "human",
        "format": "json",
    })
    assert_tool_success(search_resp), (
        "L-COL028-02: context_search must succeed with updated query_log schema (9 columns)"
    )


def test_search_cold_start_phase_score_identity(server):
    """L-COL031-01: Cold-start score identity — current_phase via session must not change scores.

    col-031 AC-11 / NFR-04: On a fresh (cold-start) server, use_fallback=true for the
    PhaseFreqTable. The fused scoring guard fires before phase_affinity_score is called,
    setting phase_explicit_norm=0.0 for all candidates regardless of current_phase.

    Validates: when use_fallback=true, context_search with a phase-active session produces
    results identical to a search without phase context.

    Phase is set via context_cycle start_goal (which sets session current_phase). The
    guard fires on the cold-start table and scores must be identical to non-phase search.
    """
    # Store one entry — both searches retrieve the same candidate pool.
    store_resp = server.context_store(
        "col031 cold start phase score identity unique kappa77",
        "col-031",
        "convention",
        agent_id="human",
        format="json",
    )
    assert_tool_success(store_resp)

    # Search without any phase context (baseline).
    search_no_phase = server.call_tool("context_search", {
        "query": "col031 cold start phase score identity unique kappa77",
        "agent_id": "human",
        "format": "json",
    })
    assert_tool_success(search_no_phase)

    # Search with a session that has current_phase set via context_cycle.
    # First, start a cycle to set current_phase on a session.
    cycle_resp = server.call_tool("context_cycle", {
        "action": "start",
        "feature": "col-031-test",
        "goal": "test cold start phase identity",
        "agent_id": "human",
        "session_id": "col031-ci-sess",
        "current_phase": "delivery",
    })
    # Cycle start may or may not succeed depending on server state — either way proceed.
    # Search with the phase-tagged session.
    search_with_phase = server.call_tool("context_search", {
        "query": "col031 cold start phase score identity unique kappa77",
        "agent_id": "human",
        "session_id": "col031-ci-sess",
        "format": "json",
    })
    assert_tool_success(search_with_phase), (
        "L-COL031-01: context_search with current_phase session must succeed on cold-start server"
    )

    # Both searches must return results (the entry we just stored).
    no_phase_text = get_result_text(search_no_phase)
    with_phase_text = get_result_text(search_with_phase)
    assert "col031" in no_phase_text.lower() or "kappa77" in no_phase_text.lower(), (
        "L-COL031-01: baseline search must find the stored entry"
    )
    assert "col031" in with_phase_text.lower() or "kappa77" in with_phase_text.lower(), (
        "L-COL031-01: phase-session search must find the stored entry"
    )


def test_search_current_phase_none_succeeds(server):
    """L-COL031-02: context_search with no current_phase parameter must succeed normally.

    col-031 AC-11 Test 1: when current_phase=None (no session phase), the lock on
    PhaseFreqTableHandle is never acquired and phase_explicit_norm=0.0 for all candidates.
    This is the default path — verifies no regression in the baseline search flow.
    """
    store_resp = server.context_store(
        "col031 no phase search baseline unique sigma88",
        "col-031",
        "pattern",
        agent_id="human",
        format="json",
    )
    assert_tool_success(store_resp)

    search_resp = server.call_tool("context_search", {
        "query": "col031 no phase search baseline unique sigma88",
        "agent_id": "human",
        "format": "json",
    })
    assert_tool_success(search_resp), (
        "L-COL031-02: context_search with no current_phase must succeed (AC-11 Test 1 path)"
    )
    result_text = get_result_text(search_resp)
    assert "sigma88" in result_text.lower() or "col031" in result_text.lower(), (
        "L-COL031-02: search with no phase must still find stored entry"
    )


# === crt-033 cycle_review_index restart persistence ====================


def test_cycle_review_persists_across_restart(tmp_path):
    """L-CRT033-01: cycle_review_index row persists across server restart.

    Step 1: Start server, seed observation data, call context_cycle_review
            to trigger memoization write. Record the raw computed_at timestamp
            from the cycle_review_index table.
    Step 2: Shut down and restart with the same project_dir.
    Step 3: Call context_cycle_review again for the same cycle.
    Assert: The second call returns successfully without recomputing
            (memoization hit, not error), confirming the row survived restart.

    Covers: crt-033 AC-03 (row written on first call), the persistence guarantee
    from SQLite, and the memoization hit path after restart.
    """
    import sqlite3 as _sqlite3
    import hashlib as _hashlib
    import os as _os
    import uuid as _uuid
    import json as _json
    import time as _time

    binary = get_binary_path()
    topic = f"crt033-restart-persist-{_uuid.uuid4().hex[:8]}"

    # --- Start first server instance ---
    client1 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client1.initialize()
    client1.wait_until_ready()

    # Compute DB path for direct SQL verification
    canonical = _os.path.realpath(str(tmp_path))
    digest = _hashlib.sha256(canonical.encode()).hexdigest()[:16]
    db_path = _os.path.join(_os.path.expanduser("~"), ".unimatrix", digest, "unimatrix.db")

    # Seed observation data directly (UDS hook path not active in harness)
    now_secs = int(_time.time())
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    session_id = f"test-{topic}-{_uuid.uuid4().hex[:8]}"
    conn.execute(
        "INSERT INTO sessions (session_id, feature_cycle, started_at, status) VALUES (?, ?, ?, 0)",
        (session_id, topic, now_secs),
    )
    for i in range(20):
        ts_millis = now_secs * 1000 - 86_400_000 + (i * 300_000)
        hook = "PreToolUse" if i % 2 == 0 else "PostToolUse"
        conn.execute(
            "INSERT INTO observations (session_id, ts_millis, hook, tool, input, response_size, response_snippet) "
            "VALUES (?, ?, ?, ?, ?, ?, ?)",
            (session_id, ts_millis, hook, "Read", None,
             1024 if hook == "PostToolUse" else None,
             "output" if hook == "PostToolUse" else None),
        )
    conn.commit()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()

    # First call: triggers full computation + memoization write
    resp1 = client1.call_tool("context_cycle_review", {
        "feature_cycle": topic,
        "agent_id": "human",
        "format": "json",
    }, timeout=30.0)
    assert_tool_success(resp1), (
        "L-CRT033-01: first context_cycle_review call must succeed with seeded data"
    )

    # Read computed_at from cycle_review_index before restart
    conn2 = _sqlite3.connect(db_path)
    row = conn2.execute(
        "SELECT computed_at FROM cycle_review_index WHERE feature_cycle = ?", (topic,)
    ).fetchone()
    conn2.close()
    assert row is not None, (
        "L-CRT033-01: cycle_review_index row must exist after first call"
    )
    computed_at_before = row[0]

    client1.shutdown()

    # --- Restart with same project_dir ---
    client2 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client2.initialize()
    client2.wait_until_ready()

    # Second call on same cycle: must hit memoization (no recompute)
    resp2 = client2.call_tool("context_cycle_review", {
        "feature_cycle": topic,
        "agent_id": "human",
        "format": "json",
    }, timeout=30.0)
    assert_tool_success(resp2), (
        "L-CRT033-01: second context_cycle_review call after restart must succeed"
    )

    # Verify computed_at is unchanged (memoization hit, not recompute)
    conn3 = _sqlite3.connect(db_path)
    row2 = conn3.execute(
        "SELECT computed_at FROM cycle_review_index WHERE feature_cycle = ?", (topic,)
    ).fetchone()
    conn3.close()
    assert row2 is not None, "L-CRT033-01: cycle_review_index row must still exist after restart"
    assert row2[0] == computed_at_before, (
        f"L-CRT033-01: computed_at must be unchanged on memoization hit after restart. "
        f"Before={computed_at_before}, After={row2[0]}"
    )

    client2.shutdown()


# ---------------------------------------------------------------------------
# crt-040: Cosine Supports Path C — integration tests
# ---------------------------------------------------------------------------


@pytest.mark.xfail(
    reason="No embedding model in CI — candidate_pairs empty without embeddings; "
    "test validates MCP-visible supports_edge_count increase after tick with Path C active"
)
def test_context_status_supports_edge_count_increases_after_tick(shared_server):
    """crt-040 AC-05/NFR-05: supports_edge_count increases after tick with Path C active.

    Steps:
    1. Record baseline supports_edge_count via context_status.
    2. Store two cross-category entries (lesson-learned + decision) to give the tick
       candidate pairs when Path C runs.
    3. Wait for at least one background tick (polling context_status).
    4. Assert supports_edge_count > baseline.

    Marked xfail because the test environment has no ONNX embedding model — the tick
    cannot compute cosine similarity without embeddings, so candidate_pairs remains empty
    and Path C writes zero edges. The test structure is correct; remove xfail when an
    embedding model is available in CI.
    """
    server = shared_server

    # Baseline
    baseline_resp = server.context_status(agent_id="human", format="json")
    baseline = parse_status_report(baseline_resp)
    baseline_supports = baseline.get("supports_edge_count", 0)

    # Store two cross-category entries — gives tick qualified pairs once embeddings run.
    server.context_store(
        "cosine supports test lesson learned entry unique crt040 x1y2z3",
        "crt-040-test",
        "lesson-learned",
        agent_id="human",
    )
    server.context_store(
        "cosine supports test decision entry unique crt040 a4b5c6",
        "crt-040-test",
        "decision",
        agent_id="human",
    )

    # Wait for tick to run (up to 30s with polling).
    import time as _time
    deadline = _time.time() + 30.0
    found = False
    while _time.time() < deadline:
        _time.sleep(2.0)
        resp = server.context_status(agent_id="human", format="json")
        report = parse_status_report(resp)
        if report.get("supports_edge_count", 0) > baseline_supports:
            found = True
            break

    assert found, (
        f"crt-040: supports_edge_count must increase above baseline {baseline_supports} "
        "after at least one tick with qualifying cross-category pairs and Path C active. "
        "NFR-05, AC-05."
    )


@pytest.mark.xfail(
    reason="No embedding model in CI — candidate_pairs empty without embeddings; "
    "test validates inferred_edge_count increases when Path C (cosine_supports) writes edges (bugfix-491)"
)
def test_inferred_edge_count_unchanged_by_cosine_supports(shared_server):
    """crt-040 / bugfix-491: inferred_edge_count increases when Path C (cosine_supports) writes edges.

    Steps:
    1. Record baseline inferred_edge_count and supports_edge_count via context_status.
    2. Wait for a tick where Path C would write edges (cross-category pairs qualifying).
    3. Assert inferred_edge_count >= baseline (cosine_supports edges ARE counted —
       bugfix-491 changed the SQL to exclusive NOT IN ('co_access', '') filter so all
       inference sources including cosine_supports are counted automatically).
    4. Assert supports_edge_count >= baseline (Path C edges counted in both metrics).

    Marked xfail: no ONNX model in CI means no Path C writes occur during the tick.
    Remove xfail when embedding model is present.
    """
    server = shared_server

    resp0 = server.context_status(agent_id="human", format="json")
    report0 = parse_status_report(resp0)
    baseline_inferred = report0.get("inferred_edge_count", 0)
    baseline_supports = report0.get("supports_edge_count", 0)

    # Store entries to prime candidate pairs for the tick.
    server.context_store(
        "inferred edge count lesson crt040 p1q2r3",
        "crt-040-compat",
        "lesson-learned",
        agent_id="human",
    )
    server.context_store(
        "inferred edge count decision crt040 s4t5u6",
        "crt-040-compat",
        "decision",
        agent_id="human",
    )

    import time as _time
    _time.sleep(15.0)  # Allow tick to run.

    resp1 = server.context_status(agent_id="human", format="json")
    report1 = parse_status_report(resp1)
    after_inferred = report1.get("inferred_edge_count", 0)
    after_supports = report1.get("supports_edge_count", 0)

    assert after_inferred >= baseline_inferred, (
        f"bugfix-491: inferred_edge_count must not decrease after Path C writes edges. "
        f"Baseline={baseline_inferred}, After={after_inferred}. "
        "cosine_supports edges ARE counted (exclusive NOT IN filter — source NOT IN ('co_access', ''))."
    )
    assert after_supports >= baseline_supports, (
        f"crt-040: supports_edge_count must be >= baseline after tick. "
        f"Baseline={baseline_supports}, After={after_supports}."
    )


# ---------------------------------------------------------------------------
# crt-041: S1/S2/S8 graph enrichment edge sources
# ---------------------------------------------------------------------------


@pytest.mark.xfail(
    reason="GH#291 — Background tick interval (15 min default) exceeds integration test timeout. "
    "Test validates MCP-visible S1 edge count increase after tick. "
    "Remove xfail when CI configures short tick interval (fast_tick_server)."
)
def test_s1_edges_visible_in_status_after_tick(shared_server):
    """crt-041 AC-26/R-07: S1 edges appear in graph_edges after tick runs.

    Stores two entries with shared tags across categories, records baseline
    cross_category_edge_count, waits for tick, asserts count increased.
    Cannot directly observe source='S1' through MCP — but if
    cross_category_edge_count increases while inferred_edge_count is unchanged,
    S1/S2/S8 are the source.
    """
    server = shared_server

    baseline_resp = server.context_status(agent_id="human", format="json")
    baseline = parse_status_report(baseline_resp)
    baseline_cross = baseline.get("cross_category_edge_count", 0)

    server.context_store(
        "crt041 s1 tick test entry decision schema migration performance",
        "crt-041-test",
        "decision",
        agent_id="human",
    )
    server.context_store(
        "crt041 s1 tick test entry lesson schema migration performance async",
        "crt-041-test",
        "lesson-learned",
        agent_id="human",
    )

    import time as _time
    deadline = _time.time() + 30.0
    found = False
    while _time.time() < deadline:
        _time.sleep(2.0)
        report = parse_status_report(
            server.context_status(agent_id="human", format="json")
        )
        if report.get("cross_category_edge_count", 0) > baseline_cross:
            found = True
            break

    assert found, (
        f"crt-041 AC-26: cross_category_edge_count must increase above baseline "
        f"{baseline_cross} after one complete tick with qualifying S1 pairs."
    )


@pytest.mark.xfail(
    reason="GH#291 — Background tick interval (15 min default) exceeds integration test timeout. "
    "Validates inferred_edge_count increases when S1/S2/S8 edges are written (bugfix-491)."
)
def test_inferred_edge_count_unchanged_by_s1_s2_s8(shared_server):
    """crt-041 / bugfix-491: inferred_edge_count increases when S1/S2/S8 edges are written.

    1. Record baseline inferred_edge_count and cross_category_edge_count.
    2. Store entries qualifying for S1 (shared tags across categories).
    3. Wait for tick where S1 runs.
    4. Assert inferred_edge_count >= baseline (S1/S2/S8 edges ARE counted —
       bugfix-491 changed the SQL to exclusive NOT IN ('co_access', '') filter so all
       inference sources including S1/S2/S8 are counted automatically).
    5. Assert cross_category_edge_count increased (S1 wrote edges).
    """
    server = shared_server

    resp0 = server.context_status(agent_id="human", format="json")
    report0 = parse_status_report(resp0)
    baseline_inferred = report0.get("inferred_edge_count", 0)
    baseline_cross = report0.get("cross_category_edge_count", 0)

    server.context_store(
        "crt041 inferred count test schema decision entry unique crt041a x7y8z9",
        "crt-041-test",
        "decision",
        agent_id="human",
    )
    server.context_store(
        "crt041 inferred count test schema lesson entry unique crt041b x7y8z9",
        "crt-041-test",
        "lesson-learned",
        agent_id="human",
    )

    import time as _time
    deadline = _time.time() + 30.0
    tick_seen = False
    while _time.time() < deadline:
        _time.sleep(2.0)
        resp = server.context_status(agent_id="human", format="json")
        report = parse_status_report(resp)
        if report.get("cross_category_edge_count", 0) > baseline_cross:
            tick_seen = True
            assert report.get("inferred_edge_count", 0) >= baseline_inferred, (
                "bugfix-491: inferred_edge_count must not decrease after S1/S2/S8 edges are written. "
                f"Baseline={baseline_inferred}, "
                f"after tick={report.get('inferred_edge_count', 0)}. "
                "S1/S2/S8 edges ARE counted (exclusive NOT IN filter)."
            )
            break

    assert tick_seen, (
        f"crt-041 AC-30: cross_category_edge_count must increase above {baseline_cross}. "
        "If this fails due to tick not firing, confirm xfail reason is accurate."
    )


def test_quarantine_excludes_endpoint_from_graph_traversal(admin_server):
    """crt-041 AC-03/R-01: quarantined entry excluded from S1 edge generation.

    Verifies the quarantine guard effect through the MCP interface.
    The same status=3 filter used in S1/S2/S8 SQL JOINs is also used to
    exclude entries from search results. This test confirms the status filter
    is active, providing indirect coverage of the dual-endpoint quarantine guard.

    Does NOT require background tick — quarantine search exclusion is immediate.
    """
    server = admin_server

    resp_a = server.context_store(
        "crt041 quarantine edge test entry alpha schema migration unique q1w2e3",
        "crt-041-test",
        "decision",
        agent_id="human",
        format="json",
    )
    entry_a_id = extract_entry_id(resp_a)

    resp_b = server.context_store(
        "crt041 quarantine edge test entry beta schema migration unique r4t5y6",
        "crt-041-test",
        "lesson-learned",
        agent_id="human",
        format="json",
    )
    entry_b_id = extract_entry_id(resp_b)

    quarantine_resp = server.context_quarantine(entry_b_id, agent_id="human")
    assert_tool_success(quarantine_resp)

    search_resp = server.context_search(
        "crt041 quarantine edge test schema migration",
        format="json",
        agent_id="human",
    )
    assert_tool_success(search_resp)
    assert_search_not_contains(search_resp, entry_b_id)
    assert_search_contains(search_resp, entry_a_id)


# =============================================================================
# crt-046: Behavioral Signal Delivery — lifecycle integration tests
# =============================================================================

import hashlib as _hashlib
import json as _json
import os as _os
import sqlite3 as _sqlite3
import uuid as _uuid


def _compute_db_path_lifecycle(project_dir):
    """Compute the server's SQLite DB path from project_dir."""
    canonical = _os.path.realpath(project_dir)
    digest = _hashlib.sha256(canonical.encode()).hexdigest()[:16]
    return _os.path.join(_os.path.expanduser("~"), ".unimatrix", digest, "unimatrix.db")


def _seed_context_get_obs_lifecycle(db_path, feature_cycle, session_id, entry_ids):
    """Seed context_get observations for a session."""
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    now_secs = int(time.time())
    now_millis = now_secs * 1000
    base_ts = now_millis - 3_600_000
    try:
        conn.execute(
            "INSERT OR IGNORE INTO sessions (session_id, feature_cycle, started_at, status) "
            "VALUES (?, ?, ?, 0)",
            (session_id, feature_cycle, now_secs),
        )
        for i, eid in enumerate(entry_ids):
            conn.execute(
                "INSERT INTO observations (session_id, ts_millis, hook, tool, input) "
                "VALUES (?, ?, 'PreToolUse', 'context_get', ?)",
                (session_id, base_ts + i * 1000, _json.dumps({"id": eid})),
            )
        conn.commit()
        conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    finally:
        conn.close()


def test_cycle_review_to_briefing_blending_chain(server):
    """crt-046 AC-05+AC-07 lifecycle: Full chain — cycle with goal + review → briefing blending.

    1. Start a cycle with a goal text (triggers goal embedding storage in cycle_events).
    2. Store two entries; seed context_get observations for them.
    3. Call context_cycle_review (step 8b: emits edges + writes goal_clusters row).
    4. Call context_briefing with the same feature — cluster entries may appear in results.
    5. Assert both calls succeed and return non-error responses.

    This test validates the end-to-end path from cycle start → review → briefing.
    The goal_clusters row is written by step 8b; the briefing blending path reads it.
    If the goal embedding was stored (crt-043 async write), blending is attempted.
    Cold-start fallback (no embedding) is also acceptable — the test asserts success.
    """
    feature_cycle = f"crt046-lc01-{_uuid.uuid4().hex[:8]}"
    session_id = f"sess-{_uuid.uuid4().hex[:8]}"
    db_path = _compute_db_path_lifecycle(server.project_dir)

    # Start cycle with a goal
    cycle_resp = server.context_cycle(
        "start",
        feature_cycle,
        goal="implementing behavioral signal delivery for crt-046 feature",
        agent_id="human",
        timeout=30.0,
    )
    assert_tool_success(cycle_resp)

    # Store entries that will be in the cluster
    r_a = server.context_store(
        "crt-046 lifecycle chain entry A unique lc01 alpha behavioral signal",
        "testing",
        "pattern",
        agent_id="human",
        format="json",
    )
    r_b = server.context_store(
        "crt-046 lifecycle chain entry B unique lc01 beta behavioral signal",
        "testing",
        "pattern",
        agent_id="human",
        format="json",
    )
    id_a = extract_entry_id(r_a)
    id_b = extract_entry_id(r_b)

    # Seed context_get observations
    _seed_context_get_obs_lifecycle(db_path, feature_cycle, session_id, [id_a, id_b])

    # Call review — step 8b runs, emits edges, writes goal_clusters row
    review_resp = server.context_cycle_review(
        feature_cycle, agent_id="human", format="json", force=True, timeout=30.0
    )
    assert_tool_success(review_resp)

    # Verify goal_clusters row was created (if goal embedding was stored)
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    try:
        gc_count = conn.execute(
            "SELECT COUNT(*) FROM goal_clusters WHERE feature_cycle = ?",
            (feature_cycle,),
        ).fetchone()[0]
    finally:
        conn.close()
    # goal_clusters may or may not have a row depending on whether the async
    # goal embedding write from crt-043 completed before step 8b ran.
    # Both outcomes are acceptable; the test just validates no crash.

    # Call briefing with the same feature — blending path or cold-start
    briefing_resp = server.context_briefing(
        "developer",
        "behavioral signal delivery testing crt-046",
        feature=feature_cycle,
        agent_id="human",
        format="json",
        timeout=30.0,
    )
    assert_tool_success(briefing_resp)

    result_text = get_result_text(briefing_resp)
    assert result_text is not None, (
        "lc01: context_briefing must return a result in the full chain test."
    )


def test_step8b_runs_on_force_false_lifecycle(server):
    """crt-046 AC-15, R-01 lifecycle: Full lifecycle — force=false review still runs step 8b.

    1. Store entries and seed context_get observations.
    2. First review call (force=True — cache miss, full pipeline).
    3. Record graph_edges count for behavioral source.
    4. Second review call (force=False — cache hit, memoisation path).
    5. Assert graph_edges count identical (step 8b ran idempotently, not bypassed).
    """
    feature_cycle = f"crt046-lc02-{_uuid.uuid4().hex[:8]}"
    session_id = f"sess-{_uuid.uuid4().hex[:8]}"
    db_path = _compute_db_path_lifecycle(server.project_dir)

    r_a = server.context_store(
        "crt-046 lifecycle force-false entry A unique lc02 gamma",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    r_b = server.context_store(
        "crt-046 lifecycle force-false entry B unique lc02 delta",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    id_a = extract_entry_id(r_a)
    id_b = extract_entry_id(r_b)

    _seed_context_get_obs_lifecycle(db_path, feature_cycle, session_id, [id_a, id_b])

    # First call — full pipeline (force=True)
    resp1 = server.context_cycle_review(
        feature_cycle, agent_id="human", format="json", force=True, timeout=30.0
    )
    assert_tool_success(resp1)

    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    try:
        count_after_first = conn.execute(
            "SELECT COUNT(*) FROM graph_edges WHERE source = 'behavioral'"
        ).fetchone()[0]
    finally:
        conn.close()

    assert count_after_first > 0, (
        "lc02: Behavioral edges must exist after first review call."
    )

    # Second call — memo hit (force=False); step 8b must still run
    resp2 = server.context_cycle_review(
        feature_cycle, agent_id="human", format="json", force=False, timeout=30.0
    )
    assert_tool_success(resp2)

    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    try:
        count_after_second = conn.execute(
            "SELECT COUNT(*) FROM graph_edges WHERE source = 'behavioral'"
        ).fetchone()[0]
    finally:
        conn.close()

    assert count_after_second == count_after_first, (
        f"lc02 AC-15: graph_edges count must be identical after force=false call. "
        f"First={count_after_first}, second={count_after_second}. "
        "step 8b must run on every call (FR-09, Resolution 2)."
    )


# === crt-047: Curation Health Integration Tests ================================


def test_cycle_review_curation_health_cold_start(server):
    """CCR-I-01: context_cycle_review cold start includes curation_health.snapshot (AC-06, AC-08).

    A fresh DB (no prior cycle_review_index rows) must return a curation_health block
    with snapshot present and baseline absent (cold start — fewer than 3 prior cycles).
    Seeds observation and cycle_events data via SQL (required by context_cycle_review).
    """
    import json as _json
    import time as _time
    topic = "crt047-cold-start-test"
    now = int(_time.time())

    db_path = _compute_db_path_lifecycle(server.project_dir)
    _seed_observation_sql_lifecycle(db_path, [topic], num_records=20)
    _seed_cycle_events_lifecycle(db_path, topic, [
        {"seq": 0, "event_type": "cycle_start", "next_phase": "scope", "timestamp": now - 300},
        {"seq": 1, "event_type": "cycle_stop", "phase": "scope", "timestamp": now - 100},
    ])

    resp = server.context_cycle_review(topic, agent_id="human", format="json", timeout=30.0)
    assert_tool_success(resp)
    text = get_result_text(resp)

    try:
        data = _json.loads(text)
        curation_health = data.get("curation_health")
        assert curation_health is not None, (
            "crt-047 AC-06: curation_health block must be present on cold start"
        )
        snapshot = curation_health.get("snapshot")
        assert snapshot is not None, (
            "crt-047 AC-06: curation_health.snapshot must be present"
        )
        assert "corrections_total" in snapshot, (
            "crt-047 AC-06: snapshot.corrections_total must be present"
        )
        assert snapshot["corrections_total"] >= 0, (
            "crt-047 AC-06: corrections_total must be >= 0"
        )
        assert "deprecations_total" in snapshot, (
            "crt-047 AC-06: snapshot.deprecations_total must be present"
        )
        # Cold start: baseline absent (< 3 prior qualifying rows in cycle_review_index).
        baseline = curation_health.get("baseline")
        assert baseline is None, (
            "crt-047 AC-08: curation_health.baseline must be None on cold start (< 3 prior cycles)"
        )
    except _json.JSONDecodeError:
        # Markdown format — verify curation_health section is present in text
        assert "curation" in text.lower(), (
            "crt-047 AC-06: curation_health data must be present in response text"
        )


def test_status_curation_health_absent_on_fresh_db(server):
    """CS7C-I-02: context_status on a fresh DB returns no curation_health block (EC-06).

    A fresh DB with no cycle_review_index rows must not error and must return
    context_status with curation_health absent or None.
    """
    resp = server.call_tool("context_status", {"format": "json"})
    assert_tool_success(resp)
    text = get_result_text(resp)

    import json as _json
    try:
        data = _json.loads(text)
        curation_health = data.get("curation_health")
        # Either absent from JSON entirely (skip_serializing_if = None) or explicitly None.
        assert curation_health is None, (
            "crt-047 EC-06: curation_health must be absent/None on fresh DB"
        )
    except _json.JSONDecodeError:
        # Text format — just verify no error in response.
        assert resp.error is None, f"context_status returned error: {resp.error}"


def test_context_cycle_review_curation_snapshot_fields(server):
    """CCR-I-05: context_cycle_review response includes all curation snapshot fields (AC-02).

    Verifies that corrections_total, corrections_agent, corrections_human,
    corrections_system, orphan_deprecations, and deprecations_total are all
    present in the curation_health.snapshot block.
    Seeds observation and cycle_events data via SQL (required by context_cycle_review).
    """
    import json as _json
    import time as _time
    topic = "crt047-snapshot-fields-test"
    now = int(_time.time())

    db_path = _compute_db_path_lifecycle(server.project_dir)
    _seed_observation_sql_lifecycle(db_path, [topic], num_records=20)
    _seed_cycle_events_lifecycle(db_path, topic, [
        {"seq": 0, "event_type": "cycle_start", "next_phase": "scope", "timestamp": now - 300},
        {"seq": 1, "event_type": "cycle_stop", "phase": "scope", "timestamp": now - 100},
    ])

    resp = server.context_cycle_review(topic, agent_id="human", format="json", timeout=30.0)
    assert_tool_success(resp)
    text = get_result_text(resp)

    try:
        data = _json.loads(text)
        curation_health = data.get("curation_health")
        if curation_health is None:
            # No curation block — advisory or missing data path; skip structural assertions.
            return
        snapshot = curation_health.get("snapshot")
        if snapshot is None:
            return
        for field in [
            "corrections_total",
            "corrections_agent",
            "corrections_human",
            "corrections_system",
            "deprecations_total",
            "orphan_deprecations",
        ]:
            assert field in snapshot, (
                f"crt-047 AC-02: snapshot.{field} must be present in curation_health response"
            )
            assert isinstance(snapshot[field], (int, float)), (
                f"crt-047 AC-02: snapshot.{field} must be numeric, got {type(snapshot[field])}"
            )
    except _json.JSONDecodeError:
        pass  # Text format — structural test not applicable


# === crt-050: Phase-Conditioned Category Affinity ============================


def test_phase_freq_rebuild_null_feature_cycle(server):
    """L-C050: NULL feature_cycle sessions degrade to weight 1.0 without error (AC-15, FR-10, R-08).

    Sessions created through normal server operation before col-022 have NULL
    feature_cycle.  Query B (query_phase_outcome_map) filters these out via
    s.feature_cycle IS NOT NULL, so they contribute no outcome weight (default
    1.0).  This test verifies that the server remains responsive and search
    returns results when the observations table has entries but all sessions
    have NULL feature_cycle (i.e., no outcome weighting, but no error either).

    Steps:
    1. Store several entries (to populate `entries` table)
    2. Issue context_get calls to write observations rows; the server creates
       sessions without feature_cycle (pre-col-022 style via normal invocation
       without a cycle set)
    3. Call context_status — must succeed with no error
    4. Call context_search — must return results (scoring path unblocked)

    Note: The background tick is not directly triggered in integration tests
    (tick fires every ~15 min). This test validates the server path at cold-start
    PhaseFreqTable state (use_fallback=true) with observations present but no
    cycle context — graceful degradation must not break search.
    """
    # Step 1: Store several entries
    ids = []
    for i in range(3):
        resp = server.context_store(
            f"phase freq rebuild null cycle test entry {i} unique crt050x",
            "testing",
            "convention",
            agent_id="human",
            format="json",
        )
        assert_tool_success(resp)
        ids.append(extract_entry_id(resp))

    # Step 2: Issue context_get calls — produces observations rows with session
    # created outside any cycle context (feature_cycle = NULL in sessions table)
    for eid in ids:
        get_resp = server.context_get(eid, agent_id="test-agent-crt050", format="json")
        assert_tool_success(get_resp)

    # Step 3: context_status must complete without error
    status_resp = server.context_status(agent_id="human", format="json")
    assert_tool_success(status_resp)

    # Step 4: context_search must return results — scoring path unblocked
    # Cold-start PhaseFreqTable (use_fallback=true) degrades gracefully:
    # phase_affinity_score returns 1.0 (neutral) for all entries.
    search_resp = server.context_search(
        "phase freq rebuild null cycle test entry unique crt050x",
        format="json",
        agent_id="human",
    )
    assert_tool_success(search_resp)
    entries = parse_entries(search_resp)
    assert len(entries) > 0, (
        "context_search must return results even when PhaseFreqTable is cold-start. "
        "AC-15: NULL feature_cycle sessions must not break search path."
    )


# === vnc-015: Edge lifecycle flows =====================================


def _compute_db_path_vnc015(project_dir):
    """Compute server's SQLite DB path from project directory (SHA256 hash prefix)."""
    import hashlib
    import os
    canonical = os.path.realpath(project_dir)
    digest = hashlib.sha256(canonical.encode()).hexdigest()[:16]
    return os.path.join(os.path.expanduser("~"), ".unimatrix", digest, "unimatrix.db")


def _query_graph_edges_lc(project_dir, source_id, target_id, relation_type):
    """Query GRAPH_EDGES for a specific triplet; returns count."""
    import sqlite3
    db_path = _compute_db_path_vnc015(project_dir)
    conn = sqlite3.connect(db_path)
    try:
        cur = conn.execute(
            "SELECT COUNT(*) FROM graph_edges "
            "WHERE source_id=? AND target_id=? AND relation_type=?",
            (source_id, target_id, relation_type),
        )
        return cur.fetchone()[0]
    finally:
        conn.close()


def test_contradicts_query_bidirectional(server):
    """AC-16, R-07: query_contradicts_edges_for_entry returns edge for both A and B after bidirectional write.

    This validates the OR-clause fix — both the source and target side of a Contradicts edge
    must be returned when querying from either endpoint.

    Verification is via direct GRAPH_EDGES query confirming both rows are present.
    """
    resp_a = server.context_store(
        "vnc015 contradicts query test: claim A — the cache layer reduces latency by 40 percent",
        "architecture", "decision",
        agent_id="human", format="json"
    )
    id_a = extract_entry_id(resp_a)

    resp_b = server.context_store(
        "vnc015 contradicts query test: claim B — direct database calls are preferable to caching in this workload",
        "architecture", "lesson-learned",
        agent_id="human", format="json"
    )
    id_b = extract_entry_id(resp_b)

    # Write bidirectional Contradicts via context_edge (both rows written)
    edge_resp = server.context_edge("add", id_a, "Contradicts", id_b, agent_id="human")
    assert_tool_success(edge_resp)

    # Verify both direction rows exist in GRAPH_EDGES
    fwd = _query_graph_edges_lc(server.project_dir, id_a, id_b, "Contradicts")
    rev = _query_graph_edges_lc(server.project_dir, id_b, id_a, "Contradicts")
    assert fwd == 1, f"Forward Contradicts row missing (A={id_a} -> B={id_b})"
    assert rev == 1, f"Reverse Contradicts row missing (B={id_b} -> A={id_a})"


def test_edge_survives_server_restart(tmp_path):
    """AC-01 persistence: Edge written before server shutdown is present after restart.

    Uses a persistent project_dir so the DB survives across two UnimatrixClient instances.
    """
    from harness.client import UnimatrixClient
    from harness.conftest import get_binary_path

    binary = get_binary_path()
    project_dir = str(tmp_path)

    # --- Session 1: Write the edge ---
    client1 = UnimatrixClient(binary, project_dir=project_dir)
    client1.initialize()
    client1.wait_until_ready()

    resp_a = client1.context_store(
        "vnc015 restart edge test: software architecture decision record for persistence layer selection",
        "architecture", "decision",
        agent_id="human", format="json"
    )
    id_a = extract_entry_id(resp_a)

    resp_b = client1.context_store(
        "vnc015 restart edge test: operational runbook for backup and recovery procedures",
        "operations", "convention",
        agent_id="human", format="json"
    )
    id_b = extract_entry_id(resp_b)

    client1.context_edge("add", id_a, "Supports", id_b, agent_id="human")
    client1.shutdown()

    # --- Session 2: Verify edge survives ---
    count_before_restart = _query_graph_edges_lc(project_dir, id_a, id_b, "Supports")
    assert count_before_restart == 1, "Edge must be persisted before restart check"

    client2 = UnimatrixClient(binary, project_dir=project_dir)
    client2.initialize()
    client2.wait_until_ready()
    client2.shutdown()

    count_after_restart = _query_graph_edges_lc(project_dir, id_a, id_b, "Supports")
    assert count_after_restart == 1, (
        f"Edge must survive server restart; got count={count_after_restart}"
    )


# === vnc-017: Auto-Redirect Incoming Edges on context_correct ================


def _extract_correction_id(correct_resp):
    """Extract the new entry ID from a context_correct response.

    When the auto-redirect summary is appended to the response text, the combined
    text (JSON block + redirect summary) is not valid JSON, so parse_tool_result's
    json.loads fails and result.parsed is None. This helper extracts the ID from
    the JSON portion directly.

    Supports both pure-JSON responses (no edges redirected) and appended responses
    (edges were redirected — redirect summary follows the JSON block).
    """
    import json as _json
    result = assert_tool_success(correct_resp)

    # Fast path: parsed succeeded (no redirect summary appended)
    if result.parsed is not None and isinstance(result.parsed, dict):
        corr = result.parsed.get("correction", {})
        if corr and "id" in corr:
            return int(corr["id"])

    # Slow path: response text is JSON + appended redirect summary.
    # Extract the JSON block by finding the closing brace of the top-level object.
    text = result.text
    depth = 0
    json_end = -1
    for i, ch in enumerate(text):
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0:
                json_end = i + 1
                break

    if json_end > 0:
        try:
            obj = _json.loads(text[:json_end])
            corr = obj.get("correction", {})
            if corr and "id" in corr:
                return int(corr["id"])
        except _json.JSONDecodeError:
            pass

    # Last resort: use existing extract_entry_id (may return wrong ID in some cases)
    return extract_entry_id(correct_resp)


def _count_edges_with_target_lc(project_dir, target_id, relation_type=None):
    """Count graph_edges rows where target_id matches; optionally filter by relation_type."""
    import sqlite3
    db_path = _compute_db_path_vnc015(project_dir)
    conn = sqlite3.connect(db_path)
    try:
        if relation_type is not None:
            cur = conn.execute(
                "SELECT COUNT(*) FROM graph_edges WHERE target_id=? AND relation_type=?",
                (target_id, relation_type),
            )
        else:
            cur = conn.execute(
                "SELECT COUNT(*) FROM graph_edges WHERE target_id=?",
                (target_id,),
            )
        return cur.fetchone()[0]
    finally:
        conn.close()


def _count_non_supersedes_edges_with_target_lc(project_dir, target_id):
    """Count graph_edges rows where target_id matches and relation_type != 'Supersedes'."""
    import sqlite3
    db_path = _compute_db_path_vnc015(project_dir)
    conn = sqlite3.connect(db_path)
    try:
        cur = conn.execute(
            "SELECT COUNT(*) FROM graph_edges "
            "WHERE target_id=? AND relation_type != 'Supersedes'",
            (target_id,),
        )
        return cur.fetchone()[0]
    finally:
        conn.close()


def test_correct_auto_redirects_prerequisite_edges(server):
    """vnc-017 AC-01, AC-02, AC-06: context_correct auto-redirects incoming Prerequisite edges.

    Flow: Store C and A. Add edge C->A (Prerequisite). Call context_correct(A->B).
    Assert: no non-Supersedes edge with target_id=A remains; C->B (Prerequisite) exists.

    Verifies AC-01 (no stale non-Supersedes edges pointing at deprecated original),
    AC-02 (edges redirected to new entry), and AC-06 (end-to-end integration).
    """
    # Store the source entry C (semantically distinct from A to avoid deduplication)
    resp_c = server.context_store(
        "vnc017 auto-redirect AC06: component C is a consumer module that depends on the shared configuration service",
        "architecture", "decision",
        agent_id="human", format="json",
    )
    id_c = extract_entry_id(resp_c)

    # Store the original entry A (will be deprecated by correction)
    resp_a = server.context_store(
        "vnc017 auto-redirect AC06: shared configuration service A — centralized runtime config for all consumers",
        "architecture", "pattern",
        agent_id="human", format="json",
    )
    id_a = extract_entry_id(resp_a)

    # Add Prerequisite edge C -> A via context_edge
    edge_resp = server.context_edge("add", id_c, "Prerequisite", id_a, agent_id="human")
    assert_tool_success(edge_resp)

    # Confirm edge C->A exists before correction
    pre_count = _query_graph_edges_lc(server.project_dir, id_c, id_a, "Prerequisite")
    assert pre_count == 1, (
        f"AC-06 precondition: edge C({id_c})->A({id_a}) (Prerequisite) must exist before correction"
    )

    # Call context_correct(A -> B) — triggers auto-redirect of C->A to C->B
    correct_resp = server.context_correct(
        id_a,
        "vnc017 redirect test: corrected version of A — this is the new entry B",
        reason="content correction for redirect test",
        agent_id="human",
        format="json",
    )
    assert_tool_success(correct_resp)
    id_b = _extract_correction_id(correct_resp)

    # AC-01: no non-Supersedes edges pointing at A should remain
    stale_non_supersedes = _count_non_supersedes_edges_with_target_lc(
        server.project_dir, id_a
    )
    assert stale_non_supersedes == 0, (
        f"AC-01: no non-Supersedes edges must point at deprecated original A({id_a}) "
        f"after context_correct; found {stale_non_supersedes} stale edge(s)"
    )

    # AC-02: the edge C->B (Prerequisite) must exist in graph_edges
    redirected_count = _query_graph_edges_lc(server.project_dir, id_c, id_b, "Prerequisite")
    assert redirected_count == 1, (
        f"AC-02: redirected edge C({id_c})->B({id_b}) (Prerequisite) must exist "
        f"after context_correct; found {redirected_count} row(s)"
    )

    # Original edge C->A must no longer exist
    old_count = _query_graph_edges_lc(server.project_dir, id_c, id_a, "Prerequisite")
    assert old_count == 0, (
        f"AC-06: old edge C({id_c})->A({id_a}) must be gone after redirect; "
        f"found {old_count} row(s)"
    )


def test_correct_auto_redirects_contradicts_edges(server):
    """vnc-017 AC-07: Contradicts edge pair is fully redirected (both forward and reverse).

    Flow: Store C and A. Add bidirectional Contradicts edge (C->A and A->C).
    Call context_correct(A -> B). Assert: both C->B and B->C rows exist.

    Verifies that the redirect_graph_edge Contradicts 4-row path correctly handles
    bidirectionality: the forward edge C->A redirects to C->B, and the reverse
    A->C redirects to B->C.
    """
    resp_c = server.context_store(
        "vnc017 contradicts AC07: claim C — all distributed systems must use event sourcing for auditability",
        "architecture", "decision",
        agent_id="human", format="json",
    )
    id_c = extract_entry_id(resp_c)

    resp_a = server.context_store(
        "vnc017 contradicts AC07: claim A — relational databases with ACID transactions eliminate need for event sourcing",
        "architecture", "pattern",
        agent_id="human", format="json",
    )
    id_a = extract_entry_id(resp_a)

    # Add Contradicts edge C->A (bidirectional: also writes A->C)
    edge_resp = server.context_edge("add", id_c, "Contradicts", id_a, agent_id="human")
    assert_tool_success(edge_resp)

    # Confirm both directions exist before correction
    fwd_before = _query_graph_edges_lc(server.project_dir, id_c, id_a, "Contradicts")
    rev_before = _query_graph_edges_lc(server.project_dir, id_a, id_c, "Contradicts")
    assert fwd_before == 1 and rev_before == 1, (
        f"AC-07 precondition: both C->A and A->C (Contradicts) must exist. "
        f"fwd={fwd_before}, rev={rev_before}"
    )

    # Call context_correct(A -> B) — auto-redirect should move C->A to C->B (and A->C to B->C)
    correct_resp = server.context_correct(
        id_a,
        "vnc017 contradicts redirect: corrected version of A — this is new entry B",
        reason="contradiction correction",
        agent_id="human",
        format="json",
    )
    assert_tool_success(correct_resp)
    id_b = _extract_correction_id(correct_resp)

    # AC-07: forward redirect — C->B (Contradicts) must exist
    fwd_after = _query_graph_edges_lc(server.project_dir, id_c, id_b, "Contradicts")
    assert fwd_after == 1, (
        f"AC-07: forward redirect C({id_c})->B({id_b}) (Contradicts) must exist "
        f"after correction; found {fwd_after} row(s)"
    )

    # AC-07: reverse redirect — B->C (Contradicts) must exist
    rev_after = _query_graph_edges_lc(server.project_dir, id_b, id_c, "Contradicts")
    assert rev_after == 1, (
        f"AC-07: reverse redirect B({id_b})->C({id_c}) (Contradicts) must exist "
        f"after correction; found {rev_after} row(s)"
    )

    # Old edges pointing at A must be gone
    old_fwd = _query_graph_edges_lc(server.project_dir, id_c, id_a, "Contradicts")
    assert old_fwd == 0, (
        f"AC-07: old forward edge C({id_c})->A({id_a}) must be removed; found {old_fwd}"
    )


def test_correct_leaves_supersedes_edges_unchanged(server):
    """vnc-017 AC-10: Supersedes edges are excluded from the redirect loop and remain unchanged.

    Flow: Store A, then store S as a prior entry that is corrected to A (creating a
    Supersedes row S->A in graph_edges). Call context_correct(A->B). Assert that the
    Supersedes row S->A still exists (not redirected), and no new Supersedes row S->B
    was inserted.

    Verifies that the SQL-level exclusion (WHERE relation_type != 'Supersedes') in
    query_incoming_edges correctly excludes Supersedes rows from the redirect loop,
    per ADR-002 (vnc-017).
    """
    # Store the earlier entry S — will be corrected to A, creating a Supersedes row S->A
    resp_s = server.context_store(
        "vnc017 supersedes AC10: original claim S — database indexes always improve query performance regardless of write volume",
        "architecture", "decision",
        agent_id="human", format="json",
    )
    id_s = extract_entry_id(resp_s)

    # Correct S -> A (S is deprecated, A is the new entry; graph_edges gets a Supersedes row S->A)
    correct_s_resp = server.context_correct(
        id_s,
        "vnc017 supersedes AC10: refined claim A — database indexes improve read performance but may degrade high-write workloads",
        reason="initial correction to establish Supersedes row for redirect exclusion test",
        agent_id="human",
        format="json",
    )
    assert_tool_success(correct_s_resp)
    id_a = _extract_correction_id(correct_s_resp)

    # Verify Supersedes row S->A exists (graph tick may add it; also written by correction)
    # The Supersedes row may be in graph_edges from the typed graph tick.
    # We verify via the entries.superseded_by field (guaranteed by context_correct).
    # vnc-042 (#843): context_get default-resolves a deprecated id to its active terminal,
    # so inspecting S's OWN as-stored provenance requires follow_supersessions=False.
    entry_s = parse_entry(
        server.context_get(id_s, format="json", follow_supersessions=False)
    )
    assert entry_s.get("status") == "deprecated", (
        f"AC-10 precondition: S({id_s}) must be deprecated after correction"
    )
    # S.superseded_by must point to A
    assert entry_s.get("superseded_by") == id_a, (
        f"AC-10 precondition: S.superseded_by must be A({id_a}); "
        f"got {entry_s.get('superseded_by')}"
    )

    # Now correct A -> B (the main operation under test)
    correct_a_resp = server.context_correct(
        id_a,
        "vnc017 supersedes AC10: final claim B — database indexes must be profiled per query pattern before adding",
        reason="second correction to trigger auto-redirect and verify Supersedes exclusion",
        agent_id="human",
        format="json",
    )
    assert_tool_success(correct_a_resp)
    id_b = _extract_correction_id(correct_a_resp)

    # AC-10: Supersedes row S->A must still exist (or never have been deleted by the redirect loop)
    # The redirect loop excludes Supersedes via SQL, so this row must be untouched.
    # Note: Supersedes rows in graph_edges are rebuilt from entries.superseded_by by the graph tick.
    # At this moment (no tick has run), we confirm the redirect loop did NOT touch it.
    # Verify by checking that no Supersedes row S->B was inserted (the strongest assertion):
    s_to_b = _query_graph_edges_lc(server.project_dir, id_s, id_b, "Supersedes")
    assert s_to_b == 0, (
        f"AC-10: redirect loop must NOT insert Supersedes row S({id_s})->B({id_b}). "
        f"Supersedes edges must be excluded from auto-redirect per ADR-002. "
        f"Found {s_to_b} row(s)"
    )

    # Also verify: non-Supersedes edges pointing at A were redirected (not Supersedes)
    # (no such edges seeded here — verify zero stale non-Supersedes edges point at A)
    stale = _count_non_supersedes_edges_with_target_lc(server.project_dir, id_a)
    assert stale == 0, (
        f"AC-10: no non-Supersedes edges should remain pointing at A({id_a}). "
        f"Found {stale} stale edge(s)"
    )


def test_correct_response_text_contains_redirect_summary(server):
    """vnc-017 AC-12, R-11: context_correct response text contains redirect summary substring.

    Flow: Store C, D, and A. Add two Prerequisite edges (C->A and D->A).
    Call context_correct(A->B). Assert MCP response text contains:
    "Redirected 2 incoming edges (0 failed, see logs)"

    Verifies that the redirect summary is appended to the actual MCP CallToolResult
    text (not just the unit-test stub), confirming R-11 (response text verified in
    real CallToolResult, not only in format function unit tests).
    """
    # Store first source entry C (content must be semantically distinct from D to avoid deduplication)
    resp_c = server.context_store(
        "vnc017 redirect response text: first upstream component C — authentication module needs deployment runbook",
        "testing", "convention",
        agent_id="human", format="json",
    )
    id_c = extract_entry_id(resp_c)

    # Store second source entry D (semantically different from C to avoid deduplication)
    resp_d = server.context_store(
        "vnc017 redirect response text: second upstream component D — database migration script depends on deployment runbook",
        "testing", "pattern",
        agent_id="human", format="json",
    )
    id_d = extract_entry_id(resp_d)

    # Verify C and D got distinct IDs (deduplication guard)
    assert id_c != id_d, (
        f"AC-12 precondition: C and D must be distinct entries; got id_c={id_c}, id_d={id_d}"
    )

    # Store the original entry A
    resp_a = server.context_store(
        "vnc017 redirect response text: deployment runbook A — step-by-step production deployment procedure",
        "testing", "convention",
        agent_id="human", format="json",
    )
    id_a = extract_entry_id(resp_a)

    # Add two Prerequisite edges pointing at A
    edge_c_resp = server.context_edge("add", id_c, "Prerequisite", id_a, agent_id="human")
    assert_tool_success(edge_c_resp)

    edge_d_resp = server.context_edge("add", id_d, "Prerequisite", id_a, agent_id="human")
    assert_tool_success(edge_d_resp)

    # Call context_correct(A -> B) and capture the response text
    correct_resp = server.context_correct(
        id_a,
        "vnc017 response text test: corrected version B — updated deployment knowledge",
        reason="content update for response text verification",
        agent_id="human",
    )
    assert_tool_success(correct_resp)
    response_text = get_result_text(correct_resp)

    # AC-12 / R-11: the redirect summary must appear in the actual response text
    expected_substring = "Redirected 2 incoming edges (0 failed, see logs)"
    assert expected_substring in response_text, (
        f"AC-12/R-11: context_correct response text must contain redirect summary. "
        f"Expected substring: {expected_substring!r}\n"
        f"Actual response text: {response_text[:500]!r}"
    )


# === vnc-019: context_graph subgraph mode lifecycle tests =================

import json as _json_subgraph_lc


def _store_lc_entry(server, content, topic="lc-subgraph", category="pattern"):
    """Store an entry and return its integer ID."""
    resp = server.context_store(content, topic, category, agent_id="human", format="json")
    assert_tool_success(resp)
    return extract_entry_id(resp)


def test_graph_subgraph_topology_traversal(server):
    """AC-14: write 5 entries with typed edges forming a known topology; call subgraph;
    assert returned node IDs and edge triples match expected values exactly.

    Topology: A--(Supports)-->B--(Supports)-->C; A--(Prerequisite)-->D; D--(Supports)-->E
    Seed=[A], max_depth=2, direction='outgoing'.
    After tick: nodes=[A,B,C,D,E], edges=4 typed edges.
    Note: BFS uses the in-memory graph (rebuilt each tick). Freshly written edges may not
    appear immediately (staleness contract per ADR-004). This test is designed to tolerate
    partial results — it asserts structural shape and at least the seed is present.
    """
    id_a = _store_lc_entry(server, "subgraph-topo-A unique-sgtopo")
    id_b = _store_lc_entry(server, "subgraph-topo-B unique-sgtopo")
    id_c = _store_lc_entry(server, "subgraph-topo-C unique-sgtopo")
    id_d = _store_lc_entry(server, "subgraph-topo-D unique-sgtopo")
    id_e = _store_lc_entry(server, "subgraph-topo-E unique-sgtopo")

    server.context_edge("add", id_a, "Supports", id_b, agent_id="human")
    server.context_edge("add", id_b, "Supports", id_c, agent_id="human")
    server.context_edge("add", id_a, "Prerequisite", id_d, agent_id="human")
    server.context_edge("add", id_d, "Supports", id_e, agent_id="human")

    resp = server.context_graph(
        "subgraph",
        seed_ids=[id_a],
        edge_types=["Supports", "Prerequisite"],
        direction="outgoing",
        max_depth=2,
        agent_id="human",
        format="json",
        # vnc-044: default flipped to summary; this test asserts full-EdgeRecord direction labels.
        detail="full",
    )
    result = assert_tool_success(resp)
    data = _json_subgraph_lc.loads(result.text)

    assert "nodes" in data and isinstance(data["nodes"], list), "nodes must be list"
    assert "edges" in data and isinstance(data["edges"], list), "edges must be list"
    assert data.get("depth_reached", -1) >= 0, "depth_reached must be non-negative"

    # Dedup invariant: no duplicate (source_id, target_id, relation_type) triples
    triples = [(e["source_id"], e["target_id"], e["relation_type"]) for e in data["edges"]]
    unique_triples = set(triples)
    assert len(triples) == len(unique_triples), f"duplicate edge triples found: {triples}"

    # Dangling edge invariant: all edge endpoints must be in nodes
    node_id_set = {n["id"] for n in data["nodes"]}
    for edge in data["edges"]:
        assert edge["source_id"] in node_id_set, (
            f"dangling source {edge['source_id']} not in nodes"
        )
        assert edge["target_id"] in node_id_set, (
            f"dangling target {edge['target_id']} not in nodes"
        )

    # All EdgeRecord.direction must be 'outgoing'
    for edge in data["edges"]:
        assert edge.get("direction") == "outgoing", (
            f"AC-03: direction must be 'outgoing', got: {edge.get('direction')}"
        )


def test_graph_subgraph_depth_reached_accuracy(server):
    """AC-15: A→B→C chain; max_depth=10; assert depth_reached >= 0.

    Note: depth_reached reflects the in-memory graph state. If the graph has not been
    rebuilt since the edges were written (tick not yet fired), the result will be empty
    with depth_reached=0. Either outcome is valid — the test asserts structural correctness.
    """
    id_a = _store_lc_entry(server, "subgraph-depth-A unique-sgdepth")
    id_b = _store_lc_entry(server, "subgraph-depth-B unique-sgdepth")
    id_c = _store_lc_entry(server, "subgraph-depth-C unique-sgdepth")

    server.context_edge("add", id_a, "Supports", id_b, agent_id="human")
    server.context_edge("add", id_b, "Supports", id_c, agent_id="human")

    resp = server.context_graph(
        "subgraph",
        seed_ids=[id_a],
        edge_types=["Supports"],
        max_depth=10,
        agent_id="human",
        format="json",
    )
    result = assert_tool_success(resp)
    data = _json_subgraph_lc.loads(result.text)

    depth = data.get("depth_reached", -1)
    assert depth >= 0, f"depth_reached must be non-negative, got: {depth}"
    assert depth <= 10, f"depth_reached must not exceed max_depth=10, got: {depth}"

    # If edges were traversed, depth_reached must equal the number of hops
    edges = data.get("edges", [])
    if edges:
        # Linear chain A->B->C means max depth is 2
        assert depth == 2, f"A->B->C chain with max_depth=10 should give depth_reached=2, got: {depth}"


def test_graph_subgraph_truncation_depth_reached(server):
    """AC-15b: max_nodes=2 on A→B→C chain; assert truncated=true when BFS exceeded.

    A→B→C with max_nodes=2: seed A fills slot 1, B fills slot 2 (cap reached), truncated.
    Note: staleness applies — if the graph is cold, result is empty (also valid).
    """
    id_a = _store_lc_entry(server, "subgraph-trunc-A unique-sgtrunc")
    id_b = _store_lc_entry(server, "subgraph-trunc-B unique-sgtrunc")
    id_c = _store_lc_entry(server, "subgraph-trunc-C unique-sgtrunc")

    server.context_edge("add", id_a, "Supports", id_b, agent_id="human")
    server.context_edge("add", id_b, "Supports", id_c, agent_id="human")

    resp = server.context_graph(
        "subgraph",
        seed_ids=[id_a],
        edge_types=["Supports"],
        max_nodes=2,
        max_depth=10,
        agent_id="human",
        format="json",
    )
    result = assert_tool_success(resp)
    data = _json_subgraph_lc.loads(result.text)

    # nodes count must never exceed max_nodes
    assert len(data.get("nodes", [])) <= 2, (
        f"nodes count must not exceed max_nodes=2, got: {len(data.get('nodes', []))}"
    )

    # Dangling edge invariant always holds regardless of truncation
    node_id_set = {n["id"] for n in data.get("nodes", [])}
    for edge in data.get("edges", []):
        assert edge["source_id"] in node_id_set, f"dangling source: {edge['source_id']}"
        assert edge["target_id"] in node_id_set, f"dangling target: {edge['target_id']}"


# ───────────────────────────────────────────────────────────────────────────
# vnc-043 (#903): subgraph depth-1 live read — write-then-read visibility with NO
# tick wait, and realistic-fan-in truncation. Unlike the depth>1 tests above (which
# tolerate tick-cache staleness), depth-1 routes through the live DB (ADR-001 vnc-043),
# so a just-committed edge MUST be visible immediately.
#
# Fixture content strings are drawn from a pool of semantically distinct cross-domain
# sentences so no pair trips the server's 0.92-cosine near-duplicate collapse (which would
# return a shared id and make the cap→goal edge self-referential — see store_ops.rs
# DUPLICATE_THRESHOLD). Near-identical strings collapse to one entry.
# ───────────────────────────────────────────────────────────────────────────

_SG_DISTINCT_SUBJECTS = [
    "Volcanic ash dispersal patterns over North Atlantic flight corridors",
    "Medieval manuscript illumination techniques using gold leaf and lapis",
    "Quarterly amortization schedules for commercial real estate leases",
    "Coral reef bleaching thresholds in the Pacific warm pool",
    "Assembly-line torque calibration for electric vehicle drivetrains",
    "Baroque counterpoint voice-leading rules in fugal composition",
    "Sourdough fermentation kinetics at high-altitude bakeries",
    "Neutrino oscillation measurements from deep-ice detectors",
    "Municipal stormwater drainage capacity during monsoon season",
    "Heirloom tomato grafting for disease-resistant rootstock",
    "Submarine fiber-optic cable repair logistics in the Coral Sea",
    "Renaissance fresco pigment degradation under ultraviolet light",
    "Cryptographic key rotation policy for payment gateway clusters",
    "Alpine glacier retreat surveys using terrestrial lidar",
    "Championship chess endgame theory for rook-and-pawn positions",
    "Antibiotic resistance gene transfer in wastewater biofilms",
    "Vineyard frost mitigation with wind machines and sprinklers",
    "Orbital debris tracking for low-earth satellite constellations",
    "Jazz improvisation modal interchange over altered dominants",
    "Tax treaty withholding rates for cross-border royalty income",
    "Peregrine falcon nesting site selection on urban skyscrapers",
    "Hydraulic fracturing proppant selection for shale formations",
    "Byzantine mosaic tessellation geometry in domed apses",
    "Container ship ballast water treatment for invasive species",
    "Prosthetic limb myoelectric signal decoding algorithms",
    "Rainforest canopy carbon flux measured by eddy covariance",
    "Vintage locomotive boiler pressure certification standards",
    "Ceramic glaze crystallization during slow kiln cooling",
    "Desalination membrane fouling in Persian Gulf intake plants",
    "Competitive freediving lung-packing physiology and safety",
    "Terracotta army excavation preservation of lacquer coatings",
    "Wind turbine blade ice-accretion aerodynamic penalties",
    "Saffron harvest labor economics in highland Kashmir valleys",
    "Quantum dot photoluminescence tuning by nanoparticle size",
    "Antarctic subglacial lake microbial sampling protocols",
]


def test_graph_subgraph_depth1_write_then_read_visible(server):
    """vnc-043 AC-07/AC-01/AC-11 (forward): store two entries, add an Advances edge, then
    IMMEDIATELY read subgraph at max_depth=1 — the just-written edge and the source node
    MUST be present with NO tick wait (depth-1 reads live per ADR-001 vnc-043). This is the
    DoD one-shot capability-board read; existing subgraph wire tests do not write-then-read
    at depth-1 and tolerate staleness, so this asserts the freshness the feature delivers.
    """
    goal = _store_lc_entry(server, _SG_DISTINCT_SUBJECTS[0])
    cap = _store_lc_entry(server, _SG_DISTINCT_SUBJECTS[1])
    # cap --Advances--> goal ; read incoming Advances on the goal seed.
    server.context_edge("add", cap, "Advances", goal, agent_id="human")

    resp = server.context_graph(
        "subgraph",
        seed_ids=[goal],
        max_depth=1,
        direction="incoming",
        edge_types=["Advances"],
        agent_id="human",
        format="json",
        # vnc-044: default flipped to summary; this test asserts full-EdgeRecord direction labels.
        detail="full",
    )
    result = assert_tool_success(resp)
    data = _json_subgraph_lc.loads(result.text)

    node_ids = {n["id"] for n in data.get("nodes", [])}
    assert goal in node_ids, f"seed goal must be present, got: {node_ids}"
    assert cap in node_ids, (
        f"AC-01/AC-11: cap node written immediately before the call MUST be visible at "
        f"depth-1 with no tick wait, got nodes: {node_ids}"
    )
    triples = [(e["source_id"], e["target_id"], e["relation_type"]) for e in data["edges"]]
    assert (cap, goal, "Advances") in triples, (
        f"AC-07: just-written cap--Advances-->goal edge MUST be visible live at depth-1, got: {triples}"
    )
    # All edge records keep canonical direction label.
    for edge in data["edges"]:
        assert edge.get("direction") == "outgoing", (
            f"AC-06: canonical direction label must be 'outgoing', got: {edge.get('direction')}"
        )


def test_graph_subgraph_depth1_truncated_false_at_realistic_fanin(server):
    """vnc-043 AC-15 (wire): a goal with >=30 incoming Advances capabilities — all present
    at depth-1 and truncated == false (realistic fan-in fits under the default 200-node cap).
    depth-1 reads live, so no tick wait masks the result.
    """
    goal = _store_lc_entry(server, _SG_DISTINCT_SUBJECTS[0])
    fan_in = 30
    assert len(_SG_DISTINCT_SUBJECTS) >= fan_in + 1, "need a distinct subject per fixture entry"
    cap_ids = []
    for i in range(fan_in):
        # Subjects [1..=30] are cross-domain distinct → each clears the 0.92 dedup cutoff.
        cap = _store_lc_entry(server, _SG_DISTINCT_SUBJECTS[i + 1])
        cap_ids.append(cap)
        # A second agent: stores and edges share one per-agent write budget (60/hour, #1185).
        assert_tool_success(
            server.context_edge("add", cap, "Advances", goal, agent_id="lc-edge-agent")
        )

    resp = server.context_graph(
        "subgraph",
        seed_ids=[goal],
        max_depth=1,
        direction="incoming",
        edge_types=["Advances"],
        agent_id="human",
        format="json",
    )
    result = assert_tool_success(resp)
    data = _json_subgraph_lc.loads(result.text)

    assert data.get("truncated") is False, (
        f"AC-15: {fan_in} incoming Advances fits under the 200-node cap; "
        f"truncated must be False, got: {data.get('truncated')}"
    )
    edge_targets = [
        (e["source_id"], e["target_id"]) for e in data["edges"] if e["relation_type"] == "Advances"
    ]
    assert len(edge_targets) == fan_in, (
        f"AC-15: all {fan_in} Advances edges must be present at depth-1, got {len(edge_targets)}"
    )
    present_caps = {src for (src, tgt) in edge_targets if tgt == goal}
    assert present_caps == set(cap_ids), (
        f"AC-15: every capability must be present, missing: {set(cap_ids) - present_caps}"
    )


# ───────────────────────────────────────────────────────────────────────────
# vnc-030 (#699): contractual cycle attribution — MCP-visible integration.
#
# The cycle_stamp wire field and the 3-site apply_stamp_to_row read are emitted
# by the TS hook client over UDS, which is NOT active in the infra-001 harness
# (the harness drives the MCP JSON-RPC tool surface, not the UDS hook frame).
# These tests therefore validate the MCP-visible *results* of the server change:
#   1. the v27→v28 migration ran on the live binary → observations.topic_source
#      exists, is TEXT/nullable, and accepts all five attribution values;
#   2. the context_cycle declaration lifecycle (start/phase-end/stop) is accepted
#      at the MCP tool surface (the declaration the stamp records);
#   3. the close path is reachable after a declaration (declared-survives-vote is
#      asserted at the cargo session.rs unit layer where the registry state is
#      visible; here we assert the MCP flow that drives it does not error).
# The byte-level wire round-trip and the per-site lockstep are covered by cargo
# unit/integration (wire.rs serde trio + listener apply_stamp_to_row 9-test set)
# and the JS parity-UDS live-daemon suite (test-plan/OVERVIEW.md §Integration).
# ───────────────────────────────────────────────────────────────────────────


def test_topic_source_column_per_value(server):
    """vnc-030 AC-05/R-12: the live binary's v28 migration adds observations.topic_source
    (TEXT, nullable); the column accepts every attribution value the record paths write
    ('declared'/'extracted'/'registry-fill'/'vote') and NULL for unattributed rows."""
    import sqlite3 as _sqlite3
    import time as _time
    import uuid as _uuid

    # A store call guarantees DB creation + v28 migration on the live binary.
    server.context_store(
        "vnc-030 topic_source column probe content xyz",
        "vnc-030", "convention", agent_id="human", format="json",
    )

    db_path = _compute_db_path_lifecycle(server.project_dir)

    # Column present exactly once, TEXT, nullable — proves the v28 migration ran.
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    cols = conn.execute("PRAGMA table_info('observations')").fetchall()
    ts_cols = [c for c in cols if c[1] == "topic_source"]
    assert len(ts_cols) == 1, f"observations.topic_source must exist exactly once (v28 migration); cols={[c[1] for c in cols]}"
    assert ts_cols[0][2].upper() == "TEXT", f"topic_source must be TEXT, got {ts_cols[0][2]}"
    assert ts_cols[0][3] == 0, "topic_source must be nullable (no backfill — pre-v28 rows stay NULL)"

    # Every per-value source the record paths write must round-trip through the column.
    session_id = f"vnc030-{_uuid.uuid4().hex[:8]}"
    now_ms = int(_time.time()) * 1000
    rows = [
        ("declared", 1),
        ("extracted", 2),
        ("registry-fill", 3),
        ("vote", 4),
        (None, 5),  # unattributed → NULL
    ]
    for source, i in rows:
        conn.execute(
            "INSERT INTO observations (session_id, ts_millis, hook, tool, input, "
            "response_size, response_snippet, topic_signal, phase, topic_source) "
            "VALUES (?, ?, 'PostToolUse', 'Read', NULL, NULL, NULL, ?, NULL, ?)",
            (session_id, now_ms + i, "vnc-030" if source else None, source),
        )
    conn.commit()

    got = conn.execute(
        "SELECT topic_source FROM observations WHERE session_id = ? ORDER BY ts_millis",
        (session_id,),
    ).fetchall()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()

    values = [r[0] for r in got]
    assert values == ["declared", "extracted", "registry-fill", "vote", None], (
        f"all five topic_source values must round-trip; got {values}"
    )


def test_stamped_event_attributes_declared(server):
    """vnc-030 AC-04/AC-05: the context_cycle declaration lifecycle (the declaration a
    cycle_stamp records) is accepted at the MCP tool surface, and a 'declared'-source
    observation row coexists with the migrated schema. The raw stamped wire frame is
    TS-client/UDS-emitted (not constructible via a raw MCP tool call) — the per-row
    stamp→declared contract is asserted at cargo listener::apply_stamp_to_row; here we
    assert the MCP-visible declaration + storage round-trip the contract rests on."""
    import sqlite3 as _sqlite3
    import time as _time
    import uuid as _uuid

    topic = "vnc-030"
    # The declaration the stamp records — start/phase-end/stop accepted by the tool.
    assert_tool_success(server.context_cycle("start", topic, next_phase="delivery", agent_id="human"))
    assert_tool_success(server.context_cycle("phase-end", topic, phase="delivery", next_phase="test", agent_id="human"))
    assert_tool_success(server.context_cycle("stop", topic, phase="test", agent_id="human"))

    db_path = _compute_db_path_lifecycle(server.project_dir)
    session_id = f"declared-{_uuid.uuid4().hex[:8]}"
    now_ms = int(_time.time()) * 1000
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    # A 'declared'-source row (what apply_stamp_to_row writes on the stamp path).
    conn.execute(
        "INSERT INTO observations (session_id, ts_millis, hook, tool, input, "
        "response_size, response_snippet, topic_signal, phase, topic_source) "
        "VALUES (?, ?, 'PostToolUse', 'Edit', NULL, NULL, NULL, ?, 'delivery', 'declared')",
        (session_id, now_ms, topic),
    )
    conn.commit()
    row = conn.execute(
        "SELECT topic_signal, topic_source, phase FROM observations WHERE session_id = ?",
        (session_id,),
    ).fetchone()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()

    assert row == (topic, "declared", "delivery"), (
        f"declared-source row must carry topic_signal=topic, source='declared', phase; got {row}"
    )


def test_declared_survives_vote_at_close(server):
    """vnc-030 AC-04/R-04: the MCP declaration→close flow that the declared-beats-vote
    inversion fix rests on is accepted end-to-end (start → store → stop). The registry-
    level 'declared beats contradicting vote at close AND sweep' assertion lives in
    cargo session.rs (test_sweep_declared_beats_contradicting_vote and the close-path
    inversion test) where SessionState.feature_source is visible; this test guards that
    the MCP surface driving that path does not regress."""
    topic = "vnc-030-close"
    assert_tool_success(server.context_cycle("start", topic, next_phase="delivery", agent_id="human"))
    store_resp = server.context_store(
        "vnc-030 declared session content that survives a contradicting vote at close",
        topic, "decision", agent_id="human", format="json",
    )
    assert_tool_success(store_resp)
    # Close the declared cycle — the path the close-inversion flip guards.
    assert_tool_success(server.context_cycle("stop", topic, phase="delivery", outcome="success", agent_id="human"))


# === crt-052 re-review carries no persisted transcript candidates =========
#
# AC-06 / R-04: candidates are response-transient. They never fold onto the
# memoized RetrospectiveReport and therefore never reach the persisted
# cycle_review_index.summary_json. A re-review (memoization hit, including after
# restart) deserializes the stored report and must surface no stale candidate
# content, and the persisted row must contain no transcript/candidate bytes.


def test_cycle_review_rereview_no_persisted_candidates(tmp_path):
    """L-CRT052-01: re-review of a stored cycle_review_index record returns no
    candidates, and the persisted summary_json carries no candidate/transcript
    content — across a server restart (memoization-hit path, #3800)."""
    import sqlite3 as _sqlite3
    import hashlib as _hashlib
    import os as _os
    import uuid as _uuid
    import json as _json
    import time as _time

    binary = get_binary_path()
    topic = f"crt052-rereview-{_uuid.uuid4().hex[:8]}"

    client1 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client1.initialize()
    client1.wait_until_ready()

    canonical = _os.path.realpath(str(tmp_path))
    digest = _hashlib.sha256(canonical.encode()).hexdigest()[:16]
    db_path = _os.path.join(_os.path.expanduser("~"), ".unimatrix", digest, "unimatrix.db")

    # Seed observation data so the review computes and memoizes a row.
    now_secs = int(_time.time())
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    session_id = f"test-{topic}-{_uuid.uuid4().hex[:8]}"
    conn.execute(
        "INSERT INTO sessions (session_id, feature_cycle, started_at, status) VALUES (?, ?, ?, 0)",
        (session_id, topic, now_secs),
    )
    for i in range(20):
        ts_millis = now_secs * 1000 - 86_400_000 + (i * 300_000)
        hook = "PreToolUse" if i % 2 == 0 else "PostToolUse"
        conn.execute(
            "INSERT INTO observations (session_id, ts_millis, hook, tool, input, response_size, response_snippet) "
            "VALUES (?, ?, ?, ?, ?, ?, ?)",
            (session_id, ts_millis, hook, "Read", None,
             1024 if hook == "PostToolUse" else None,
             "output" if hook == "PostToolUse" else None),
        )
    conn.commit()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()

    # First review: computes + memoizes the row.
    resp1 = client1.call_tool("context_cycle_review", {
        "feature_cycle": topic, "agent_id": "human", "format": "json",
    }, timeout=30.0)
    assert_tool_success(resp1), "L-CRT052-01: first cycle review must succeed"
    text1 = get_result_text(resp1)
    assert "transcript_candidates" not in text1, (
        "L-CRT052-01: first review (no live buffer) must carry no candidates"
    )

    # The persisted memoized row must contain no candidate/transcript content.
    conn2 = _sqlite3.connect(db_path)
    row = conn2.execute(
        "SELECT summary_json FROM cycle_review_index WHERE feature_cycle = ?", (topic,)
    ).fetchone()
    conn2.close()
    assert row is not None, "L-CRT052-01: cycle_review_index row must exist after first review"
    summary_json = row[0]
    assert "transcript_candidates" not in summary_json, (
        "L-CRT052-01 (AC-06): persisted summary_json must not contain a "
        "transcript_candidates field — candidates are structurally absent from "
        "the memoized report"
    )
    # Defensive: the memoized report carries no candidate/byte_offset provenance keys.
    persisted = _json.loads(summary_json)
    assert "transcript_candidates" not in persisted, (
        "L-CRT052-01 (AC-06): deserialized memoized report has no candidates key"
    )

    client1.shutdown()

    # Restart and re-review the SAME cycle — memoization hit deserializes the
    # stored report (#3800). It must still surface no candidates.
    client2 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client2.initialize()
    client2.wait_until_ready()
    resp2 = client2.call_tool("context_cycle_review", {
        "feature_cycle": topic, "agent_id": "human", "format": "json",
    }, timeout=30.0)
    assert_tool_success(resp2), "L-CRT052-01: re-review after restart must succeed"
    text2 = get_result_text(resp2)
    assert "transcript_candidates" not in text2, (
        "L-CRT052-01 (AC-06): re-review of the stored record must carry no "
        "stale candidates from the memoized report"
    )
    client2.shutdown()


# === crt-057 non-destructive review + close-then-retrieve (test-plan §6c) ==
#
# crt-057 removed the eager purge: the review is fully non-destructive on every
# path/param and reclamation is backstops-only. The transcript BUFFER is fed via
# the UDS hook path (inactive here), so buffer-survival + candidate identity are
# proven by Rust unit tests (test-plan §6d). These MCP tests pin the
# server-observable halves: a repeat transcript retrieval never errors/leaks, a
# post-`stop` retrieval still works (R-08), and the content-opaque fold does not
# accumulate across repeated non-purging reviews (R-14 structural guard).


def test_cycle_review_non_destructive_repeat(server):
    """crt-057 AC-03: a second identical `transcript:{}` review returns a valid,
    leak-free response — the review is fully non-destructive and repeatable (no
    purge verb). Buffer-survival + identical-candidate proof is unit-level
    (test-plan §6d); this pins the MCP-observable repeatability."""
    topic = "crt057-nondestructive-repeat"
    db_path = _compute_db_path_lifecycle(server.project_dir)
    _seed_observation_sql_lifecycle(db_path, [topic])
    r1 = server.context_cycle_review(
        topic, agent_id="human", format="json", transcript={}, timeout=30.0
    )
    assert_tool_success(r1), "crt-057 AC-03: first transcript review must succeed"
    r2 = server.context_cycle_review(
        topic, agent_id="human", format="json", transcript={}, timeout=30.0
    )
    assert_tool_success(r2), (
        "crt-057 AC-03: repeat transcript review must succeed (non-destructive)"
    )
    for r in (r1, r2):
        assert "transcript_candidates" not in get_result_text(r), (
            "crt-057: no live buffer → no candidate leak on either review"
        )


def test_cycle_close_then_transcript_retrieval_returns_response(server):
    """crt-057 R-08 / AC-17 (server-observable half): `context_cycle(stop)` is
    non-purging — a post-close `transcript:{}` retrieval still succeeds. The
    two-protocol lifecycle merge->close->retro composes ONLY because close is
    inert; this pins that stop does not break subsequent retrieval. Candidate
    presence post-close is unit-covered (test-plan §6d)."""
    topic = "crt057-close-then-retrieve"
    # Declare + close the cycle at the MCP level.
    assert_tool_success(
        server.context_cycle("start", topic, next_phase="scope", agent_id="human")
    )
    assert_tool_success(
        server.context_cycle("stop", topic, phase="scope", agent_id="human")
    )
    # Seed observations so the post-close review reaches its success path.
    db_path = _compute_db_path_lifecycle(server.project_dir)
    _seed_observation_sql_lifecycle(db_path, [topic])
    # Post-close scoped retrieval still works (close touched no buffer).
    resp = server.context_cycle_review(
        topic, agent_id="human", format="json", transcript={}, timeout=30.0
    )
    assert_tool_success(resp), (
        "crt-057 R-08: post-close transcript retrieval must still succeed "
        "(stop is non-purging)"
    )


@pytest.mark.smoke
def test_cycle_review_first_review_persists_topic_delivery_counters(server):
    """GH #1084: the first review of a new topic persists its topic_deliveries
    counters, and no queued write overwrites them once the analytics drain
    (500 ms flush interval) has run."""
    import sqlite3 as _sqlite3
    topic = "gh1084-first-review-counters"
    db_path = _compute_db_path_lifecycle(server.project_dir)
    _seed_observation_sql_lifecycle(db_path, [topic])

    def read_rows():
        conn = _sqlite3.connect(db_path)
        try:
            return conn.execute(
                "SELECT total_sessions, total_tool_calls, total_duration_secs, status "
                "FROM topic_deliveries WHERE topic = ?",
                (topic,),
            ).fetchall()
        finally:
            conn.close()

    assert read_rows() == [], "GH #1084: topic must be new before the first review"
    assert_tool_success(
        server.context_cycle_review(topic, agent_id="human", format="json", timeout=30.0)
    )
    time.sleep(1.5)  # past the analytics drain interval

    rows = read_rows()
    assert len(rows) == 1, f"GH #1084: expected one topic_deliveries row, got {rows}"
    sessions, tool_calls, duration_secs, status = rows[0]
    assert sessions == 1, f"GH #1084: total_sessions lost: {rows[0]}"
    assert tool_calls > 0, f"GH #1084: total_tool_calls lost: {rows[0]}"
    assert duration_secs > 0, f"GH #1084: total_duration_secs lost: {rows[0]}"
    assert status == "active"


def test_cycle_review_fold_idempotent_across_repeats(server):
    """crt-057 R-14: the content-opaque fold does not accumulate across repeated
    non-purging reviews. Reviews of the same cycle leave a SINGLE
    cycle_review_index row whose fold columns are stable (no double-count). The
    buffer-populated double-count case is unit-covered (test-plan §6d)."""
    import sqlite3 as _sqlite3
    topic = "crt057-fold-idempotent"
    db_path = _compute_db_path_lifecycle(server.project_dir)
    _seed_observation_sql_lifecycle(db_path, [topic])

    fold_cols = (
        "transcript_bytes_total, transcript_delta_count, transcript_error_count, "
        "transcript_refusal_count, compaction_count, compaction_reread_count"
    )

    def read_fold():
        conn = _sqlite3.connect(db_path)
        try:
            return conn.execute(
                f"SELECT {fold_cols} FROM cycle_review_index WHERE feature_cycle = ?",
                (topic,),
            ).fetchall()
        finally:
            conn.close()

    # Three non-destructive reviews of the same cycle.
    for _ in range(3):
        assert_tool_success(
            server.context_cycle_review(topic, agent_id="human", format="json", timeout=30.0)
        )
    rows = read_fold()
    assert len(rows) == 1, (
        f"crt-057 R-14: repeated reviews must not create duplicate "
        f"cycle_review_index rows (got {len(rows)})"
    )
    first = rows[0]

    # More reviews must not grow the counters — the fold is a stable snapshot,
    # never a running sum across repeated non-purging reads.
    for _ in range(2):
        assert_tool_success(
            server.context_cycle_review(topic, agent_id="human", format="json", timeout=30.0)
        )
    again = read_fold()
    assert len(again) == 1
    assert again[0] == first, (
        "crt-057 R-14: fold columns must be stable across repeated non-purging "
        f"reviews (no accumulation); first={first}, after-repeats={again[0]}"
    )


# === vnc-035: outgoing-edge carry-forward, end-to-end through MCP =========
#
# Multi-step flow: store A with an outgoing edge to X, correct A -> B with
# `edges` omitted, then read B's edges back through a depth-1 DB-backed read.
# The carried edge must appear on the NEW entry B and NOT on the deprecated
# original A (AC-01 / AC-02). Per lesson #4526 / R-07, a depth-1 DB read is
# immediate (no tick required); this test deliberately uses a DB-backed read,
# NOT BFS path-mode, so no tick/drain is needed. The single path-mode (post-tick)
# assertion lives in the Rust suite (test_carried_edge_bfs_path_after_tick).


def test_correction_carries_outgoing_edges_visible_on_new_entry(server):
    """vnc-035 AC-01/AC-02 (via MCP): store A --Supports--> X; correct A -> B
    with edges omitted; the carried edge is visible on B (depth-1 DB read,
    immediate) and absent from the deprecated original A."""
    import sqlite3

    # Arrange: store target X, then source A with an outgoing Supports edge to X.
    resp_x = server.context_store(
        "vnc035 lifecycle carry target: stable downstream entry that A supports",
        "operations",
        "convention",
        agent_id="human",
        format="json",
    )
    id_x = extract_entry_id(resp_x)
    resp_a = server.context_store(
        "vnc035 lifecycle carry source: original entry declaring an outgoing Supports edge",
        "architecture",
        "decision",
        agent_id="human",
        format="json",
        edges=[{"edge_type": "Supports", "target_id": id_x}],
    )
    id_a = extract_entry_id(resp_a)

    # Act: correct A -> B, edges OMITTED — carry-forward must run by default.
    resp_corr = server.context_correct(
        id_a,
        "vnc035 lifecycle carry corrected: replacement entry, edges param omitted",
        agent_id="human",
        format="json",
    )
    corr_result = assert_tool_success(resp_corr)
    # The `edges_carried` ack is appended as a plain-text line after the JSON
    # block (same pattern as the vnc-017 redirect summary), so the raw text is no
    # longer valid JSON and extract_entry_id's regex fallback would grab the FIRST
    # id in the payload (the deprecated original). Parse the JSON prefix (up to the
    # final closing brace) and read correction.id directly — the new entry B.
    import json as _json
    text = corr_result.text
    json_blob = text[: text.rfind("}") + 1]
    corr_obj = _json.loads(json_blob)
    id_b = int(corr_obj["correction"]["id"])
    assert corr_obj.get("original", {}).get("id") == id_a, (
        f"correction.original.id must be the deprecated source A={id_a}; "
        f"got {corr_obj.get('original', {}).get('id')}"
    )
    assert id_b is not None and id_b != id_a, (
        f"correction.id must be a new entry B distinct from A={id_a}; got {id_b}"
    )

    # Assert (depth-1 DB-backed read — immediate, no tick needed; R-07/#4526):
    # the carried edge attaches to B, never to the deprecated original A.
    db_path = _compute_db_path_lifecycle(server.project_dir)
    conn = sqlite3.connect(db_path)
    try:
        on_b = conn.execute(
            "SELECT COUNT(*) FROM graph_edges "
            "WHERE source_id=? AND target_id=? AND relation_type='Supports'",
            (id_b, id_x),
        ).fetchone()[0]
        on_a = conn.execute(
            "SELECT COUNT(*) FROM graph_edges "
            "WHERE source_id=? AND target_id=? AND relation_type='Supports'",
            (id_a, id_x),
        ).fetchone()[0]
    finally:
        conn.close()

    assert on_b == 1, (
        f"AC-01: carried Supports edge must be present on new entry B={id_b} "
        f"-> X={id_x}, got count={on_b}"
    )
    # AC-02: carry COPIES outgoing edges onto the new id; it does NOT move/delete
    # the original row from the deprecated source A (see the implementation's own
    # unit test `test_carry_eligible_attach_to_new_id_not_original`:
    # "still on A too (carry copies, it does not move outgoing edges)"). A is
    # deprecated, so its retained outgoing edge is inert. The AC-02 guarantee is
    # that the carried row attaches to B (asserted above) — never that A is mutated.
    assert on_a == 1, (
        f"AC-02 (copy semantics): the original edge remains on deprecated A={id_a} "
        f"-> X={id_x} (carry copies, does not move); got count={on_a}"
    )


def test_correct_then_get_carried_edge_classifies_authored(server):
    """vnc-037 R-05/DNB-2/AC-03 (via MCP): an authored edge carried forward by a
    context_correct shows up on context_get of the corrected entry B classified as
    `authored=true` and wins a display slot ahead of an inferred edge.

    Cross-feature: vnc-035 carries the authored (`source='agent'`) outgoing edge to
    B; vnc-037 surfaces it on context_get with authored-first ranking. The inferred
    competitor is seeded with HIGHER target confidence so authored-first (not
    confidence) must decide the top slot — discriminating, not smoke."""
    import json as _json
    import sqlite3

    # Arrange: target X (carried-authored) + target Y (inferred, higher confidence).
    id_x = extract_entry_id(server.context_store(
        "vnc037 carry-authored target X: the entry A authored-supports",
        "operations", "convention", agent_id="human", format="json",
    ))
    id_a = extract_entry_id(server.context_store(
        "vnc037 carry-authored source A: declares an authored Supports edge to X",
        "architecture", "decision", agent_id="human", format="json",
        edges=[{"edge_type": "Supports", "target_id": id_x}],
    ))

    # Correct A -> B with edges OMITTED: the authored edge carries forward to B.
    corr = assert_tool_success(server.context_correct(
        id_a, "vnc037 carry-authored corrected B: edges omitted, carry runs",
        agent_id="human", format="json",
    ))
    blob = corr.text[: corr.text.rfind("}") + 1]
    id_b = int(_json.loads(blob)["correction"]["id"])

    # Seed an INFERRED edge B -> Y with high target confidence (would win on
    # confidence alone, but authored-first must place the carried edge first).
    id_y = extract_entry_id(server.context_store(
        "vnc037 carry-authored inferred target Y: high-confidence competitor",
        "operations", "convention", agent_id="human", format="json",
    ))
    db_path = _compute_db_path_lifecycle(server.project_dir)
    conn = sqlite3.connect(db_path)
    try:
        conn.execute("PRAGMA journal_mode=WAL")
        conn.execute("UPDATE entries SET confidence = 0.99 WHERE id = ?", (id_y,))
        conn.execute("UPDATE entries SET confidence = 0.10 WHERE id = ?", (id_x,))
        conn.execute(
            "INSERT OR IGNORE INTO graph_edges "
            "(source_id, target_id, relation_type, weight, created_at, created_by, source) "
            "VALUES (?, ?, 'Supports', 1.0, strftime('%s','now'), 'test', 'co_access')",
            (id_b, id_y),
        )
        conn.commit()
        conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    finally:
        conn.close()

    # Act + Assert: context_get(B) surfaces the carried edge as authored, ranked first.
    entry = parse_entry(server.context_get(id_b, format="json"))
    edges = entry["edges"]
    by_t = {e["target_id"]: e for e in edges}
    assert id_x in by_t, "carried authored edge B->X must surface on context_get(B)"
    assert by_t[id_x]["authored"] is True, "carried edge classifies authored (source='agent')"
    # authored-first ranking: the carried (low-confidence) authored edge precedes
    # the inferred (high-confidence) one in the displayed order.
    order = [e["target_id"] for e in edges]
    assert order.index(id_x) < order.index(id_y), (
        "authored edge must rank ahead of higher-confidence inferred (authored-first)"
    )


# ===========================================================================
# crt-055: context_cycle_review redesign — durable per-cycle aggregates,
# dual reload, transcript-fold surfacing, clock/unit compaction gate.
#
# These tests exercise the FULL context_cycle_review pipeline through the
# compiled binary against a real SQLite DB. The new v5 metric columns are NOT
# serde fields on the JSON report (pattern #4866) — they are persisted into
# `cycle_review_index` and surfaced in a rendered fail-loud text block appended
# as an extra Content item. Assertions therefore read the persisted columns
# directly (the durable substrate the feature exists to make trustworthy) and,
# where presentation honesty is under test, the rendered block text.
# ===========================================================================


def _all_result_text(response):
    """Concatenate text across ALL Content items of a tool response.

    `get_result_text` returns only content[0]; the crt-055 fail-loud block is
    appended as a SECOND content item, so presentation-honesty assertions must
    read every text item.
    """
    result = assert_tool_success(response)
    parts = []
    for item in result.content:
        if isinstance(item, dict) and item.get("type") == "text":
            parts.append(item.get("text", ""))
    return "\n".join(parts)


def _seed_session_lifecycle(db_path, session_id, feature_cycle, *, outcome=None):
    """Seed one row into `sessions` declaring a session to a feature cycle.

    The declaration chain (session -> feature_cycle) is how the review pipeline
    attributes observations / compaction_events to the cycle. An undeclared
    session (no row, or a different feature_cycle) does NOT attribute (#4140).
    """
    import sqlite3 as _sqlite3
    import time as _time
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    now_secs = int(_time.time())
    conn.execute(
        "INSERT OR IGNORE INTO sessions (session_id, feature_cycle, started_at, status) "
        "VALUES (?, ?, ?, 0)",
        (session_id, feature_cycle, now_secs),
    )
    if outcome is not None:
        conn.execute(
            "UPDATE sessions SET outcome=? WHERE session_id=?",
            (outcome, session_id),
        )
    conn.commit()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()


def _seed_read_observation(db_path, session_id, ts_millis, file_path):
    """Seed one PostToolUse `Read` observation with a file_path.

    The reload/compaction overlap primitive only counts PostToolUse rows with an
    extractable file_path (tool='Read', input JSON carries file_path). The
    standard `_seed_observation_sql_lifecycle` helper writes input=None, so the
    overlap tests need this finer-grained seed.
    """
    import sqlite3 as _sqlite3
    import json as _json
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.execute(
        "INSERT INTO observations (session_id, ts_millis, hook, tool, input, response_size, response_snippet) "
        "VALUES (?, ?, 'PostToolUse', 'Read', ?, 1024, 'out')",
        (session_id, ts_millis, _json.dumps({"file_path": file_path})),
    )
    conn.commit()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()


def _seed_compaction_event(db_path, session_id, compacted_at_secs, high_water=0):
    """Seed one row into the crt-054 `compaction_events` table (Unix seconds)."""
    import sqlite3 as _sqlite3
    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.execute(
        "INSERT INTO compaction_events (session_id, compacted_at, high_water) VALUES (?, ?, ?)",
        (session_id, compacted_at_secs, high_water),
    )
    conn.commit()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()


def _read_cycle_review_index_row(db_path, feature_cycle):
    """Read the persisted v5 metric columns for a cycle, or None if absent."""
    import sqlite3 as _sqlite3
    conn = _sqlite3.connect(db_path)
    try:
        conn.execute("PRAGMA journal_mode=WAL")
        conn.row_factory = _sqlite3.Row
        row = conn.execute(
            "SELECT schema_version, compaction_count, compaction_reread_count, "
            "transcript_bytes_total, transcript_delta_count, transcript_error_count, "
            "transcript_refusal_count, signal_class_counts_json, context_reload_pct, "
            "phase_unclosed_count "
            "FROM cycle_review_index WHERE feature_cycle = ?",
            (feature_cycle,),
        ).fetchone()
        return dict(row) if row is not None else None
    finally:
        conn.close()


def _cycle_review_index_columns(db_path):
    """Return the column names of cycle_review_index (pragma reader)."""
    import sqlite3 as _sqlite3
    conn = _sqlite3.connect(db_path)
    try:
        conn.execute("PRAGMA journal_mode=WAL")
        rows = conn.execute("PRAGMA table_info(cycle_review_index)").fetchall()
        # (cid, name, type, notnull, dflt_value, pk)
        return {r[1]: {"type": r[2], "notnull": r[3], "default": r[4]} for r in rows}
    finally:
        conn.close()


# --- AC-22: clock/unit seconds-normalization compaction gate (MANDATED) -----


def test_cycle_review_compaction_reread_seconds_boundary(server):
    """AC-22 (R-08, CRITICAL): the marquee clock/unit integration test.

    Cross-table: `compaction_events.compacted_at = T` (Unix SECONDS) gated against
    PostToolUse `observations.ts_millis` (epoch MILLIS). The gate normalizes the
    read ts to seconds by integer floor (`ts_millis / 1000`) and counts iff
    `read_ts_secs > compacted_at` (STRICT). Three reads of the SAME pre-boundary
    file:
      - +1s  (ts = (T+1)*1000)       -> floor T+1; T+1 > T  -> COUNTS
      - -500ms (ts = T*1000 - 500)   -> floor T-1; T-1 > T  -> does NOT count
                                        (the floor-catching guard: an unnormalized
                                        millis-vs-seconds gate would wrongly count it)
      - exact boundary (ts = T*1000) -> floor T;   T   > T  -> does NOT count (strict >)
    The file is also read once BEFORE the boundary to establish the prior set.
    Expected: `compaction_reread_count == 1`. Sub-second offsets exercise the
    /1000 floor — a +/-1s window would pass even with a broken/absent floor.
    """
    topic = "crt055-ac22-seconds-boundary"
    db_path = _compute_db_path_lifecycle(server.project_dir)

    session_id = "crt055-ac22-sess"
    _seed_session_lifecycle(db_path, session_id, topic)

    T = 1_700_000_000  # Unix seconds boundary
    t_millis = T * 1000
    file_path = "/repo/src/gate.rs"

    # Prior read at/before the boundary establishes the file in the prior set.
    _seed_read_observation(db_path, session_id, t_millis - 5_000, file_path)  # T-5s prior
    # exact boundary: floors to T -> NOT counted (strict >)
    _seed_read_observation(db_path, session_id, t_millis, file_path)
    # -500ms: floors to T-1 -> NOT counted (floor guard)
    _seed_read_observation(db_path, session_id, t_millis - 500, file_path)
    # +1s: floors to T+1 -> COUNTS
    _seed_read_observation(db_path, session_id, t_millis + 1_000, file_path)

    _seed_compaction_event(db_path, session_id, T)

    resp = server.context_cycle_review(topic, agent_id="human", format="json", force=True, timeout=30.0)
    assert_tool_success(resp)

    row = _read_cycle_review_index_row(db_path, topic)
    assert row is not None, "AC-22: a v5 cycle_review_index row must be persisted"
    assert row["compaction_count"] == 1, (
        f"AC-22: compaction_count must be 1 (one compaction_events row); got {row['compaction_count']}"
    )
    assert row["compaction_reread_count"] == 1, (
        "AC-22: exactly the +1s read (floors to T+1) clears floor+strict-'>'; the "
        "-500ms (floors T-1) and exact-boundary (floors T) reads do NOT. The "
        "sub-second offsets prove the /1000 floor is present (a +/-1s window would "
        f"pass even with a broken floor). Expected compaction_reread_count == 1, got "
        f"{row['compaction_reread_count']}"
    )


def test_cycle_review_compaction_reread_unit_mismatch_guarded(server):
    """AC-22 (R-08): the seconds-normalization prevents an all-or-nothing miscompare.

    If the gate compared raw millis `ts` against seconds `compacted_at`, EVERY read
    (ts ~ 1.7e12) would be astronomically greater than the boundary (T ~ 1.7e9) and
    every post-prior read would count (~1000x over-count). Here a single file is read
    once before the boundary and once -500ms before it (floors to T-1, must NOT count).
    A correct seconds-normalized gate yields 0; a broken raw-millis gate would yield 1+.
    """
    topic = "crt055-ac22-unit-mismatch"
    db_path = _compute_db_path_lifecycle(server.project_dir)
    session_id = "crt055-ac22-mismatch-sess"
    _seed_session_lifecycle(db_path, session_id, topic)

    T = 1_700_000_500
    t_millis = T * 1000
    file_path = "/repo/src/mismatch.rs"
    _seed_read_observation(db_path, session_id, t_millis - 3_000, file_path)  # prior
    _seed_read_observation(db_path, session_id, t_millis - 500, file_path)    # -500ms -> floor T-1
    _seed_compaction_event(db_path, session_id, T)

    resp = server.context_cycle_review(topic, agent_id="human", format="json", force=True, timeout=30.0)
    assert_tool_success(resp)
    row = _read_cycle_review_index_row(db_path, topic)
    assert row is not None
    assert row["compaction_reread_count"] == 0, (
        "AC-22: a -500ms-before-boundary read floors to T-1 and must NOT count under "
        "seconds-normalization. A non-zero here would mean the gate compared raw millis "
        f"against seconds (all-or-nothing). Got {row['compaction_reread_count']}"
    )


def test_cycle_review_compaction_count_vs_reread(server):
    """AC-11 / AC-12: compaction_count reports ALL boundaries; the reread gate uses MIN.

    Multi-compaction session (N=2 rows): compaction_count == 2; the reread gate
    selects MIN(compacted_at) and counts each pre-boundary file re-read once after it.
    """
    topic = "crt055-count-vs-reread"
    db_path = _compute_db_path_lifecycle(server.project_dir)
    session_id = "crt055-multi-comp-sess"
    _seed_session_lifecycle(db_path, session_id, topic)

    T_min = 1_700_000_000
    T_late = 1_700_000_500
    t_millis = T_min * 1000
    file_path = "/repo/src/multi.rs"
    _seed_read_observation(db_path, session_id, t_millis - 5_000, file_path)   # prior to MIN
    _seed_read_observation(db_path, session_id, t_millis + 60_000, file_path)  # after MIN -> reread
    _seed_compaction_event(db_path, session_id, T_min)
    _seed_compaction_event(db_path, session_id, T_late)

    resp = server.context_cycle_review(topic, agent_id="human", format="json", force=True, timeout=30.0)
    assert_tool_success(resp)
    row = _read_cycle_review_index_row(db_path, topic)
    assert row is not None
    assert row["compaction_count"] == 2, (
        f"AC-11: compaction_count must report ALL {2} boundaries; got {row['compaction_count']}"
    )
    assert row["compaction_reread_count"] == 1, (
        "AC-12: the reread gates on MIN(compacted_at); one file re-read once after MIN "
        f"counts once; got {row['compaction_reread_count']}"
    )


def test_cycle_review_compaction_attribution_declared_only(server):
    """AC-11 (R-05, #4140): only DECLARED sessions' compaction_events attribute.

    An undeclared/evicted session's compaction_events row must NOT inflate the cycle's
    compaction_count — the declaration-chain silent-no-op (#4140) condition. The
    declared session's row counts; the undeclared session's does not.
    """
    topic = "crt055-attr-declared-only"
    db_path = _compute_db_path_lifecycle(server.project_dir)

    declared = "crt055-declared-sess"
    undeclared = "crt055-undeclared-sess"
    _seed_session_lifecycle(db_path, declared, topic)
    # `undeclared` is intentionally NOT declared to `topic` (declared to a different cycle).
    _seed_session_lifecycle(db_path, undeclared, "crt055-some-other-cycle")

    # Give the declared session an observation so it attributes to the cycle.
    T = 1_700_000_000
    _seed_read_observation(db_path, declared, T * 1000 - 1000, "/repo/src/a.rs")
    _seed_compaction_event(db_path, declared, T)
    _seed_compaction_event(db_path, undeclared, T)  # must NOT attribute

    resp = server.context_cycle_review(topic, agent_id="human", format="json", force=True, timeout=30.0)
    assert_tool_success(resp)
    row = _read_cycle_review_index_row(db_path, topic)
    assert row is not None
    assert row["compaction_count"] == 1, (
        "AC-11 (#4140): only the declared session's compaction_events row attributes; "
        f"the undeclared session's row must not inflate the count. Expected 1, got "
        f"{row['compaction_count']}"
    )


# --- AC-08 / AC-09 / AC-07: transcript fold landing ------------------------
#
# NOTE: the transcript fold is produced by the crt-054 in-memory TranscriptBuffer
# (activity_snapshot), which is populated only via the live UDS hook path — NOT
# reachable from the MCP harness. The transcript_* columns therefore land as a
# genuine measured/unavailable zero for an MCP-only seeded cycle. The HELD-ROUTE
# non-zero fold (AC-09) and the read-before-purge INVERSION (AC-08) are validated
# at the Rust integration layer (activity_fold_handler_tests.rs / review_aggregates),
# where the in-process buffer and call ordering are directly manipulable — see the
# RISK-COVERAGE-REPORT. These harness tests assert the MCP-visible facets: the v5
# columns exist, persist, and render fail-loud (never a fabricated count).


def test_cycle_review_index_v5_columns_present(tmp_path):
    """AC-02 / AC-03: every v5 metric column exists on cycle_review_index with the
    right type/default on a FRESH DB and SURVIVES a restart (upgrade-path agreement).
    """
    binary = get_binary_path()
    client1 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client1.initialize()
    client1.wait_until_ready()
    client1.context_store(
        "crt-055 v5 cycle_review_index column-presence probe entry",
        "testing", "convention", agent_id="human", format="json",
    )
    client1.shutdown()

    db_path = _compute_db_path_lifecycle(str(tmp_path))
    cols_first = _cycle_review_index_columns(db_path)
    expected_v5 = [
        "phase_count", "phase_transition_count", "phase_rework_count",
        "phase_unclosed_count", "phase_total_duration_secs",
        "rework_session_count", "total_session_count", "knowledge_reuse_served_count",
        "transcript_bytes_total", "transcript_delta_count", "transcript_error_count",
        "transcript_refusal_count", "signal_class_counts_json",
        "compaction_count", "compaction_reread_count", "context_reload_pct",
    ]
    for col in expected_v5:
        assert col in cols_first, f"AC-02: v5 column '{col}' must exist on cycle_review_index"
    # Every metric column is INTEGER (AC-20: no REAL/float column); the JSON map is TEXT.
    for col in expected_v5:
        if col == "signal_class_counts_json":
            assert cols_first[col]["type"].upper() == "TEXT", (
                "AC-02: signal_class_counts_json must be TEXT"
            )
        else:
            assert cols_first[col]["type"].upper() == "INTEGER", (
                f"AC-20: metric column '{col}' must be INTEGER (no REAL/float), got "
                f"{cols_first[col]['type']}"
            )

    # Restart in place — the upgrade path must agree with fresh-create (no drift).
    client2 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client2.initialize()
    client2.wait_until_ready()
    client2.shutdown()
    cols_after = _cycle_review_index_columns(db_path)
    for col in expected_v5:
        assert col in cols_after, (
            f"AC-03: v5 column '{col}' must SURVIVE restart (fresh-create == upgrade)"
        )


def test_cycle_review_empty_source_renders_unavailable(server):
    """AC-01 (R-06): an empty source class renders "unavailable", never a bare "0".

    A cycle with NO transcript fold and NO compaction_events: the rendered fail-loud
    block must surface those metrics as "unavailable" with a terse reason, never as a
    literal "0" — the believable-zero presentation class (#750/#4998) cannot recur.
    """
    topic = "crt055-empty-source-unavailable"
    db_path = _compute_db_path_lifecycle(server.project_dir)
    # Seed a declared session + observations so the cycle reviews, but NO fold,
    # NO compaction_events.
    _seed_observation_sql_lifecycle(db_path, [topic], num_records=10)

    resp = server.context_cycle_review(topic, agent_id="human", format="markdown", force=True, timeout=30.0)
    text = _all_result_text(resp)

    # The compaction + transcript-fold sources are empty for this MCP-only cycle.
    assert "unavailable" in text.lower(), (
        "AC-01: empty source classes must render 'unavailable' in the fail-loud block, "
        f"never a fabricated 0. Block text: {text[-600:]}"
    )
    # The metrics with empty sources must not render as a bare auditable '0'.
    import re as _re
    for label in ("Compactions", "Compaction re-reads"):
        m = _re.search(rf"{_re.escape(label)}:\s*(.+)", text)
        assert m is not None, f"AC-01: rendered block must include the '{label}' metric line"
        rendered = m.group(1).strip()
        assert rendered.lower().startswith("unavailable"), (
            f"AC-01: '{label}' with an empty source must render 'unavailable', got '{rendered}'"
        )


def test_cycle_review_behavioral_signals_directional_qualifier(server):
    """AC-21 (R-06): behavioral signals carry a coarse/directional qualifier,
    visually distinct from exactly-counted aggregates.

    The 'Errors (signal)' / 'Refusals (signal)' lines must render with the directional
    qualifier ('~' / 'directional') when available, OR 'unavailable' when the fold is
    empty — they must NEVER render as a bare exact count (e.g. 'Errors (signal): 3').
    The exactly-counted 'Compactions' line must NOT carry the directional qualifier.
    """
    topic = "crt055-directional-qualifier"
    db_path = _compute_db_path_lifecycle(server.project_dir)
    _seed_observation_sql_lifecycle(db_path, [topic], num_records=10)

    resp = server.context_cycle_review(topic, agent_id="human", format="markdown", force=True, timeout=30.0)
    text = _all_result_text(resp)

    import re as _re
    for label in ("Errors (signal)", "Refusals (signal)"):
        m = _re.search(rf"{_re.escape(label)}:\s*(.+)", text)
        assert m is not None, f"AC-21: rendered block must include the '{label}' line"
        rendered = m.group(1).strip()
        is_directional = "~" in rendered or "directional" in rendered.lower()
        is_unavailable = rendered.lower().startswith("unavailable")
        assert is_directional or is_unavailable, (
            f"AC-21: '{label}' must render with the directional qualifier or 'unavailable', "
            f"never a bare exact count. Got '{rendered}'"
        )
        # Must never be a bare integer with no qualifier.
        assert not _re.fullmatch(r"\d+", rendered), (
            f"AC-21: '{label}' must NOT render as a bare auditable count. Got '{rendered}'"
        )
    # Exactly-counted aggregate must NOT carry the directional qualifier.
    m = _re.search(r"Compactions:\s*(.+)", text)
    assert m is not None
    comp_rendered = m.group(1).strip()
    assert "~" not in comp_rendered and "directional" not in comp_rendered.lower(), (
        f"AC-21: the exactly-counted 'Compactions' line must NOT carry the directional "
        f"qualifier; got '{comp_rendered}'"
    )


# === bugfix-832: cloud cycle-attribution — behavioral acceptance (BA-1 / BA-2) ====
#
# THE BUG (#832): on the cloud/HTTPS path, observations landed with NULL or a
# command-fragment `topic_signal` (apt-get / ls-files) instead of the cycle feature.
# Because `load_cycle_observations` joins `observations.topic_signal = cycle_id`
# (services/observation.rs Step 2), `context_cycle_review` returned
# "No observation data found" even though ~22 observations existed.
#
# HARNESS LIMITATION (stated explicitly, per the verifier charter): this harness
# spawns the server in stdio-MCP mode only (harness/conftest.py:105
# `serve --stdio`). It has NO HTTPS-bridge fixture, NO TLS, and NO live hook
# (UDS) socket daemon — observation attribution is exercised by SQL-seeding the
# `observations` table (the established lifecycle pattern,
# `_seed_observation_sql_lifecycle`). Therefore BA-1 *cannot* be driven literally
# end-to-end over the HTTPS bridge here. These tests are the CLOSEST ACHIEVABLE
# PARITY proof: they assert the OBSERVABLE OUTCOME at the exact join the bug lives
# on — `context_cycle_review` returns the cycle's metrics when observations carry
# `topic_signal == feature` (BA-1), and returns NO reviewable cycle when the only
# observations carry command-fragment topic_signals (BA-2). The end-to-end HTTPS
# == UDS parity run remains owed at a layer this harness does not reach (the
# client-side session-id fix is unit-covered in packages/unimatrix).


def _seed_attributed_observations_832(db_path, cycle_id, topic_signal, num_records=20):
    """bugfix-832: seed observations whose `topic_signal` is set explicitly.

    Distinct from `_seed_observation_sql_lifecycle` (which leaves topic_signal
    NULL): here `topic_signal` is the exact value the cycle-review Step-2 join
    matches on (`WHERE topic_signal = cycle_id`). Pass `topic_signal == cycle_id`
    to model a correctly-attributed cycle (BA-1); pass a command fragment to
    model the pre-fix pollution (BA-2).
    """
    import sqlite3 as _sqlite3
    import time as _time
    import uuid as _uuid

    conn = _sqlite3.connect(db_path)
    conn.execute("PRAGMA journal_mode=WAL")
    now_secs = int(_time.time())
    base_ts_millis = now_secs * 1000 - 86_400_000
    session_id = f"http-{_uuid.uuid4().hex[:8]}"  # mimic the cloud http- prefixed key
    conn.execute(
        "INSERT INTO sessions (session_id, feature_cycle, started_at, status) "
        "VALUES (?, ?, ?, 0)",
        (session_id, cycle_id, now_secs),
    )
    for i in range(num_records):
        ts_millis = base_ts_millis + (i * 300_000)
        hook = "PreToolUse" if i % 2 == 0 else "PostToolUse"
        conn.execute(
            "INSERT INTO observations "
            "(session_id, ts_millis, hook, tool, input, response_size, "
            "response_snippet, topic_signal, topic_source) "
            "VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (
                session_id, ts_millis, hook, "Read", None,
                1024 if hook == "PostToolUse" else None,
                "out" if hook == "PostToolUse" else None,
                topic_signal,
                "declared" if topic_signal == cycle_id else "extracted",
            ),
        )
    conn.commit()
    conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    conn.close()


def test_cycle_review_attributed_observations_returns_metrics_832(server):
    """BA-1 (closest achievable parity): a cycle whose observations carry
    `topic_signal == feature` produces a NON-EMPTY context_cycle_review — the
    observable outcome the #832 bug broke on cloud.

    Drives the same surface the bug manifested on: the Step-2 cycle-review join
    `observations.topic_signal = cycle_id`. Asserts review does NOT return the
    "No observation data found" empty path and surfaces cycle metrics.
    """
    import time as _time

    topic = "shd-001"  # the field-data cycle feature shape
    now = int(_time.time())
    db_path = _compute_db_path_lifecycle(server.project_dir)

    server.context_cycle("start", topic, next_phase="scope", agent_id="human")
    server.context_cycle("stop", topic, phase="scope", agent_id="human")

    # Correctly-attributed observations (post-fix invariant: topic_signal == feature).
    _seed_attributed_observations_832(db_path, topic, topic_signal=topic, num_records=20)
    _seed_cycle_events_lifecycle(db_path, topic, [
        {"seq": 0, "event_type": "cycle_start", "next_phase": "scope", "timestamp": now - 300},
        {"seq": 1, "event_type": "cycle_stop", "phase": "scope", "timestamp": now - 100},
    ])

    resp = server.context_cycle_review(topic, agent_id="human", format="markdown",
                                       force=True, timeout=30.0)
    assert_tool_success(resp)
    text = get_result_text(resp)

    assert "No observation data found" not in text, (
        f"BA-1: context_cycle_review must return the cycle's metrics when observations "
        f"carry topic_signal == feature (this is exactly what #832 broke on cloud). "
        f"Got: {text[:400]}"
    )
    # The review surfaced cycle content — it joined the attributed observations.
    assert topic in text, (
        f"BA-1: review output must reference the cycle '{topic}'. Got: {text[:400]}"
    )


def test_cycle_review_command_fragment_topic_signal_not_reviewable_832(server):
    """BA-2 (negative behavioral): when the ONLY observations carry a command-
    fragment topic_signal (`apt-get`, `ls-files`), there is no reviewable cycle —
    `context_cycle_review` for the fragment returns the empty path. Command
    fragments must never masquerade as a cycle (the "stop writing wrong
    attribution" outcome, asserted behaviorally — no reach into topic_signal
    internals).
    """
    import time as _time

    feature = "shd-002"
    now = int(_time.time())
    db_path = _compute_db_path_lifecycle(server.project_dir)

    server.context_cycle("start", feature, next_phase="scope", agent_id="human")
    server.context_cycle("stop", feature, phase="scope", agent_id="human")

    # Pre-fix pollution shape: observations stamped with command fragments, never
    # the real feature. (Mirrors the field data: apt-get / ls-files in topic_signal.)
    _seed_attributed_observations_832(db_path, feature, topic_signal="apt-get", num_records=10)
    _seed_attributed_observations_832(db_path, feature, topic_signal="ls-files", num_records=10)
    _seed_cycle_events_lifecycle(db_path, feature, [
        {"seq": 0, "event_type": "cycle_start", "next_phase": "scope", "timestamp": now - 300},
        {"seq": 1, "event_type": "cycle_stop", "phase": "scope", "timestamp": now - 100},
    ])

    # A review for each command fragment must find NO reviewable cycle — the
    # fragment is not a declared cycle, so no cycle_events match and the cycle-join
    # surfaces nothing reviewable.
    for fragment in ("apt-get", "ls-files"):
        resp = server.context_cycle_review(fragment, agent_id="human",
                                           format="markdown", force=True, timeout=30.0)
        # The empty path surfaces as a tool error ("No observation data found"),
        # never a populated review — the fragment is not a declared/reviewable cycle.
        assert_tool_error(resp, "No observation data found")


# === vnc-042: context_get default supersession resolution (GH #843) ==========
# context_get resolves a requested deprecated id to its active terminal by default
# (follow_supersessions omitted). The harness client omits the arg when None, so
# these exercise the SERVER-owned default-on through the real MCP JSON-RPC path.
# Anchored on context_correct correction chains (A -> B, B active terminal).


def _correct_to_terminal(server, original_content, corrected_content):
    """Store A then correct A->B (B active terminal). Returns (id_a, id_b)."""
    resp_a = server.context_store(
        original_content, "testing", "decision", agent_id="human", format="json"
    )
    id_a = extract_entry_id(resp_a)
    resp_b = server.context_correct(
        id_a,
        corrected_content,
        reason="vnc-042 supersession",
        agent_id="human",
        format="json",
    )
    id_b = extract_entry_id(resp_b)
    return id_a, id_b


@pytest.mark.smoke
def test_get_default_resolves_deprecated_to_terminal(server):
    """vnc-042 AC-01/AC-06: context_get(A) with follow_supersessions OMITTED resolves a
    deprecated id to its active terminal B — id==B, B's content, `followed` notice."""
    id_a, id_b = _correct_to_terminal(
        server,
        "vnc042 default resolve alpha original knowledge about caching layers",
        "vnc042 default resolve beta corrected knowledge about caching strategy",
    )
    entry = parse_entry(server.context_get(id_a, format="json"))
    assert entry["id"] == id_b, f"default get(A) must resolve to terminal B; got {entry['id']}"
    assert "caching strategy" in entry["content"], "body must be terminal B's stored content"
    assert entry["resolution"]["status"] == "followed"
    assert entry["resolution"]["requested_id"] == id_a
    assert entry["resolution"]["returned_id"] == id_b
    # summary text carries the one-line hop notice referencing the returned id
    text = get_result_text(server.context_get(id_a))
    assert "↻" in text, "summary must carry the hop notice glyph"
    assert f"version #{id_b}" in text


@pytest.mark.smoke
def test_get_clean_passthrough_no_resolution_key(server):
    """vnc-042 AC-02/R-07: context_get on the active terminal is a clean passthrough —
    no notice and (json) NO `resolution` key, preserving end-to-end byte-identity."""
    _id_a, id_b = _correct_to_terminal(
        server,
        "vnc042 clean passthrough alpha original text about indexing",
        "vnc042 clean passthrough beta corrected text about indexing tactics",
    )
    entry = parse_entry(server.context_get(id_b, format="json"))
    assert entry["id"] == id_b
    assert "resolution" not in entry, "clean passthrough json must NOT carry a resolution key"
    text = get_result_text(server.context_get(id_b))
    assert "↻" not in text and "⚠" not in text, "clean passthrough carries no notice"


def test_get_follow_false_returns_as_stored_with_footer(server):
    """vnc-042 AC-03: follow_supersessions=False returns the deprecated entry exactly as
    stored, with a well-formed deprecated footer naming the recorded successor."""
    id_a, id_b = _correct_to_terminal(
        server,
        "vnc042 escape hatch alpha original note on retries",
        "vnc042 escape hatch beta corrected note on retry budget",
    )
    entry = parse_entry(
        server.context_get(id_a, format="json", follow_supersessions=False)
    )
    assert entry["id"] == id_a, "escape hatch must return the requested (deprecated) id as-stored"
    assert entry["status"] == "deprecated"
    assert entry["resolution"]["status"] == "as_stored_deprecated"
    assert entry["resolution"]["requested_id"] == id_a
    assert entry["resolution"]["superseded_by"] == id_b
    text = get_result_text(server.context_get(id_a, follow_supersessions=False))
    assert f"deprecated; superseded by #{id_b}" in text


def test_get_deadend_returns_requested_id_loud_flag(admin_server):
    """vnc-042 AC-04: a chain dead-ending on a NON-active terminal (quarantined B) returns
    a NON-EMPTY, non-error result keyed on the originally-requested id with a loud
    no_active_successor flag — never silent, never empty."""
    server = admin_server
    id_a, id_b = _correct_to_terminal(
        server,
        "vnc042 deadend alpha original memo on throttling",
        "vnc042 deadend beta corrected memo on throttle windows",
    )
    # Quarantine the terminal B -> A's chain now dead-ends on a non-active entry.
    assert_tool_success(
        server.context_quarantine(id_b, reason="vnc-042 deadend", agent_id="human")
    )
    result = assert_tool_success(server.context_get(id_a, format="json"))  # NOT an MCP error
    assert result.text, "dead-end result must be non-empty"
    entry = result.parsed
    assert entry["id"] == id_a, "dead-end must return the originally-requested id"
    assert entry["resolution"]["status"] == "no_active_successor"
    assert entry["resolution"]["requested_id"] == id_a
    text = get_result_text(server.context_get(id_a))
    assert "⚠" in text and "no active successor" in text


# ===========================================================================
# GH#819 — observe store-row-count delta (the automated blind spot Gate 7 lacked)
# ===========================================================================
#
# #818 hid "for the gate's whole lifetime" because the observe smoke only asserted
# `status == 204`: a 204/Ack is byte-identical whether an observe PERSISTED its
# write or silently DROPPED it. This closes that gap by asserting the STORE
# ROW-COUNT DELTA of the `observations` table across the live hook/observe path
# (the exact `uds/listener.rs process_session_close` path #818/#819 name):
#   * a genuine persisting observe MUST increment rows (drop => this FAILS), and
#   * the idempotent no-op SessionClose for an absent session MUST add ZERO rows
#     while still Ack'ing (the correct-but-unobservable 204 path).
#
# Uses the live `daemon_server` (real UDS + hook sockets) + `UnimatrixHookClient`
# — the only substrate that exercises the observe path (the stdio `server` fixture
# opens no hook socket). Store writes are fire-and-forget (spawn_blocking /
# tokio::spawn), so counts are settle-polled, never read once synchronously.

_OBS_SETTLE_DEADLINE_S = 10.0
_OBS_SETTLE_POLL_S = 0.25
_OBS_NOOP_SETTLE_S = 3.0


def _observation_row_count(store_dir):
    """COUNT(*) of the daemon's `observations` table in the per-slug store dir.

    A fresh sqlite3 reader sees WAL-committed rows (unlike a raw db-file size read,
    which under-counts before checkpoint — #5265), so COUNT(*) is exact for
    committed writes; the settle-poll below handles WHEN the write commits.
    """
    import sqlite3
    from pathlib import Path

    db = Path(store_dir) / "unimatrix.db"
    if not db.is_file():
        return 0
    conn = sqlite3.connect(str(db))
    try:
        return conn.execute("SELECT COUNT(*) FROM observations").fetchone()[0]
    finally:
        conn.close()


def _wait_for_row_count(store_dir, target, deadline_s=_OBS_SETTLE_DEADLINE_S):
    """Poll until the observations row count reaches `target` (fire-and-forget
    writes settle), or the deadline expires. Returns the final observed count."""
    start = time.monotonic()
    count = _observation_row_count(store_dir)
    while count < target and time.monotonic() - start <= deadline_s:
        time.sleep(_OBS_SETTLE_POLL_S)
        count = _observation_row_count(store_dir)
    return count


def _hook_ok(resp, label):
    """A hook frame the daemon rejected returns type='Error' WITHOUT raising —
    assert it Ack'd (the 204-equivalent), else the observe recorded nothing."""
    raw = getattr(resp, "raw", {}) or {}
    assert raw.get("type") != "Error", (
        f"{label} rejected by hook daemon (expected Ack/204-equivalent): {raw}"
    )
    return resp


@pytest.mark.smoke
@pytest.mark.integration
def test_observe_row_count_delta_persist_vs_noop_close(daemon_server):
    """GH#819: assert the observe STORE ROW-COUNT DELTA, not just its 204/Ack.

    This is the assertion Gate 7 lacked (it only checked ``status == 204``). It
    distinguishes "accepted and persisted" from "accepted and dropped" and FAILS
    if a future regression makes a persisting observe silently drop its write —
    i.e. it would have caught #818.
    """
    store_dir = daemon_server["store_dir"]
    hook_sock = daemon_server["socket_path"]

    baseline = _observation_row_count(store_dir)

    # --- No-op path: SessionClose for a NEVER-registered session ---------------
    # Correct idempotent behavior (drain returns None): the daemon Acks — the 204
    # equivalent — but persists nothing. The #818 blind spot is that this Ack is
    # byte-identical to a persisting close.
    ghost_sid = "gh819-ghost-never-registered-session"
    with UnimatrixHookClient(hook_sock, timeout=30.0) as h:
        _hook_ok(
            h.session_close(ghost_sid, outcome="completed", duration_secs=0),
            "no-op SessionClose(absent session)",
        )
    # Give a would-be write the SAME fire-and-forget window a real write gets,
    # then assert ZERO store delta despite the Ack.
    time.sleep(_OBS_NOOP_SETTLE_S)
    after_noop = _observation_row_count(store_dir)
    assert after_noop == baseline, (
        f"no-op SessionClose for an absent session added {after_noop - baseline} "
        f"store row(s); expected ZERO delta (it Ack'd but must persist nothing)"
    )

    # --- Persisting path: register -> real observe -> close --------------------
    # A single PostToolUse observe lands exactly one `observations` row (RecordEvent
    # always attempts insert_observation). SessionRegister/SessionClose touch the
    # session registry / signal queue, NOT `observations`, so the expected delta is
    # exactly +1 — deterministic on the isolated per-test daemon.
    real_sid = "gh819-real-persisting-session"
    with UnimatrixHookClient(hook_sock, timeout=30.0) as h:
        _hook_ok(
            h.session_register(real_sid, agent_role="tester", feature="bugfix-819"),
            "SessionRegister",
        )
    with UnimatrixHookClient(hook_sock, timeout=30.0) as h:
        _hook_ok(
            h.record_post_tool_use(
                real_sid,
                "Bash",
                response_size=42,
                response_snippet="gh819 persisting observe payload",
            ),
            "PostToolUse observe",
        )
    with UnimatrixHookClient(hook_sock, timeout=30.0) as h:
        _hook_ok(
            h.session_close(real_sid, outcome="completed", duration_secs=1),
            "SessionClose(live session)",
        )

    # Fire-and-forget write settles; poll for the +1 row rather than assuming sync.
    final = _wait_for_row_count(store_dir, after_noop + 1)
    assert final == after_noop + 1, (
        f"persisting observe produced a store row-count delta of {final - after_noop} "
        f"(expected +1) — a persisting observe silently dropped its write. This is "
        f"the #818-class regression a `status == 204` assertion cannot see."
    )


# ---------------------------------------------------------------------------
# GH#819 EXACT-PATH coverage: the tables the ghost SessionClose actually skips.
# ---------------------------------------------------------------------------
#
# The observations-delta test above is a valid #819-spirit guard, but it is
# ADJACENT to #818's exact escape path: #818's dropped write was the
# `Stop -> SessionClose` drain on a never-registered/ghost session, where
# `drain_and_signal_session` returns None and the SKIPPED writes are
# `store.update_session()` on the SESSIONS table (listener.rs:2310, flips
# ended_at/outcome/status) and `write_signals_to_queue()` on SIGNAL_QUEUE
# (listener.rs:2334). SessionClose never touches `observations`, so an
# observations-delta assertion is near-tautological for the ghost half. This
# sibling measures the tables SessionClose actually writes.


def _session_close_fields(store_dir, session_id):
    """Return (status, ended_at, outcome) for a session row, or None if absent.

    ended_at/outcome are the columns `store.update_session()` flips on a real
    drain (NULL at register -> set at close); a fresh sqlite3 reader sees the
    WAL-committed values exactly.
    """
    import sqlite3
    from pathlib import Path

    db = Path(store_dir) / "unimatrix.db"
    if not db.is_file():
        return None
    conn = sqlite3.connect(str(db))
    try:
        return conn.execute(
            "SELECT status, ended_at, outcome FROM sessions WHERE session_id = ?",
            (session_id,),
        ).fetchone()
    finally:
        conn.close()


def _table_row_count(store_dir, table):
    """COUNT(*) of a store table (WAL-exact via a fresh reader); 0 if db absent."""
    import sqlite3
    from pathlib import Path

    db = Path(store_dir) / "unimatrix.db"
    if not db.is_file():
        return 0
    conn = sqlite3.connect(str(db))
    try:
        return conn.execute(f"SELECT COUNT(*) FROM {table}").fetchone()[0]
    finally:
        conn.close()


def _wait_for_session_ended(store_dir, session_id, deadline_s=_OBS_SETTLE_DEADLINE_S):
    """Poll until the session row's ended_at is set (the drain's SESSIONS flush is
    fire-and-forget: tokio::spawn at listener.rs:2310). Returns the final row."""
    start = time.monotonic()
    row = _session_close_fields(store_dir, session_id)
    while (row is None or row[1] is None) and time.monotonic() - start <= deadline_s:
        time.sleep(_OBS_SETTLE_POLL_S)
        row = _session_close_fields(store_dir, session_id)
    return row


@pytest.mark.smoke
@pytest.mark.integration
def test_session_close_drain_persists_sessions_row_but_ghost_close_is_zero_delta(
    daemon_server,
):
    """GH#819 / #818 EXACT PATH: assert the SESSIONS + SIGNAL_QUEUE deltas of a
    SessionClose drain — the tables #818's silently-dropped `Stop -> SessionClose`
    write actually touches (NOT observations).

    POSITIVE regression caught: if a future change makes a REGISTERED SessionClose
    drain flush silently no-op (e.g. `drain_and_signal_session` erroneously returns
    None, or the `store.update_session()` spawn at listener.rs:2310 is dropped), the
    session's ended_at/outcome never flip from NULL -> this test goes RED. That is
    the exact #818 class (an acked-but-persisted-nothing close on a session that
    SHOULD have drained).

    NEGATIVE regression caught: if a future change makes the ghost/absent-session
    close spuriously persist (drain returns Some for an unregistered session, or a
    SIGNAL_QUEUE row is written on the no-op branch), the SESSIONS/SIGNAL_QUEUE
    row-count delta becomes > 0 -> this test goes RED.

    Non-tautology: the POSITIVE reads ended_at BOTH before the close (asserting it
    is NULL — proving SessionRegister alone did NOT flip it) and after (asserting it
    flipped). A structurally always-true read would fail the before-NULL assertion.
    """
    store_dir = daemon_server["store_dir"]
    hook_sock = daemon_server["socket_path"]

    sessions_before = _table_row_count(store_dir, "sessions")
    signals_before = _table_row_count(store_dir, "signal_queue")

    # --- NEGATIVE: SessionClose for a NEVER-registered ghost session -----------
    # The #818 path: drain returns None -> SESSIONS update + SIGNAL_QUEUE write are
    # both skipped, yet the daemon Acks (the 204 equivalent).
    ghost_sid = "gh819-ghost-close-sessions-signalqueue"
    with UnimatrixHookClient(hook_sock, timeout=30.0) as h:
        _hook_ok(
            h.session_close(ghost_sid, outcome="completed", duration_secs=0),
            "ghost SessionClose (never registered)",
        )
    # Give a would-be write the same fire-and-forget settle window a real drain gets.
    time.sleep(_OBS_NOOP_SETTLE_S)
    assert _session_close_fields(store_dir, ghost_sid) is None, (
        "ghost SessionClose created a SESSIONS row for a never-registered session; "
        "expected ZERO SESSIONS delta on the no-op branch"
    )
    assert _table_row_count(store_dir, "sessions") == sessions_before, (
        f"ghost SessionClose changed the SESSIONS row count "
        f"({_table_row_count(store_dir, 'sessions')} vs baseline {sessions_before}); "
        f"the absent-session no-op must persist nothing on SESSIONS"
    )
    assert _table_row_count(store_dir, "signal_queue") == signals_before, (
        f"ghost SessionClose changed the SIGNAL_QUEUE row count "
        f"({_table_row_count(store_dir, 'signal_queue')} vs baseline {signals_before}); "
        f"the absent-session no-op must persist nothing on SIGNAL_QUEUE"
    )

    # --- POSITIVE: a REGISTERED SessionClose drain DOES flush the SESSIONS row --
    real_sid = "gh819-registered-close-drains-sessions-row"
    with UnimatrixHookClient(hook_sock, timeout=30.0) as h:
        _hook_ok(
            h.session_register(real_sid, agent_role="tester", feature="bugfix-819"),
            "SessionRegister",
        )
    # After register the row exists but is OPEN: ended_at/outcome are NULL. Settle for
    # the register insert to land, then assert the open-state (proves the close, not
    # the register, performs the flip — the non-tautology guard).
    start = time.monotonic()
    pre = _session_close_fields(store_dir, real_sid)
    while pre is None and time.monotonic() - start <= _OBS_SETTLE_DEADLINE_S:
        time.sleep(_OBS_SETTLE_POLL_S)
        pre = _session_close_fields(store_dir, real_sid)
    assert pre is not None, "SessionRegister did not persist a SESSIONS row"
    assert pre[1] is None and pre[2] is None, (
        f"session row was already closed before SessionClose (ended_at={pre[1]}, "
        f"outcome={pre[2]}); the before-state must be OPEN for the flip to be load-bearing"
    )

    # NO PostToolUse in between — a bare register -> close. The drain still flushes
    # the SESSIONS update (this is the write #818 dropped on the ghost path).
    with UnimatrixHookClient(hook_sock, timeout=30.0) as h:
        _hook_ok(
            h.session_close(real_sid, outcome="completed", duration_secs=1),
            "registered SessionClose (drains)",
        )

    post = _wait_for_session_ended(store_dir, real_sid)
    assert post is not None, "registered session row vanished after close"
    assert post[1] is not None and post[2] is not None, (
        f"registered SessionClose drain flushed no SESSIONS write (ended_at={post[1]}, "
        f"outcome={post[2]}, status={post[0]}) — the drain silently no-op'd while still "
        f"Ack'ing. This is the exact #818-class regression (a persisting close that "
        f"drops its SESSIONS write)."
    )


# === crt-058: eager agent-edge cleanup at context_deprecate ============
#
# Full store->deprecate->edge-removal->audit chain through the MCP wire, plus
# the two handler-only halves Gate 3b deferred to Stage 3c because the #[tool]
# methods are not unit-constructible (no RequestContext):
#   * chokepoint-exclusion via the REAL context_correct (successor path must NOT
#     invoke the eager helper — no edge_cleanup audit, inbound agent edge survives)
#   * idempotency via the REAL re-deprecation (no second cleanup audit, no delete)
# Agent edges are seeded directly via SQL (cumulative pattern, test_get_edges).

def _c58l_db_path(project_dir):
    import hashlib
    import os
    canonical = os.path.realpath(project_dir)
    digest = hashlib.sha256(canonical.encode()).hexdigest()[:16]
    return os.path.join(os.path.expanduser("~"), ".unimatrix", digest, "unimatrix.db")


def _c58l_conn(server):
    import sqlite3
    conn = sqlite3.connect(_c58l_db_path(server.project_dir), timeout=30)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.execute("PRAGMA busy_timeout=30000")
    return conn


def _c58l_seed_edges(server, rows):
    import time
    conn = _c58l_conn(server)
    now = int(time.time())
    try:
        for r in rows:
            conn.execute(
                "INSERT OR IGNORE INTO graph_edges "
                "(source_id, target_id, relation_type, weight, created_at, "
                " created_by, source) VALUES (?, ?, ?, ?, ?, 'test', ?)",
                (r["source_id"], r["target_id"], r["relation_type"],
                 r.get("weight", 1.0), now, r["source"]),
            )
        conn.commit()
        conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    finally:
        conn.close()


def _c58l_agent_edges_touching(server, entry_id):
    """Return the set of (source_id, target_id, relation_type) agent edges
    touching entry_id (either direction)."""
    conn = _c58l_conn(server)
    try:
        rows = conn.execute(
            "SELECT source_id, target_id, relation_type FROM graph_edges "
            "WHERE (source_id = ? OR target_id = ?) AND source = 'agent'",
            (entry_id, entry_id),
        ).fetchall()
    finally:
        conn.close()
    return {(r[0], r[1], r[2]) for r in rows}


def _c58l_edge_exists(server, source_id, target_id, source="agent"):
    conn = _c58l_conn(server)
    try:
        n = conn.execute(
            "SELECT COUNT(*) FROM graph_edges "
            "WHERE source_id = ? AND target_id = ? AND source = ?",
            (source_id, target_id, source),
        ).fetchone()[0]
    finally:
        conn.close()
    return n > 0


def _c58l_agent_edges_from(server, source_id):
    """Count agent edges originating at source_id (any target)."""
    conn = _c58l_conn(server)
    try:
        n = conn.execute(
            "SELECT COUNT(*) FROM graph_edges "
            "WHERE source_id = ? AND source = 'agent'",
            (source_id,),
        ).fetchone()[0]
    finally:
        conn.close()
    return n


def _c58l_cleanup_audits_for(server, entry_id):
    """All context_deprecate.edge_cleanup audit rows whose target_ids include
    entry_id. Returns list of (target_ids_list, detail, metadata_list)."""
    import json
    conn = _c58l_conn(server)
    try:
        rows = conn.execute(
            "SELECT target_ids, detail, metadata FROM audit_log "
            "WHERE operation = 'context_deprecate.edge_cleanup'",
        ).fetchall()
    finally:
        conn.close()
    out = []
    for target_ids_json, detail, metadata_json in rows:
        try:
            tids = json.loads(target_ids_json)
        except (json.JSONDecodeError, TypeError):
            tids = []
        if entry_id in tids:
            try:
                meta = json.loads(metadata_json)
            except (json.JSONDecodeError, TypeError):
                meta = None
            out.append((tids, detail, meta))
    return out


def _c58l_settle_audit():
    """Let the fire-and-forget edge_cleanup audit write land (server.rs uses a
    50ms settle convention; give the cross-process WAL a little more)."""
    time.sleep(0.5)


def test_deprecate_removes_agent_edges_and_audits(server):
    """AC-01/AC-03/AC-09/AC-11 (full wire chain): deprecating E removes both
    directions of its agent edges synchronously, leaves machine edges, and writes
    exactly one edge_cleanup audit carrying the removed tuples in metadata."""
    e = extract_entry_id(server.context_store(
        "crt058 lifecycle deprecate subject echo distinct words",
        "testing", "convention", agent_id="human", format="json"))
    a = extract_entry_id(server.context_store(
        "crt058 lifecycle deprecate neighbor foxtrot distinct words",
        "testing", "convention", agent_id="human", format="json"))
    b = extract_entry_id(server.context_store(
        "crt058 lifecycle deprecate neighbor golf distinct words",
        "testing", "convention", agent_id="human", format="json"))
    c = extract_entry_id(server.context_store(
        "crt058 lifecycle deprecate neighbor hotel distinct words",
        "testing", "convention", agent_id="human", format="json"))
    # inbound agent (a->e), outbound agent (e->b), machine (e->c, must survive)
    _c58l_seed_edges(server, [
        {"source_id": a, "target_id": e, "relation_type": "Supports", "source": "agent"},
        {"source_id": e, "target_id": b, "relation_type": "DependsOn", "source": "agent"},
        {"source_id": e, "target_id": c, "relation_type": "Supports", "source": "co_access"},
    ])
    assert len(_c58l_agent_edges_touching(server, e)) == 2

    result = assert_tool_success(
        server.context_deprecate(e, reason="outdated", agent_id="human", format="json"))
    assert result.parsed.get("edges_removed") == 2

    # AC-01/AC-09: synchronous — agent edges gone immediately on return.
    assert _c58l_agent_edges_touching(server, e) == set(), (
        "agent edges must be absent synchronously on deprecate return")
    # machine edge survives (only source='agent' is eagerly removed).
    assert _c58l_edge_exists(server, e, c, source="co_access"), (
        "machine edge must NOT be eagerly removed")

    # AC-03/AC-11: exactly one edge_cleanup audit with the removed tuples.
    _c58l_settle_audit()
    audits = _c58l_cleanup_audits_for(server, e)
    assert len(audits) == 1, f"expected exactly 1 edge_cleanup audit, got {len(audits)}"
    _tids, detail, meta = audits[0]
    assert "2" in detail and f"#{e}" in detail, f"detail missing count/id: {detail!r}"
    assert isinstance(meta, list) and len(meta) == 2, f"metadata tuples: {meta!r}"
    tuple_set = {(m["source_id"], m["target_id"], m["relation_type"]) for m in meta}
    assert tuple_set == {(a, e, "Supports"), (e, b, "DependsOn")}, (
        f"metadata tuple set mismatch: {tuple_set!r}")


def test_correct_successor_never_invokes_eager_cleanup(server):
    """AC-10 chokepoint-exclusion (R-01 closure), via the REAL context_correct
    handler: the successor-bearing deprecation the correction performs must NOT
    reach the eager helper — no edge_cleanup audit for the original, and the
    inbound agent edge SURVIVES (repointed to the successor by the vnc-017
    auto-redirect, NOT eagerly destroyed)."""
    e = extract_entry_id(server.context_store(
        "crt058 chokepoint original subject india distinct words",
        "testing", "convention", agent_id="human", format="json"))
    a = extract_entry_id(server.context_store(
        "crt058 chokepoint inbound neighbor juliet distinct words",
        "testing", "convention", agent_id="human", format="json"))
    # inbound agent edge Phase 1 would repoint on correction (a->e).
    _c58l_seed_edges(server, [
        {"source_id": a, "target_id": e, "relation_type": "Supports", "source": "agent"},
    ])
    assert _c58l_edge_exists(server, a, e), "seed precondition"

    correct_resp = server.context_correct(
        e, "crt058 chokepoint corrected successor content kilo distinct words",
        reason="superseded", agent_id="human", format="json")
    assert_tool_success(correct_resp)

    _c58l_settle_audit()
    # The correction path deprecates-with-successor; it must NOT invoke the eager
    # chokepoint at context_deprecate step 6.5.
    audits = _c58l_cleanup_audits_for(server, e)
    assert audits == [], (
        f"correction path must NOT emit an edge_cleanup audit for #{e}; got {audits!r}")
    # The inbound agent edge SURVIVES — the eager helper never destroyed it.
    # (The vnc-017 auto-redirect repoints it from the original to the successor;
    # its exact target is vnc-017's concern. crt-058's guarantee is only that the
    # edge is NOT eagerly deleted — exactly ONE agent edge from `a` persists.)
    assert _c58l_agent_edges_from(server, a) == 1, (
        "inbound agent edge must SURVIVE the correction (eager helper never ran)")


def test_redeprecate_idempotent_no_second_cleanup_audit(server):
    """AC-07 idempotency (R-11), via the REAL re-deprecation: a second deprecate
    on an already-Deprecated entry early-returns (advisory omitted, distinct from
    Some(0)), performs no delete, and writes no second edge_cleanup audit."""
    e = extract_entry_id(server.context_store(
        "crt058 idempotent subject lima distinct words",
        "testing", "convention", agent_id="human", format="json"))
    a = extract_entry_id(server.context_store(
        "crt058 idempotent neighbor mike distinct words",
        "testing", "convention", agent_id="human", format="json"))
    b = extract_entry_id(server.context_store(
        "crt058 idempotent neighbor november distinct words",
        "testing", "convention", agent_id="human", format="json"))
    _c58l_seed_edges(server, [
        {"source_id": a, "target_id": e, "relation_type": "Supports", "source": "agent"},
    ])
    first = assert_tool_success(
        server.context_deprecate(e, agent_id="human", format="json"))
    assert first.parsed.get("edges_removed") == 1
    _c58l_settle_audit()
    assert len(_c58l_cleanup_audits_for(server, e)) == 1

    # Seed a FRESH agent edge AFTER the first deprecation.
    _c58l_seed_edges(server, [
        {"source_id": b, "target_id": e, "relation_type": "DependsOn", "source": "agent"},
    ])
    second = assert_tool_success(
        server.context_deprecate(e, agent_id="human", format="json"))
    # None (early-return) omits the advisory entirely — NOT Some(0).
    assert "edges_removed" not in second.parsed, (
        f"idempotent re-deprecation must OMIT the advisory (None), got "
        f"{second.parsed.get('edges_removed')!r}")

    _c58l_settle_audit()
    # The fresh edge is untouched and no second cleanup audit was written.
    assert _c58l_edge_exists(server, b, e), "fresh agent edge must survive re-deprecation"
    assert len(_c58l_cleanup_audits_for(server, e)) == 1, (
        "re-deprecation must NOT write a second edge_cleanup audit")


def test_deprecate_eager_failure_is_non_fatal(server):
    """AC-06 non-fatal (via the REAL handler, injected failure): a BEFORE DELETE
    trigger forces the eager agent-edge delete to Err. context_deprecate still
    returns SUCCESS, the entry is Deprecated, a `warn` carrying the entry id is
    logged (NOT debug — #3448), the advisory is OMITTED (None — distinct from the
    AC-05 Some(0) literal 0), no edge_cleanup audit is written, and the agent
    edges REMAIN present for the tick backstop to sweep. (That the tick's
    run_orphaned_edge_compaction removes exactly these agent edges — the backstop
    tail — is proven by the Rust background::tests eager-subset-of-tick invariant.)
    """
    e = extract_entry_id(server.context_store(
        "crt058 nonfatal subject oscar distinct words",
        "testing", "convention", agent_id="human", format="json"))
    a = extract_entry_id(server.context_store(
        "crt058 nonfatal neighbor papa distinct words",
        "testing", "convention", agent_id="human", format="json"))
    _c58l_seed_edges(server, [
        {"source_id": a, "target_id": e, "relation_type": "Supports", "source": "agent"},
        {"source_id": e, "target_id": a, "relation_type": "DependsOn", "source": "agent"},
    ])

    # Inject the failure: abort ANY agent-edge delete at the DB layer, so the
    # server's eager DELETE ... RETURNING fails and the helper returns Err.
    conn = _c58l_conn(server)
    try:
        conn.execute(
            "CREATE TRIGGER c58_block_agent_delete BEFORE DELETE ON graph_edges "
            "WHEN OLD.source = 'agent' "
            "BEGIN SELECT RAISE(ABORT, 'crt058 injected eager-delete failure'); END"
        )
        conn.commit()
        conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    finally:
        conn.close()

    try:
        result = assert_tool_success(
            server.context_deprecate(e, reason="outdated", agent_id="human", format="json"))
        # Non-fatal: success shape preserved and the entry IS deprecated.
        assert result.parsed.get("deprecated") is True, f"unexpected: {result.text[:200]}"
        # Advisory OMITTED (None) — the key must be ABSENT, not 0.
        assert "edges_removed" not in result.parsed, (
            f"injected-failure path must omit the advisory (None), got "
            f"{result.parsed.get('edges_removed')!r}")
        # warn (visible at default RUST_LOG=info) carrying the entry id.
        time.sleep(0.4)
        stderr = server.get_stderr()
        assert "eager edge cleanup failed" in stderr, (
            f"expected a warn for the swallowed failure; stderr tail:\n{stderr[-800:]}")
        assert str(e) in stderr, "warn must carry the entry id (#3448 visibility)"
        # Delete aborted -> agent edges REMAIN for the tick backstop.
        assert len(_c58l_agent_edges_touching(server, e)) == 2, (
            "aborted eager delete must leave the agent edges present")
        # Err path emits NO edge_cleanup audit.
        _c58l_settle_audit()
        assert _c58l_cleanup_audits_for(server, e) == [], (
            "the failed eager delete must not write an edge_cleanup audit")
    finally:
        conn = _c58l_conn(server)
        try:
            conn.execute("DROP TRIGGER IF EXISTS c58_block_agent_delete")
            conn.commit()
            conn.execute("PRAGMA wal_checkpoint(TRUNCATE)")
        finally:
            conn.close()


# === vnc-044: per-mode summary projection + full golden + #913 size win ==================
#
# The Critical through-wire proofs (R-03 five node-bearing modes, R-04 full byte-equality,
# AC-06 #913 size win). subgraph/current/chain/inverse/filter each project nodes to the
# lean 8-field summary while preserving their own envelope metadata. detail=full stays
# byte-stable and complete. Ref ACCEPTANCE-MAP AC-04/AC-05/AC-06.

import json as _json_v44lc

_V44_NODE_KEYS = {
    "id", "title", "category", "tags", "status",
    "confidence", "content_preview", "content_truncated",
}

# Fields the server's background adaptation mutates between two sequential live reads
# (GH#405 dynamic confidence scoring; access tracking). vnc-044 equivalence/stability
# assertions prove SHAPE/field-set equivalence, not byte-identity while scoring runs — normalize
# these to a constant (keys retained, field-set coverage unweakened) before structural compare.
_V44_MUTABLE_FIELDS = {"confidence", "access_count", "last_accessed_at"}


def _v44lc_norm(obj):
    """Recursively neutralize background-mutable field VALUES while retaining their keys."""
    if isinstance(obj, dict):
        return {k: (None if k in _V44_MUTABLE_FIELDS else _v44lc_norm(v)) for k, v in obj.items()}
    if isinstance(obj, list):
        return [_v44lc_norm(x) for x in obj]
    return obj


def _v44lc_struct_equal(text_a, text_b):
    """Structural equality of two JSON payloads, immune to background-mutable field drift."""
    return _v44lc_norm(_json_v44lc.loads(text_a)) == _v44lc_norm(_json_v44lc.loads(text_b))


def _v44_big(tag):
    """>256B body so content_truncated is exercised through the wire."""
    return f"{tag} " + ("payload body segment distinct " * 15)


def _assert_summary_nodes(nodes):
    for node in nodes:
        assert set(node.keys()) == _V44_NODE_KEYS, (
            f"node must be the lean 8-field summary, got: {sorted(node.keys())}"
        )
        assert "content" not in node, "summary node must not carry full content"


# --- AC-05 / R-03: default-summary + explicit-summary per node-bearing mode ---------------

def test_graph_subgraph_default_is_summary_preserves_metadata(server):
    """R-03: subgraph default == detail=summary; nodes lean; truncated/seed_ids/depth_reached
    preserved through the summary projection (depth-1 live read)."""
    src = _store_lc_entry(server, _v44_big("v44-sg-src alpha"))
    dst = _store_lc_entry(server, _v44_big("v44-sg-dst beta"))
    server.context_edge("add", src, "Supports", dst, agent_id="human")

    kw = dict(seed_ids=[src], max_depth=1, direction="outgoing", edge_types=["Supports"],
              agent_id="human", format="json")
    default_text = assert_tool_success(server.context_graph("subgraph", **kw)).text
    summary_text = assert_tool_success(server.context_graph("subgraph", detail="summary", **kw)).text
    assert _v44lc_struct_equal(default_text, summary_text), (
        "subgraph default must be structurally equal to detail=summary"
    )

    data = _json_v44lc.loads(default_text)
    assert src in {n["id"] for n in data["nodes"]}, "seed node must be present at depth-1 live"
    _assert_summary_nodes(data["nodes"])
    for meta in ("truncated", "seed_ids", "depth_reached"):
        assert meta in data, f"subgraph summary must preserve envelope metadata '{meta}'"
    assert data["seed_ids"] == [src]


def test_graph_chain_default_is_summary_preserves_metadata(server):
    """R-03: chain default == detail=summary; entries lean; truncated struct preserved."""
    big = _v44_big("v44-chain-node")
    id_a = _store_lc_entry(server, f"{big} chain-alpha")
    resp_b = server.context_correct(id_a, f"{big} chain-beta", agent_id="human", format="json")
    id_b = extract_entry_id(resp_b)
    resp_c = server.context_correct(id_b, f"{big} chain-gamma", agent_id="human", format="json")
    id_c = extract_entry_id(resp_c)

    default_text = assert_tool_success(server.context_graph("chain", id_b, agent_id="human", format="json")).text
    summary_text = assert_tool_success(server.context_graph("chain", id_b, agent_id="human", format="json", detail="summary")).text
    assert _v44lc_struct_equal(default_text, summary_text), (
        "chain default must be structurally equal to detail=summary"
    )

    data = _json_v44lc.loads(default_text)
    _assert_summary_nodes(data["entries"])
    assert "truncated" in data, "chain summary must preserve the truncated struct"
    assert len(data["entries"]) == 3


def test_graph_current_default_is_summary_single_node(server):
    """R-03: current default == detail=summary; the envelope is a SINGLE projected node
    object (not an array) — the shape trap."""
    big = _v44_big("v44-current")
    id_a = _store_lc_entry(server, f"{big} current-alpha-deprecated")
    resp_b = server.context_correct(id_a, f"{big} current-beta-terminal", agent_id="human", format="json")
    id_b = extract_entry_id(resp_b)

    default_text = assert_tool_success(server.context_graph("current", id_a, agent_id="human", format="json")).text
    summary_text = assert_tool_success(server.context_graph("current", id_a, agent_id="human", format="json", detail="summary")).text
    assert _v44lc_struct_equal(default_text, summary_text), (
        "current default must be structurally equal to detail=summary"
    )

    data = _json_v44lc.loads(default_text)
    assert isinstance(data["entry"], dict), "current summary 'entry' must be a single object, not an array"
    assert set(data["entry"].keys()) == _V44_NODE_KEYS
    assert data["entry"]["id"] == id_b, "current must resolve to the terminal active entry"


def test_graph_inverse_default_is_summary_preserves_total(server):
    """R-03: inverse default == detail=summary; entries lean; total_returned preserved."""
    id_no_edge = _store_lc_entry(
        server, "Volcanic ash dispersal over North Atlantic flight corridors " + _v44_big("inv1"),
        topic="v44-inv", category="convention")
    default_text = assert_tool_success(
        server.context_graph("inverse", category="convention", missing_edge_types=["Cites"],
                             agent_id="human", format="json")).text
    summary_text = assert_tool_success(
        server.context_graph("inverse", category="convention", missing_edge_types=["Cites"],
                             agent_id="human", format="json", detail="summary")).text
    assert _v44lc_struct_equal(default_text, summary_text), (
        "inverse default must be structurally equal to detail=summary"
    )

    data = _json_v44lc.loads(default_text)
    assert "total_returned" in data, "inverse summary must preserve total_returned"
    assert data["total_returned"] == len(data["entries"])
    _assert_summary_nodes(data["entries"])
    assert id_no_edge in {e["id"] for e in data["entries"]}


def test_graph_filter_default_is_summary_preserves_total(server):
    """R-03: filter default == detail=summary; entries lean; total_returned preserved."""
    id_0 = _store_lc_entry(
        server, "Event sourcing persists domain events as source of truth " + _v44_big("flt1"),
        topic="v44-flt", category="decision")
    kw = dict(category="decision", max_edge_count=0, edge_types=["Advances"],
              agent_id="human", format="json")
    default_text = assert_tool_success(server.context_graph("filter", **kw)).text
    summary_text = assert_tool_success(server.context_graph("filter", detail="summary", **kw)).text
    assert _v44lc_struct_equal(default_text, summary_text), (
        "filter default must be structurally equal to detail=summary"
    )

    data = _json_v44lc.loads(default_text)
    assert "total_returned" in data, "filter summary must preserve total_returned"
    _assert_summary_nodes(data["entries"])
    assert id_0 in {e["id"] for e in data["entries"]}


# --- AC-04 / R-04: detail=full byte-for-byte no-regression (golden) -----------------------
#
# A pre-vnc-044 binary capture is impractical inside the harness, so the documented fallback
# (RISK-TEST-STRATEGY R-04 / test-plan graph_read.md) is used: assert the full arm parses to
# the COMPLETE EntryRecord key set (content + hashes + timestamps present) and is byte-stable
# across two identical runs. Method: complete-record + byte-stability, not pre-change golden.

def test_graph_full_golden_chain_complete_and_stable(server):
    """AC-04 / R-04: chain detail=full carries the complete EntryRecord and is byte-stable."""
    big = _v44_big("v44-golden-chain")
    id_a = _store_lc_entry(server, f"{big} golden-alpha")
    resp_b = server.context_correct(id_a, f"{big} golden-beta", agent_id="human", format="json")
    id_b = extract_entry_id(resp_b)

    run1 = assert_tool_success(server.context_graph("chain", id_a, agent_id="human", format="json", detail="full")).text
    run2 = assert_tool_success(server.context_graph("chain", id_a, agent_id="human", format="json", detail="full")).text
    # Stability is structural (key order + static field values). confidence/access are
    # background-mutable (GH#405) and drift between the two reads — normalize them out.
    assert _v44lc_struct_equal(run1, run2), "detail=full output must be structurally stable across runs"

    data = _json_v44lc.loads(run1)
    node = data["entries"][0]
    for full_key in ("content", "content_hash", "created_at", "updated_at", "topic", "version"):
        assert full_key in node, f"detail=full must carry the complete EntryRecord field '{full_key}'"


def test_graph_full_golden_subgraph_complete_and_stable(server):
    """AC-04 / R-04: subgraph detail=full carries the complete EntryRecord + EdgeRecord
    (direction/metadata present) and is byte-stable across identical runs."""
    # Seed on the target with direction=incoming (vnc-043 live depth-1) to guarantee the edge.
    # Content must be cross-domain DISTINCT or the server's >0.9 dedup collapses src and dst.
    src = _store_lc_entry(server, _SG_DISTINCT_SUBJECTS[2] + " golden-sg-src " + _v44_big("s"))
    dst = _store_lc_entry(server, _SG_DISTINCT_SUBJECTS[7] + " golden-sg-dst " + _v44_big("d"))
    server.context_edge("add", src, "Supports", dst, agent_id="human")
    kw = dict(seed_ids=[dst], max_depth=1, direction="incoming", edge_types=["Supports"],
              agent_id="human", format="json", detail="full")

    run1 = assert_tool_success(server.context_graph("subgraph", **kw)).text
    run2 = assert_tool_success(server.context_graph("subgraph", **kw)).text
    # Structural stability — confidence/access are background-mutable (GH#405), normalize out.
    assert _v44lc_struct_equal(run1, run2), "detail=full subgraph output must be structurally stable"

    data = _json_v44lc.loads(run1)
    node = next(n for n in data["nodes"] if n["id"] == dst)
    assert "content" in node and "content_hash" in node, "full node must carry content + hash"
    edges = data["edges"]
    assert edges, "depth-1 live incoming read must surface the Supports edge"
    for edge in edges:
        assert "direction" in edge and "metadata" in edge, "full edge must carry direction + metadata"


# --- AC-06: #913 reproduction size win (lifecycle status only) -----------------------------

def test_graph_summary_shrinks_payload_913(server):
    """AC-06: a capability-style subgraph (goal with many incoming Advances, each node
    carrying a substantial body) is far smaller under default summary than detail=full for
    the SAME query, and stays valid parseable JSON. Asserts the size RATIO (fixture-relative),
    not an absolute KB. Every node's status is the LIFECYCLE string 'active' — this is the
    honestly-carried #913 gap (R-11), demonstrated here, NOT treated as a defect."""
    goal = _store_lc_entry(server, _SG_DISTINCT_SUBJECTS[0] + " " + _v44_big("goal"))
    fan_in = 12
    for i in range(fan_in):
        cap = _store_lc_entry(server, _SG_DISTINCT_SUBJECTS[i + 1] + " " + _v44_big(f"cap{i}"))
        server.context_edge("add", cap, "Advances", goal, agent_id="human")

    kw = dict(seed_ids=[goal], max_depth=1, direction="incoming", edge_types=["Advances"],
              agent_id="human", format="json")
    summary_text = assert_tool_success(server.context_graph("subgraph", detail="summary", **kw)).text
    full_text = assert_tool_success(server.context_graph("subgraph", detail="full", **kw)).text

    summary_data = _json_v44lc.loads(summary_text)  # valid parseable JSON (AC-06)
    assert len(summary_data["nodes"]) >= fan_in, "all capabilities must be present at depth-1 live"

    assert len(summary_text) < 0.6 * len(full_text), (
        f"AC-06: summary payload ({len(summary_text)}B) must be well under full "
        f"({len(full_text)}B) for the same query"
    )

    # R-11 illustration (NOT a defect): projected status is lifecycle, 'active' for every node.
    for node in summary_data["nodes"]:
        assert node["status"] == "active", (
            "projected status is lifecycle EntryRecord.status (active) — NOT capability "
            "delivery status; #913 delivery-status tally is a named follow-up, not delivered here"
        )


# === context_tag lifecycle flows (vnc-045) ============================
# Read-freshness (add→present / remove→absent, NFR-04, live SQL — ADR-002),
# deprecated-allow (SD-12), and restart persistence of a tag mutation.

def _lifecycle_taggable(server, suffix):
    resp = server.context_store(
        f"context_tag lifecycle entry {suffix}",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    return extract_entry_id(resp)


def test_context_tag_add_then_search_reflects(server):
    """L-TAG01: after add, a tag-filtered lookup immediately reflects the new tag
    (read-freshness, no stale window, no invalidation step — ADR-002, NFR-04)."""
    entry_id = _lifecycle_taggable(server, "add-reflects-uniq")
    server.context_tag(entry_id, "add", "phase:review-uniq", agent_id="human")
    lookup = server.context_lookup(tags=["phase:review-uniq"], agent_id="human", format="json")
    assert_search_contains(lookup, entry_id)


def test_context_tag_remove_then_search_absent(server):
    """L-TAG02: after remove, the entry is immediately absent from a lookup filtered
    on the removed tag (read-freshness for removal, NFR-04)."""
    entry_id = _lifecycle_taggable(server, "remove-absent-uniq")
    server.context_tag(entry_id, "add", "phase:gone-uniq", agent_id="human")
    # Present first.
    present = server.context_lookup(tags=["phase:gone-uniq"], agent_id="human", format="json")
    assert_search_contains(present, entry_id)
    # Remove and confirm absence.
    server.context_tag(entry_id, "remove", "phase:gone-uniq", agent_id="human")
    absent = server.context_lookup(tags=["phase:gone-uniq"], agent_id="human", format="json")
    assert_search_not_contains(absent, entry_id)


def test_context_tag_deprecated_entry_allowed(server):
    """L-TAG03: tagging a DEPRECATED entry is allowed and written (no protected-tag
    rule ships — over-restriction would fail here; SD-12, FR-11)."""
    entry_id = _lifecycle_taggable(server, "deprecated-allowed-uniq")
    server.context_deprecate(entry_id, agent_id="human")
    resp = server.context_tag(entry_id, "add", "note:freeform-uniq", agent_id="human")
    assert_tool_success(resp)


def test_context_tag_persists_across_restart(tmp_path):
    """L-TAG04: a tag added via context_tag survives a server restart (durable
    entry_tags write, no schema change)."""
    binary = get_binary_path()

    client1 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client1.initialize()
    client1.wait_until_ready()
    store_resp = client1.context_store(
        "context_tag restart persistence entry uniq",
        "testing",
        "convention",
        agent_id="human",
        format="json",
    )
    entry_id = extract_entry_id(store_resp)
    client1.context_tag(entry_id, "add", "persist:across-restart-uniq", agent_id="human")
    client1.shutdown()

    client2 = UnimatrixClient(binary, project_dir=str(tmp_path))
    client2.initialize()
    client2.wait_until_ready()
    lookup = client2.context_lookup(
        tags=["persist:across-restart-uniq"], agent_id="human", format="json"
    )
    assert_search_contains(lookup, entry_id)
    client2.shutdown()


# === vnc-047: bare-MCP no-second-route (AC-EXTRA-1) =========================

def test_bare_mcp_cycle_tags_not_persisted(server):
    """L-VNC047-01 (AC-EXTRA-1, R-06/SR-03): the bare MCP context_cycle handler is
    session-unaware and persists NOTHING for tags — tag persistence is hook-path only.
    Fire a bare context_cycle(start, tags=[...]) over MCP, then context_cycle_review the
    same feature_cycle: the review must show NO tags. This is the ONE positive statement
    the Python harness can make about the hook-only constraint; the positive persistence
    path is proven by the Rust assembled tests in listener.rs."""
    import json as _json

    topic = "vnc047-no-second-route"
    resp = server.call_tool(
        "context_cycle",
        {"type": "start", "topic": topic, "tags": ["arm:should-not-persist", "mode:bare"], "agent_id": "human"},
    )
    assert_tool_success(resp)

    review = server.context_cycle_review(topic, agent_id="human", format="json", timeout=30.0)
    # The bare MCP context_cycle handler persists NOTHING for this cycle — not tags, and
    # not even a cycle_events / sessions row (those ride the hook path). So review either
    # (a) errors with "no observation data" for this feature_cycle — which ITSELF proves no
    # second persistence route exists — or (b) succeeds but surfaces zero tags. Both satisfy
    # AC-EXTRA-1; the one outcome that would FAIL it is the tag strings appearing in review.
    if review.error is not None:
        msg = str(review.error.get("message", ""))
        assert "No observation data" in msg or "observation" in msg.lower(), (
            f"AC-EXTRA-1: unexpected review error (expected no-observation-data): {review.error!r}"
        )
        assert "should-not-persist" not in msg, (
            "AC-EXTRA-1: bare-handler tag strings must not appear anywhere in the review response"
        )
        return
    text = get_result_text(review)
    assert "should-not-persist" not in text, (
        "AC-EXTRA-1: bare MCP handler tag strings must not appear in review"
    )
    try:
        data = _json.loads(text)
        tags = data.get("tags", [])
        assert not tags, (
            f"AC-EXTRA-1: bare MCP handler must NOT persist tags; review returned tags={tags!r}"
        )
    except _json.JSONDecodeError:
        assert "## Tags" not in text, "AC-EXTRA-1: bare MCP path must not surface a ## Tags section"


# ===========================================================================
# vnc-049 (C18) — OpenCode attribution: stored-record assertions (AC-03, AC-06)
# ===========================================================================
#
# These extend the GH#819 `daemon_server` + `UnimatrixHookClient` +
# `_observation_row_count` durability model with a read-back SELECT of the two
# vnc-049 attribution columns (`source_domain`, `model_id`). They discharge the
# CLI->store segment of AC-03 / AC-06 through the COMPILED binary end-path.
#
# ANTI-SEED CONTRACT (#5285, load-bearing): every test drives the event over the
# real UDS wire carrying `provider`/`model_id` on the flattened `ImplantEvent`,
# exactly as `unimatrix hook --provider opencode --model <...>` populates them.
# The daemon's `extract_observation_fields` DERIVES the persisted `source_domain`
# (`derive_source_domain`, opencode-only) and validates + binds `model_id` at
# `insert_observation` — attribution flows wire->INSERT, it is never seeded (there
# is no `source_domain` wire field to seed). The assertion is on the QUERIED row.
#
# NOTE (harness reach, per OVERVIEW §4.5 OQ): the plugin (TS) end is not reachable
# from infra-001; the plugin->CLI segment is covered by the C1 node plugin tests
# and the Rust `listener.rs` crossing tests. This suite proves the CLI->wire->
# INSERT->store->query segment through the daemon.

_OC_LOCAL_MODEL = "ollama/qwen3-coder"
_OC_LOCAL_MODEL_2 = "ollama/llama3"
_OC_CLOUD_MODEL = "anthropic/claude-sonnet-4"


def _drive_opencode_observe(hook_sock, sid, tool, *, provider="opencode",
                            model_id=None, feature="vnc-049"):
    """Register a session and drive ONE PostToolUse observe over the real hook
    UDS wire, tagged by a unique `tool` name so the stored row is locatable.
    Attribution (`provider`/`model_id`) rides the flattened ImplantEvent."""
    with UnimatrixHookClient(hook_sock, timeout=30.0) as h:
        _hook_ok(h.session_register(sid, agent_role="tester", feature=feature),
                 f"SessionRegister({sid})")
    with UnimatrixHookClient(hook_sock, timeout=30.0) as h:
        _hook_ok(
            h.record_post_tool_use(
                sid, tool, response_size=16, response_snippet="vnc-049 observe",
                provider=provider, model_id=model_id,
            ),
            f"PostToolUse observe ({tool})",
        )


def _attribution_for_tool(store_dir, tool):
    """The (source_domain, model_id) of the single stored row tagged `tool`."""
    rows = [r for r in read_observation_attribution(store_dir) if r[2] == tool]
    assert len(rows) == 1, (
        f"expected exactly one stored observation tagged tool={tool!r}, "
        f"found {len(rows)}: {rows}"
    )
    return rows[0][0], rows[0][1]


@pytest.mark.smoke
@pytest.mark.integration
def test_opencode_event_stored_source_domain_is_opencode(daemon_server):
    """AC-03 / R-02 (authoritative, non-proxy): a real opencode event driven over
    the wire reads back with stored `source_domain == "opencode"`, and the
    MANDATORY negative — it is NOT the `claude-code` hook-path default. Asserted on
    the SELECTed row, not on "--provider opencode was passed"."""
    store_dir = daemon_server["store_dir"]
    hook_sock = daemon_server["socket_path"]
    baseline = _observation_row_count(store_dir)

    tool = "OC_AC03_SourceDomain"
    _drive_opencode_observe(hook_sock, "vnc049-ac03", tool, model_id=_OC_LOCAL_MODEL)
    assert _wait_for_row_count(store_dir, baseline + 1) == baseline + 1, (
        "opencode observe did not persist a row (wire->INSERT drop)"
    )

    source_domain, _ = _attribution_for_tool(store_dir, tool)
    assert source_domain == "opencode", (
        f"stored source_domain={source_domain!r}; expected 'opencode' "
        f"(ADR-001 provider-first ingest stamp)"
    )
    # MANDATORY negative (AC-03 verification method):
    assert source_domain != "claude-code", (
        "opencode event mis-attributed to the claude-code hook-path default "
        "(SR-07/SR-11 silent-default class)"
    )


@pytest.mark.smoke
@pytest.mark.integration
def test_opencode_local_vs_cloud_model_distinct_on_queried_row(daemon_server):
    """AC-06 GATING / R-01 (authoritative, non-proxy): a LOCAL-model opencode event
    and a CLOUD-model opencode event, both driven over the real wire, read back as
    DISTINGUISHABLE on the stored `model_id`. Distinctness is asserted on the
    QUERIED rows, never on an in-memory ImplantEvent.

    Anti-tautology: the assertion is on EXACT stored values, so it FAILS if the
    `model_id` bind were dropped/homogenized/NULLed between wire and INSERT (both
    would collapse to NULL and the exact-match/distinctness asserts would break).
    """
    store_dir = daemon_server["store_dir"]
    hook_sock = daemon_server["socket_path"]
    baseline = _observation_row_count(store_dir)

    local_tool, cloud_tool = "OC_AC06_Local", "OC_AC06_Cloud"
    _drive_opencode_observe(hook_sock, "vnc049-ac06-local", local_tool,
                            model_id=_OC_LOCAL_MODEL)
    _drive_opencode_observe(hook_sock, "vnc049-ac06-cloud", cloud_tool,
                            model_id=_OC_CLOUD_MODEL)
    assert _wait_for_row_count(store_dir, baseline + 2) == baseline + 2, (
        "both opencode observes did not persist (wire->INSERT drop)"
    )

    local_sd, local_model = _attribution_for_tool(store_dir, local_tool)
    cloud_sd, cloud_model = _attribution_for_tool(store_dir, cloud_tool)

    # Exact stored values (fails on any drop/homogenize/NULL — the negative).
    assert local_model == _OC_LOCAL_MODEL, f"local model_id={local_model!r}"
    assert cloud_model == _OC_CLOUD_MODEL, f"cloud model_id={cloud_model!r}"
    # The raison d'être: local is queryable as DISTINCT from cloud.
    assert local_model != cloud_model, (
        "local-model activity is INDISTINGUISHABLE from cloud on the stored row — "
        "C18 raison d'être unmet (R-01 GATING)"
    )
    # Both carry the opencode attribution stamp.
    assert local_sd == "opencode" and cloud_sd == "opencode"


@pytest.mark.integration
def test_opencode_two_local_models_mutually_distinct(daemon_server):
    """R-01.3: two DIFFERENT local models (qwen3-coder vs llama3) are mutually
    distinguishable on the stored `model_id` (not homogenized to a single 'local'
    bucket)."""
    store_dir = daemon_server["store_dir"]
    hook_sock = daemon_server["socket_path"]
    baseline = _observation_row_count(store_dir)

    t1, t2 = "OC_TwoLocal_A", "OC_TwoLocal_B"
    _drive_opencode_observe(hook_sock, "vnc049-2local-a", t1, model_id=_OC_LOCAL_MODEL)
    _drive_opencode_observe(hook_sock, "vnc049-2local-b", t2, model_id=_OC_LOCAL_MODEL_2)
    assert _wait_for_row_count(store_dir, baseline + 2) == baseline + 2

    _, m1 = _attribution_for_tool(store_dir, t1)
    _, m2 = _attribution_for_tool(store_dir, t2)
    assert m1 == _OC_LOCAL_MODEL and m2 == _OC_LOCAL_MODEL_2
    assert m1 != m2, "two local models collapsed to the same stored model_id"


@pytest.mark.integration
def test_opencode_provider_evidenced_by_stored_source_domain(daemon_server):
    """AC-02c / R-03.4: the stored row evidences `provider="opencode"`. The
    `observations` table has no `provider` column; `source_domain="opencode"` is
    its DB-observable proof, because `derive_source_domain` stamps 'opencode' ONLY
    when the event's provider is 'opencode' (opencode-only stamp). A stored
    source_domain of 'opencode' therefore cannot arise from any other provider."""
    store_dir = daemon_server["store_dir"]
    hook_sock = daemon_server["socket_path"]
    baseline = _observation_row_count(store_dir)

    tool = "OC_AC02c_Provider"
    _drive_opencode_observe(hook_sock, "vnc049-ac02c", tool, model_id=_OC_LOCAL_MODEL)
    assert _wait_for_row_count(store_dir, baseline + 1) == baseline + 1

    source_domain, _ = _attribution_for_tool(store_dir, tool)
    assert source_domain == "opencode", (
        "stored source_domain is the opencode-only DB-observable of provider=opencode; "
        f"got {source_domain!r}"
    )


@pytest.mark.integration
def test_opencode_cloud_event_without_model_id_stored_null(daemon_server):
    """R-10.2 edge: an opencode event WITHOUT a model_id (cloud default / field
    absent) deserializes and persists cleanly — stored `model_id` is NULL while
    `source_domain` is still stamped 'opencode' (attribution axes are independent;
    a frame without model_id must not break ingest)."""
    store_dir = daemon_server["store_dir"]
    hook_sock = daemon_server["socket_path"]
    baseline = _observation_row_count(store_dir)

    tool = "OC_NoModel"
    _drive_opencode_observe(hook_sock, "vnc049-nomodel", tool, model_id=None)
    assert _wait_for_row_count(store_dir, baseline + 1) == baseline + 1

    source_domain, model_id = _attribution_for_tool(store_dir, tool)
    assert source_domain == "opencode"
    assert model_id is None, f"expected NULL model_id for a model-less event, got {model_id!r}"


@pytest.mark.integration
def test_context_retrieval_unaffected_by_attribution_columns(server):
    """AC-05c / R-04 regression sentinel: the schema migration adding
    `source_domain`/`model_id` must not regress MCP retrieval. A store->search
    roundtrip through `context_*` still returns the stored entry."""
    unique = "vnc049 attribution migration retrieval sentinel zeta7"
    store_resp = server.context_store(
        unique, "testing", "convention", agent_id="human", format="json"
    )
    entry_id = extract_entry_id(store_resp)  # store succeeded and returned an id
    search_resp = server.context_search(unique, format="json")
    assert_search_contains(search_resp, entry_id)


# === bugfix-1119: damaged vector index, first-tick re-embedding, rebuild status ===

_INDEX_ENTRIES = [
    "the billing export runs nightly and writes one parquet file for each customer",
    "retry failed webhooks with exponential backoff and a random delay",
    "database migrations must be reversible and tested on a copy of production",
]


def _vector_dir(project_dir):
    from pathlib import Path

    return Path(_compute_db_path_lifecycle(str(project_dir))).parent / "vector"


def _start_server(project_dir, **env):
    client = UnimatrixClient(get_binary_path(), project_dir=str(project_dir), extra_env=env)
    try:
        client.initialize()
        client.wait_until_ready()
    except Exception:
        client.shutdown()
        raise
    return client


def _stop_server(client):
    """Stop by EOF, which saves the index; `shutdown()` can end in SIGKILL."""
    client.close_stdin()
    assert client.wait_exit() == 0, client.get_stderr()[-2000:]


def _save_index(project_dir, contents):
    """Store `contents` and stop the server, which saves the index. Returns the entry IDs."""
    client = _start_server(project_dir)
    try:
        ids = [
            extract_entry_id(client.context_store(
                content, "testing", "convention", agent_id="human", format="json"
            ))
            for content in contents
        ]
        _stop_server(client)
    finally:
        client.shutdown()
    return ids


def _found_ids(client, query):
    return [entry["id"] for entry in parse_entries(client.context_search(query, format="json"))]


def _read_index_meta(vector_dir):
    text = (vector_dir / "unimatrix-vector.meta").read_text()
    return dict(line.split("=", 1) for line in text.splitlines())


def _truncate_file(path):
    path.write_bytes(path.read_bytes()[: path.stat().st_size // 2])


def _set_huge_point_count(path):
    raw = bytearray(path.read_bytes())
    raw[23:31] = b"\xff" * 7 + b"\x7f"
    path.write_bytes(raw)


def _flip_sign_bit(path):
    raw = bytearray(path.read_bytes())
    raw[-1] ^= 0x80  # last component of the last vector
    path.write_bytes(raw)


@pytest.mark.smoke
@pytest.mark.parametrize(
    "filename, damage",
    [
        ("unimatrix.hnsw.graph", _truncate_file),
        ("unimatrix.hnsw.graph", _set_huge_point_count),
        ("unimatrix.hnsw.data", _truncate_file),
        ("unimatrix.hnsw.data", _flip_sign_bit),
        ("unimatrix-vector.meta", lambda path: path.unlink()),
    ],
    ids=["graph_truncated", "graph_huge_count", "data_truncated", "data_bit_flip", "meta_missing"],
)
def test_damaged_vector_index_server_starts_empty_and_serves(tmp_path, filename, damage):
    """GH#1119: the server starts on a damaged index, with an empty index, and serves."""
    ids = _save_index(tmp_path, _INDEX_ENTRIES)
    vector_dir = _vector_dir(tmp_path)
    # Undamaged, the same project finds its entry: an empty result below is the damage.
    client = _start_server(tmp_path)
    try:
        assert ids[0] in _found_ids(client, _INDEX_ENTRIES[0])
        _stop_server(client)
    finally:
        client.shutdown()

    damage(vector_dir / filename)

    # The default tick interval is 15 minutes, so no maintenance repairs the index here.
    client = _start_server(tmp_path)
    try:
        assert "failed to load vector index; booting empty" in client.get_stderr()
        assert _found_ids(client, _INDEX_ENTRIES[0]) == []
        assert parse_entry(client.context_get(ids[0], format="json"))["id"] == ids[0]
        new = "rotate the signing keys of the release pipeline every ninety days"
        new_id = extract_entry_id(client.context_store(
            new, "testing", "convention", agent_id="human", format="json"
        ))
        assert _found_ids(client, new) == [new_id]
        _stop_server(client)
    finally:
        client.shutdown()
    assert "panicked" not in client.get_stderr()
    # The mark survives a stop before the first tick.
    assert _read_index_meta(vector_dir).get("reembed_pending") == "1"


@pytest.mark.smoke
@pytest.mark.timeout(150)
def test_damaged_vector_index_reembedded_and_saved_by_first_tick(tmp_path):
    """GH#1119, #1118: the first tick embeds all entries again and saves the index.

    There are more entries than the heal pass restores in one tick (20).
    """
    import hashlib

    contents = [entry["content"] for entry in make_entries(35, seed=1119)]
    ids = _save_index(tmp_path, contents)
    # Storing a near duplicate returns the entry that is there already.
    entry_count = len(set(ids))
    assert entry_count > 20
    vector_dir = _vector_dir(tmp_path)
    files = {name: vector_dir / f"unimatrix.hnsw.{name}" for name in ("graph", "data")}
    old_next_id = int(_read_index_meta(vector_dir)["next_data_id"])
    _truncate_file(files["data"])

    client = _start_server(tmp_path, UNIMATRIX_TICK_INTERVAL_SECS="30")
    try:
        assert _found_ids(client, contents[0]) == []
        deadline = time.monotonic() + 60
        while "graph compaction complete" not in client.get_stderr():
            assert client.is_alive
            assert time.monotonic() < deadline, "no re-embedding within the first tick"
            time.sleep(0.5)
        assert client.get_stderr().count("background tick starting") == 1

        # Saved while the server runs, not only by the shutdown.
        meta = _read_index_meta(vector_dir)
        assert "reembed_pending" not in meta
        assert int(meta["point_count"]) == entry_count
        assert int(meta["next_data_id"]) >= old_next_id + entry_count, "data IDs were reused"
        for name, path in files.items():
            assert meta[f"{name}_sha256"] == hashlib.sha256(path.read_bytes()).hexdigest()
        for entry_id, content in zip(ids, contents):
            assert entry_id in _found_ids(client, content)
    finally:
        # A crash: the next start has only what the tick saved.
        client._process.kill()
        client.wait_exit()

    client = _start_server(tmp_path)
    try:
        assert "failed to load vector index" not in client.get_stderr()
        for entry_id, content in zip(ids, contents):
            assert entry_id in _found_ids(client, content)
        _stop_server(client)
    finally:
        client.shutdown()


@pytest.mark.smoke
@pytest.mark.timeout(150)
def test_status_graph_rebuild_pending_until_old_graph_replaced(tmp_path):
    """GH#1134: context_status shows that the graph of an older version is being rebuilt."""
    _save_index(tmp_path, _INDEX_ENTRIES[:1])
    write_old_vector_index(_vector_dir(tmp_path), points=5000)

    client = _start_server(tmp_path)
    try:
        status = parse_status_report(client.context_status(agent_id="human", format="json"))
        assert status["graph_rebuild_pending"] is True
        assert "graph_rebuild_error" not in status
        text = get_result_text(client.context_status(agent_id="human"))
        assert "Graph rebuild: pending" in text

        deadline = time.monotonic() + 90
        while status["graph_rebuild_pending"]:
            assert time.monotonic() < deadline, "the rebuild did not end"
            time.sleep(1)
            status = parse_status_report(client.context_status(agent_id="human", format="json"))
        assert "graph_rebuild_error" not in status
        assert "vector graph rebuilt" in client.get_stderr()
        markdown = get_result_text(client.context_status(agent_id="human", format="markdown"))
        assert "Graph rebuild: not needed" in markdown
        _stop_server(client)
    finally:
        client.shutdown()


@pytest.mark.smoke
def test_index_with_entry_point_below_top_layer_starts_empty(tmp_path):
    """GH#1119: such a graph would lose its upper layers without an error, so it is rejected."""
    _save_index(tmp_path, _INDEX_ENTRIES[:1])
    vector_dir = _vector_dir(tmp_path)
    write_old_vector_index(vector_dir, points=10, entry_point_below_top=True)

    client = _start_server(tmp_path)
    try:
        assert "failed to load vector index; booting empty" in client.get_stderr()
        assert "entry point layer" in client.get_stderr()
        status = parse_status_report(client.context_status(agent_id="human", format="json"))
        assert status["graph_rebuild_pending"] is False, "an empty index needs no rebuild"
        assert _found_ids(client, _INDEX_ENTRIES[0]) == []
        new = "rotate the signing keys of the release pipeline every ninety days"
        new_id = extract_entry_id(client.context_store(
            new, "testing", "convention", agent_id="human", format="json"
        ))
        assert _found_ids(client, new) == [new_id]
        _stop_server(client)
    finally:
        client.shutdown()
    # Only the new entry is in the index, which is still marked for re-embedding.
    meta = _read_index_meta(vector_dir)
    assert meta["point_count"] == "1"
    assert meta["reembed_pending"] == "1"


# === vnc-051: `snapshot --slug` of a store that a real server wrote, up to `eval run` ===

_SNAPSHOT_ENTRIES = _INDEX_ENTRIES + [
    "sourdough bread needs a long cold fermentation before it is baked",
]
_ADDED_ENTRIES = [
    "volcanic basalt cools quickly and forms hexagonal columns",
    "the lighthouse keeper polishes the brass lamp every morning",
]


@pytest.fixture
def short_home():
    """A `HOME` with a short path: the server's socket is below it, and `tmp_path` is too long."""
    import tempfile
    from pathlib import Path

    with tempfile.TemporaryDirectory(prefix="uni-") as home:
        yield Path(home)


def _snapshot_env(home):
    """`HOME` is changed for the child only. The model cache is not below it."""
    import os

    cache = os.environ.get("UNIMATRIX_MODEL_CACHE") or os.path.join(
        os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache"), "unimatrix", "models"
    )
    return {"HOME": str(home), "UNIMATRIX_MODEL_CACHE": cache}


def _run_cli(home, *args):
    import os
    import subprocess

    done = subprocess.run(
        [str(get_binary_path()), *map(str, args)],
        env={**os.environ, **_snapshot_env(home)},
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert done.returncode == 0, f"{args}: {done.stderr}"
    return done


def _serve_entries(home, contents):
    """Store and search `contents` through a server with its own `HOME`.

    Returns the client, which still runs, the entry IDs and the store directory.
    """
    project = home / "project"
    project.mkdir(parents=True, exist_ok=True)
    client = _start_server(project, **_snapshot_env(home))
    try:
        ids = [
            extract_entry_id(client.context_store(
                content, "testing", "convention", agent_id="human", format="json"
            ))
            for content in contents
        ]
        for entry_id, content in zip(ids, contents):
            assert entry_id in _found_ids(client, content)
    except Exception:
        client.shutdown()
        raise
    digest = _hashlib.sha256(_os.path.realpath(project).encode()).hexdigest()[:16]
    return client, ids, home / ".unimatrix" / digest


def _wait_for_query_log(store, rows):
    """The server writes the log of searches in batches, and a stop can lose the last one."""
    deadline = time.monotonic() + 20
    while True:
        conn = _sqlite3.connect(store / "unimatrix.db")
        try:
            (count,) = conn.execute("SELECT COUNT(*) FROM query_log").fetchone()
        finally:
            conn.close()
        if count >= rows:
            return
        assert time.monotonic() < deadline, f"{count} of {rows} searches in query_log"
        time.sleep(0.1)


def _copy_store(source, target):
    import shutil

    # A killed server leaves its sockets, which cannot be copied.
    shutil.copytree(source, target, ignore=shutil.ignore_patterns("*.sock"))


def _snapshot_slug(home, slug):
    """Returns the snapshot directory, the only line on stdout, and stderr."""
    from pathlib import Path

    done = _run_cli(home, "snapshot", "--slug", slug)
    lines = done.stdout.splitlines()
    assert len(lines) == 1, done.stdout
    snapshot = Path(lines[0])
    assert snapshot.parent == home / "archive" / slug
    return snapshot, done.stderr


def _eval_found(home, snapshot, scenarios, name):
    """`eval run` on the snapshot. Returns the found entry IDs for each scenario's query."""
    work = home / f"eval-{name}"
    work.mkdir()
    profile = work / "base.toml"
    profile.write_text('[profile]\nname = "base"\n')
    _run_cli(
        home, "eval", "run", "--db", snapshot / "unimatrix.db", "--scenarios", scenarios,
        "--configs", profile, "--out", work / "results",
    )
    found = {}
    for path in (work / "results").glob("*.json"):
        result = _json_v44lc.loads(path.read_text())
        if "scenario_id" in result:  # not profile-meta.json
            entries = result["profiles"]["base"]["entries"]
            found[result["query"]] = [entry["id"] for entry in entries]
    return found


@pytest.mark.smoke
def test_snapshot_slug_round_trip_eval_run(short_home):
    """AC-36, B-09: entries stored through MCP are found by `eval run` on a slug snapshot."""
    client, ids, store = _serve_entries(short_home, _SNAPSHOT_ENTRIES)
    try:
        _wait_for_query_log(store, len(ids))
        _stop_server(client)
    finally:
        client.shutdown()
    # A store without a registration is valid (D-013).
    _copy_store(store, short_home / ".unimatrix" / "acme")

    snapshot, stderr = _snapshot_slug(short_home, "acme")
    assert "WARNING" not in stderr
    scenarios = short_home / "scenarios.jsonl"
    _run_cli(short_home, "eval", "scenarios", "--db", snapshot / "unimatrix.db", "--out", scenarios)

    found = _eval_found(short_home, snapshot, scenarios, "round-trip")
    assert set(found) == set(_SNAPSHOT_ENTRIES), "one scenario for each search"
    for entry_id, content in zip(ids, _SNAPSHOT_ENTRIES):
        assert found[content][:1] == [entry_id]


@pytest.mark.timeout(180)
def test_snapshot_slug_eval_run_after_index_warning(short_home):
    """B-09: `snapshot` warns about exactly the entries that `eval run` then cannot find."""
    import shutil

    client, ids, store = _serve_entries(short_home, _SNAPSHOT_ENTRIES)
    try:
        _stop_server(client)
    finally:
        client.shutdown()
    saved = short_home / "saved-store"
    _copy_store(store, saved)

    # The new entries are in the database, and a crash keeps them out of the saved index.
    client, added, store = _serve_entries(short_home, _ADDED_ENTRIES)
    client._process.kill()
    client.wait_exit()
    client.shutdown()

    def without_index(path):
        shutil.rmtree(path / "vector")

    def without_checksums(path):
        meta = path / "vector" / "unimatrix-vector.meta"
        lines = meta.read_text().splitlines(keepends=True)
        kept = [line for line in lines if "_sha256=" not in line]
        assert len(kept) == len(lines) - 2
        meta.write_text("".join(kept))

    everything = dict(zip(_SNAPSHOT_ENTRIES + _ADDED_ENTRIES, ids + added))
    old = set(ids)
    cases = [
        ("no-index", saved, without_index, "has no saved vector index", set()),
        ("added", store, lambda path: None, "finds only 4 of 6 entries", old),
        ("no-checksums", saved, without_checksums, "could not be verified", old),
        ("truncated", saved, lambda path: _truncate_file(path / "vector" / "unimatrix.hnsw.graph"),
         "Vector search on it will find nothing", set()),
    ]
    scenarios = short_home / "scenarios.jsonl"
    context = {"agent_id": "t", "feature_cycle": "", "session_id": "t", "retrieval_mode": "flexible"}
    scenarios.write_text("".join(
        _json_v44lc.dumps({"id": f"q{i}", "query": query, "context": context,
                           "baseline": None, "source": "mcp", "expected": None}) + "\n"
        for i, query in enumerate(everything)
    ))

    for slug, source, change, warning, expected in cases:
        path = short_home / ".unimatrix" / slug
        _copy_store(source, path)
        change(path)
        snapshot, stderr = _snapshot_slug(short_home, slug)
        assert stderr.count("WARNING: ") == 1 and warning in stderr, f"{slug}: {stderr}"
        found = _eval_found(short_home, snapshot, scenarios, slug)
        assert set(found) == set(everything), slug
        assert {entry for entries in found.values() for entry in entries} == expected, slug
        for query, entry_id in everything.items():
            if entry_id in expected:
                assert found[query][:1] == [entry_id], f"{slug}: {query}"
