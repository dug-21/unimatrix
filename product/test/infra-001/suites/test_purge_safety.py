"""`project delete` against a live HTTPS daemon (#1121, #1122, #1113).

Uses the `lifecycle_http_server` fixture: a daemon of its own per test over a
throwaway HOME, slugs {arch-a, iso-b}.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import time
import uuid
from pathlib import Path

import pytest

from harness.conftest import ISO_SLUG_A as A
from harness.conftest import ISO_SLUG_B as B

pytestmark = [pytest.mark.security]


def _purge(srv, slug):
    return srv.cli("project", "delete", slug, "--purge", "--confirm", slug)


def _store_entry(srv, token, category="convention") -> str:
    marker = uuid.uuid4().hex.translate(str.maketrans("0123456789", "ghijklmnop"))
    st, sid = srv.mcp_open(A, token)
    assert st == 200 and sid
    st, msg, raw = srv.mcp_call(A, token, sid, "context_store", {
        "content": f"purge safety {marker}", "topic": "purge", "category": category,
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
        assert config.stat().st_mode & 0o777 == 0o644, config
    token = srv.issue_client_token(A)

    r = srv.cli("project", "delete", A, umask=0)
    assert r.returncode == 0, r.stderr
    assert f"keeps serving '{A}' until it restarts" in r.stderr
    assert srv.config_path.stat().st_mode & 0o777 == 0o644
    assert srv.mcp_open(A, token)[0] == 200, "still served until the restart"
    assert _purge(srv, A).returncode != 0, "still locked until the restart"

    srv.halt()
    srv.boot()
    assert srv.mcp_open(A, token)[0] == 404
    assert srv.mcp_open("third", srv.issue_client_token("third"))[0] == 200
    r = srv.cli("project", "delete", A, "--purge", "--confirm", A, umask=0)
    assert r.returncode == 0, r.stderr
    assert srv.config_path.stat().st_mode & 0o777 == 0o644
    assert (srv.token_path.parent / "tokens.json").stat().st_mode & 0o777 == 0o600
    assert not srv.slug_dir(A).exists()
    assert srv.mcp_open(B, srv.issue_client_token(B))[0] == 200


def _writable_by_others(srv) -> list[Path]:
    base = srv.slug_dir(A).parent
    return [p for p in (base, *base.rglob("*")) if p.lstat().st_mode & 0o022]


def _need_sudo() -> None:
    if os.geteuid() == 0:
        pytest.skip("the server would run as root as well")
    if shutil.which("sudo") is None or subprocess.run(
        ["sudo", "-n", "true"], capture_output=True, check=False
    ).returncode:
        pytest.skip("needs passwordless sudo")


@pytest.mark.smoke
def test_server_corrects_writable_directories_at_boot(lifecycle_http_server):
    """D-H13 (#1113): a project registered by an older version under umask 0000."""
    srv = lifecycle_http_server
    srv.halt()
    base, slug = srv.slug_dir(A).parent, srv.slug_dir(A)
    loose = (base, slug, slug / "vector", srv.token_path.parent / "vector")
    for path in loose:
        path.chmod(0o777)
    files = [slug / "unimatrix.db", *(p for p in (slug / "vector").iterdir() if p.is_file())]
    assert len(files) > 1, "the shutdown wrote index files"
    for path in files:  # D-H17: left by an older `import --slug`
        path.chmod(0o666)
    srv.boot()
    assert _writable_by_others(srv) == []
    assert "or replaced files in it" in srv.log_text()


def test_server_can_use_a_store_registered_as_root(lifecycle_http_server):
    """D-H13 (#1113): `docker exec -u 0 ... project register`, then a server that
    does not run as root. Covers a new store and one an older version left to root."""
    _need_sudo()
    srv = lifecycle_http_server
    srv.halt()
    store = srv.slug_dir(A)

    def register_boot_and_store() -> str:
        r = srv.cli_as_root("project", "register", A)
        assert r.returncode == 0, r.stderr
        foreign = [p for p in (store, *store.rglob("*")) if p.stat().st_uid != os.geteuid()]
        assert foreign == []
        assert _writable_by_others(srv) == []
        srv.boot()
        marker = _store_entry(srv, srv.issue_client_token(A))
        assert _entries(srv, marker) == 1
        for sidecar in store.glob("unimatrix.db-*"):
            assert os.access(sidecar, os.W_OK), sidecar
        srv.halt()
        return marker

    assert _purge(srv, A).returncode == 0
    marker = register_boot_and_store()

    assert srv.cli("project", "delete", A).returncode == 0
    owned = [store, store / "vector", *store.glob("unimatrix.db*")]
    subprocess.run(["sudo", "-n", "chown", "0:0", *map(str, owned)], check=True)
    register_boot_and_store()
    assert _entries(srv, marker) == 1, "the preserved entries are still there"


def _with_category(config: Path, category: str) -> str:
    """The seeded config with one more category, as an operator would edit it."""
    text, n = re.subn(r"(?m)^(?:# )?(categories = \[)", rf'\1"{category}", ', config.read_text(), count=1)
    assert n == 1, "the seed has an editable category list"
    return text


@pytest.mark.parametrize("as_root", [False, True], ids=["server-user", "root"])
def test_server_user_can_edit_the_config_of_a_registered_project(lifecycle_http_server, as_root):
    """D-H14, D-H15: hand-editing is the only way to add a category to a project."""
    if as_root:
        _need_sudo()
    srv = lifecycle_http_server
    srv.halt()
    assert _purge(srv, A).returncode == 0
    r = (srv.cli_as_root("project", "register", A) if as_root
         else srv.cli("project", "register", A, umask=0))
    assert r.returncode == 0, r.stderr
    config = srv.slug_dir(A) / "config.toml"

    config.write_text(_with_category(config, "recipe"))  # in place
    srv.boot()
    token = srv.issue_client_token(A)
    _store_entry(srv, token, category="recipe")
    srv.halt()

    edited = config.with_name("config.toml.new")
    edited.write_text(_with_category(config, "menu"))
    edited.rename(config)
    srv.boot()
    _store_entry(srv, token, category="menu")


def test_server_reads_a_config_copied_back_by_another_user(lifecycle_http_server):
    """D-H15: after `docker cp` out, edit, copy back, the file has the mode it was
    written with and belongs to the host user."""
    _need_sudo()
    srv = lifecycle_http_server
    srv.halt()
    assert _purge(srv, A).returncode == 0
    assert srv.cli("project", "register", A, umask=0).returncode == 0
    config = srv.slug_dir(A) / "config.toml"
    config.write_text(_with_category(config, "recipe"))
    both = [str(config), str(srv.config_path)]
    subprocess.run(["sudo", "-n", "chown", "54321:54321", *both], check=True)
    srv.boot()
    _store_entry(srv, srv.issue_client_token(A), category="recipe")


def test_import_under_umask_0000_leaves_nothing_writable(lifecycle_http_server, tmp_path):
    """D-H14: the restore writes the store and the index files."""
    srv = lifecycle_http_server
    marker = _store_entry(srv, srv.issue_client_token(A))
    srv.halt()
    dump = tmp_path / "dump.jsonl"
    r = srv.cli("export", "--slug", A, "--output", str(dump), umask=0)
    assert r.returncode == 0, r.stderr
    assert dump.stat().st_mode & 0o022 == 0
    assert _purge(srv, A).returncode == 0
    assert srv.cli("project", "register", A, umask=0).returncode == 0

    r = srv.cli("import", "--slug", A, "--input", str(dump), umask=0)

    assert r.returncode == 0, r.stderr
    assert _entries(srv, marker) == 1
    assert list((srv.slug_dir(A) / "vector").glob("*.hnsw.data")), "index files written"
    assert _writable_by_others(srv) == []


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


def test_server_warns_when_it_loads_a_writable_model_cache(lifecycle_http_server, tmp_path):
    """D-H12 (#1113): the running server reports a cache others could have changed,
    and still loads the model. Permissions are checked at load, not only at download."""
    srv = lifecycle_http_server
    warning = "model cache is writable by other users"
    srv.halt()
    cache = tmp_path / "models"
    shutil.copytree(Path(srv._env["UNIMATRIX_MODEL_CACHE"]), cache)
    for path in (tmp_path, cache, *cache.rglob("*")):
        path.chmod(0o755 if path.is_dir() else 0o644)
    srv._env["UNIMATRIX_MODEL_CACHE"] = str(cache)

    def boot_and_store() -> str:
        """Log of one boot, read after a store has needed the embedding model."""
        srv.boot()
        token = srv.issue_client_token(A)
        deadline = time.monotonic() + 30
        while True:
            try:
                _store_entry(srv, token)
                break
            except AssertionError:  # the model is still loading
                if time.monotonic() > deadline:
                    raise
                time.sleep(0.5)
        return srv.log_text()

    assert warning not in boot_and_store(), "control: private cache"
    srv.halt()

    model = next(cache.glob("sentence-transformers_*/model.onnx"))
    model.chmod(0o666)
    log = boot_and_store()
    assert warning in log
    assert str(model) in log
    assert "changing the permissions is not enough" in log
    assert model.stat().st_mode & 0o777 == 0o666, "reported, not silently corrected"
