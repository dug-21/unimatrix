"""`project delete` against a live HTTPS daemon (#1121, #1122, #1113).

Uses the `lifecycle_http_server` fixture: a daemon of its own per test over a
throwaway HOME, slugs {arch-a, iso-b}.
"""

from __future__ import annotations

import uuid

import pytest

from harness.conftest import ISO_SLUG_A as A
from harness.conftest import ISO_SLUG_B as B

pytestmark = [pytest.mark.security]


def _purge(srv, slug):
    return srv.cli("project", "delete", slug, "--purge", "--confirm", slug)


def _store_entry(srv, token) -> str:
    marker = uuid.uuid4().hex.translate(str.maketrans("0123456789", "ghijklmnop"))
    st, sid = srv.mcp_open(A, token)
    assert st == 200 and sid
    st, msg, raw = srv.mcp_call(A, token, sid, "context_store", {
        "content": f"purge safety {marker}", "topic": "purge", "category": "convention",
        "agent_id": "human",
    })
    assert st == 200 and msg and "error" not in msg and not msg["result"].get("isError"), raw[:300]
    return marker


def _entries(srv, marker) -> int:
    return srv.query(A, "SELECT count(*) FROM entries WHERE content LIKE ?", (f"%{marker}%",))[0][0]


@pytest.mark.smoke
def test_purge_of_a_served_project_is_refused_until_the_server_stops(lifecycle_http_server):
    """GH #1121 regression."""
    srv = lifecycle_http_server
    token = srv.issue_client_token(A)
    marker = _store_entry(srv, token)
    tokens = (srv.token_path.parent / "tokens.json").read_bytes()
    config = srv.config_path.read_bytes()

    r = _purge(srv, A)

    assert r.returncode != 0, r.stdout
    assert f"refusing to purge '{A}'" in r.stderr
    assert "a running Unimatrix server is serving it" in r.stderr
    assert "Stop the server" in r.stderr and "restart the server" in r.stderr
    assert _entries(srv, marker) == 1
    assert (srv.token_path.parent / "tokens.json").read_bytes() == tokens
    assert srv.config_path.read_bytes() == config
    assert srv.mcp_open(A, token)[0] == 200

    srv.halt()
    # The lock outlives the shutdown dump, so the store is whole after the stop.
    assert _entries(srv, marker) == 1
    r = _purge(srv, A)
    assert r.returncode == 0, r.stderr
    assert "revoked client token" in r.stdout
    assert not srv.slug_dir(A).exists()
    assert A not in srv.config_path.read_text()

    srv.slugs.remove(A)
    srv.boot()
    assert srv.mcp_open(A, token)[0] == 401
    assert srv.mcp_open(B, srv.issue_client_token(B))[0] == 200
    srv.halt()
    assert not srv.slug_dir(A).exists(), "nothing written back at shutdown"


@pytest.mark.smoke
def test_delete_restart_purge_on_a_running_server_under_umask_0000(lifecycle_http_server):
    """The container procedure, with the umask `docker exec` can have. A
    world-writable config.toml would leave HTTP off after the restart (#1113)."""
    srv = lifecycle_http_server
    r = srv.cli("project", "register", "third", umask=0)
    assert r.returncode == 0, r.stderr
    for config in (srv.config_path, srv.slug_dir("third") / "config.toml"):
        assert config.stat().st_mode & 0o777 == 0o600, config
    token = srv.issue_client_token(A)

    r = srv.cli("project", "delete", A, umask=0)
    assert r.returncode == 0, r.stderr
    assert f"keeps serving '{A}' until it restarts" in r.stderr
    assert srv.config_path.stat().st_mode & 0o777 == 0o600
    assert srv.mcp_open(A, token)[0] == 200, "still served until the restart"
    assert _purge(srv, A).returncode != 0, "still locked until the restart"

    srv.halt()
    srv.boot()
    assert srv.mcp_open(A, token)[0] == 404
    assert srv.mcp_open("third", srv.issue_client_token("third"))[0] == 200
    r = _purge(srv, A)
    assert r.returncode == 0, r.stderr
    assert not srv.slug_dir(A).exists()
    assert srv.mcp_open(B, srv.issue_client_token(B))[0] == 200


@pytest.mark.smoke
def test_stale_stanza_does_not_stop_the_other_projects(lifecycle_http_server):
    """GH #1122 regression: a stanza whose store is gone is skipped at boot."""
    srv = lifecycle_http_server
    srv.halt()
    stale = srv.config_path.read_text()
    assert _purge(srv, A).returncode == 0
    srv.config_path.write_text(stale)  # as left behind by an older version

    srv.slugs.remove(A)
    srv.boot()

    log = srv.log_text()
    assert f"project '{A}' is in [[projects]] but has no store" in log
    assert "check that the data volume is mounted" in log
    assert not srv.slug_dir(A).exists(), "never auto-created"
    assert srv.mcp_open(B, srv.issue_client_token(B))[0] == 200


def test_boot_fails_when_no_declared_project_has_a_store(lifecycle_http_server):
    """An unmounted volume must not come up healthy (D-H03)."""
    srv = lifecycle_http_server
    srv.halt()
    for slug in (A, B):
        srv.slug_dir(slug).rename(srv.slug_dir(f"{slug}-away"))
    with pytest.raises(RuntimeError, match="daemon exited early"):
        srv.boot()
