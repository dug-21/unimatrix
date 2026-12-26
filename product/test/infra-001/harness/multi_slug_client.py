"""#800 multi-slug HTTPS fixture substrate (vnc-046 Stage 3c).

Boots a REAL `unimatrix serve --foreground` daemon with the HTTP transport
enabled and >=2 registered `[[projects]]` slugs on ONE instance, then drives
each slug's own `/v1/{slug}/observe` edge over HTTPS (bearer + provisioned leaf
cert) and reads the per-slug store back via sqlite. This is the true MCP/HTTP
wire surface a future rewire would break — the surface the in-process Rust
behavioral suite (`tests/project_routing_integration.rs`) cannot reach.

EXTENDS infra-001 (SR-08 — extend, never fork): it reuses the daemon boot /
data-dir discovery idiom from `harness/conftest.py::daemon_server` and the wire
recipe proven by `scripts/isolation-probe-lib.sh` (observe RecordEvent body,
bearer + `--cacert` leaf-cert pinning, the per-slug sqlite read). No new
transport/spawn/framing path; stdlib only (urllib + ssl + sqlite3) so it adds no
pip dependency.

Design notes:
  * SHORT temp HOME — the daemon binds a UDS socket even in HTTP mode; a deep
    scratchpad HOME overflows `SUN_LEN` (108), so HOME lives under /tmp.
  * The observe write is durable only EVENTUALLY (async observation writer), so
    the own-read positive control is a bounded read-as-barrier (retry-until-
    present), mirroring the infra-003 smoke; a cross-read is a synchronous
    absence check gated behind the own-read barrier (positive-gates-negative).
  * topic_signal markers carry the feature-id shape (an all-digit hyphen-segment
    + an alpha-bearing segment) so the observe path persists topic_signal
    (bugfix-832 `looks_like_feature_id`), and are mutually NON-SUBSTRING (#5347).
"""

from __future__ import annotations

import base64
import json
import os
import signal
import sqlite3
import ssl
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

# UDS SUN_LEN ceiling guard: keep the temp HOME short so the daemon's
# `{HOME}/.unimatrix/{hash16}/unimatrix-mcp.sock` path stays < 108 chars.
_TMP_ROOT = "/tmp"
_BOOT_DEADLINE_S = 120
_HTTP_PORT = int(os.environ.get("UNI_ISO_HTTP_PORT", "8443"))


def _bundle_token(blob: str) -> str:
    """The token inside a `unimatrix-bundle:` blob."""
    prefix = "unimatrix-bundle:"
    assert blob.startswith(prefix), blob[:40]
    body = blob[len(prefix):]
    return json.loads(base64.urlsafe_b64decode(body + "=" * (-len(body) % 4)))["token"]


class MultiSlugHttpServer:
    """A live multi-slug HTTPS daemon under test. Use via the
    `multi_slug_http_server` fixture; do not construct directly in tests."""

    def __init__(self, binary: str, slugs: list[str], port: int | None = None,
                 host_token_enabled: bool = False):
        self.binary = binary
        self.slugs = list(slugs)
        self.host_token_enabled = host_token_enabled
        # The two postures may be live at once (module-scoped fixtures).
        self.port = port or (_HTTP_PORT + 1 if host_token_enabled else _HTTP_PORT)
        self.base = f"https://localhost:{self.port}"
        self._home: Path | None = None
        self._proc: subprocess.Popen | None = None
        self._stderr: list[str] = []
        self.token_path: Path | None = None
        self._client_tokens: dict[str, str] = {}
        self.cert_path: str = ""
        # slug -> per-slug store db path
        self.store_db: dict[str, str] = {}

    # -- lifecycle -----------------------------------------------------------
    def start(self) -> "MultiSlugHttpServer":
        self._home = Path(tempfile.mkdtemp(prefix="ums", dir=_TMP_ROOT))
        proj = self._home / "proj"
        proj.mkdir(parents=True, exist_ok=True)
        env = os.environ.copy()
        env["HOME"] = str(self._home)

        # Register every slug BEFORE the single boot (routing read once at boot).
        for slug in self.slugs:
            r = subprocess.run(
                [self.binary, "--project-dir", str(proj), "project", "register", slug],
                env=env, capture_output=True, text=True,
            )
            if r.returncode != 0:
                self._cleanup()
                raise RuntimeError(f"project register {slug} failed: {r.stderr[-400:]}")

        # The listener port comes from config only (the public URL does not set it).
        (self._home / ".unimatrix" / "config.toml").write_text(
            f"[http]\ncontent_port = {self.port}\n")

        env["UNIMATRIX_HTTP_ENABLED"] = "true"
        env["UNIMATRIX_PUBLIC_URL"] = self.base
        env.pop("UNIMATRIX_LEGACY_TOKEN_ENABLED", None)
        if self.host_token_enabled:
            env["UNIMATRIX_LEGACY_TOKEN_ENABLED"] = "true"
        # Reuse the developer model cache (temp HOME would otherwise force a
        # download) so write tools that embed can complete. Empty = unset.
        _models = Path(os.path.expanduser("~")) / ".cache" / "unimatrix" / "models"
        if "UNIMATRIX_MODEL_CACHE" not in env and _models.is_dir():
            env["UNIMATRIX_MODEL_CACHE"] = str(_models)
        self._env = env
        self._proj = proj
        self.boot()
        return self

    def boot(self) -> None:
        """Start the daemon over the existing HOME (first boot, or after `halt`)."""
        log_path = self._home / "daemon.log"
        self._logf = open(log_path, "w")
        self._proc = subprocess.Popen(
            [self.binary, "--project-dir", str(self._proj), "serve", "--foreground"],
            stdin=subprocess.DEVNULL, stdout=self._logf, stderr=self._logf, env=self._env,
        )
        self._wait_http_active(log_path)
        self._discover(self._env)

    def _wait_http_active(self, log_path: Path) -> None:
        deadline = time.monotonic() + _BOOT_DEADLINE_S
        while time.monotonic() < deadline:
            if self._proc.poll() is not None:
                tail = self._tail(log_path)
                self._cleanup()
                raise RuntimeError(f"daemon exited early:\n{tail}")
            if "HTTP transport active" in log_path.read_text(errors="replace"):
                return
            time.sleep(1)
        tail = self._tail(log_path)
        self._cleanup()
        raise RuntimeError(f"HTTP transport never became active:\n{tail}")

    def _discover(self, env: dict) -> None:
        base = self._home / ".unimatrix"
        # The daemon's own data dir (token + tls/cert.pem) is the hash16 subdir
        # that carries a `token` file; per-slug stores are sibling `{slug}/` dirs.
        hash_dir = None
        for d in base.iterdir():
            if (d / "token").is_file():
                hash_dir = d
                break
        if hash_dir is None:
            raise RuntimeError("could not locate daemon data dir (no token file)")
        self.token_path = hash_dir / "token"
        self.cert_path = str(hash_dir / "tls" / "cert.pem")
        if not Path(self.cert_path).is_file():
            raise RuntimeError("missing leaf cert")
        for slug in self.slugs:  # a test that purges a slug also drops it from here
            db = base / slug / "unimatrix.db"
            if not db.is_file():
                raise RuntimeError(f"per-slug store missing for {slug}: {db}")
            self.store_db[slug] = str(db)

    @property
    def host_token(self) -> str:
        """The host-wide operator token, read from its 0600 file. Refused by
        default; use `token_for` for an ordinary client."""
        return self.token_path.read_text().strip()

    def token_for(self, slug: str) -> str:
        """The slug's client token: a default `client-bundle`, issued once. Lazy so
        that an issuing failure fails the test instead of skipping the fixture."""
        if slug not in self._client_tokens:
            self._client_tokens[slug] = self.issue_client_token(slug)
        return self._client_tokens[slug]

    def stop(self) -> None:
        self._cleanup()

    def halt(self) -> None:
        """Stop the daemon and keep its HOME, so that `boot` can restart it."""
        if self._proc is not None and self._proc.poll() is None:
            try:
                self._proc.send_signal(signal.SIGTERM)
                self._proc.wait(timeout=15)
            except Exception:
                try:
                    self._proc.kill()
                    self._proc.wait(timeout=5)
                except Exception:
                    pass
        try:
            self._logf.close()
        except Exception:
            pass

    def _cleanup(self) -> None:
        self.halt()
        if self._home is not None:
            import shutil
            shutil.rmtree(self._home, ignore_errors=True)

    @staticmethod
    def _tail(log_path: Path, n: int = 12) -> str:
        try:
            return "\n".join(log_path.read_text(errors="replace").splitlines()[-n:])
        except Exception:
            return "<no log>"

    # -- wire surface --------------------------------------------------------
    def _ssl_ctx(self) -> ssl.SSLContext:
        ctx = ssl.create_default_context(cafile=self.cert_path)
        return ctx

    def observe_record(self, slug: str, session_id: str, topic_signal: str) -> int:
        """POST a RecordEvent to `/v1/{slug}/observe`. Returns the HTTP status.
        Body mirrors `isolation-probe-lib.sh::observe_write` (RecordEvent w/
        flattened ImplantEvent; the marker rides `topic_signal`)."""
        body = json.dumps({
            "type": "RecordEvent",
            "event_type": "tool_use",
            "session_id": session_id,
            "timestamp": 0,
            "payload": {},
            "topic_signal": topic_signal,
        }).encode()
        req = urllib.request.Request(
            f"{self.base}/v1/{slug}/observe", data=body, method="POST",
            headers={
                "Authorization": f"Bearer {self.token_for(slug)}",
                "Content-Type": "application/json",
            },
        )
        try:
            with urllib.request.urlopen(req, context=self._ssl_ctx(), timeout=30) as resp:
                return resp.status
        except urllib.error.HTTPError as e:
            return e.code

    def get_status(self, path: str, token: str) -> int:
        """GET an arbitrary path with `token`; returns the HTTP status."""
        req = urllib.request.Request(
            f"{self.base}{path}", method="GET",
            headers={"Authorization": f"Bearer {token}"},
        )
        try:
            with urllib.request.urlopen(req, context=self._ssl_ctx(), timeout=30) as resp:
                return resp.status
        except urllib.error.HTTPError as e:
            return e.code

    # -- per-slug store read (sqlite; the durable observable) ----------------
    def count_observations(self, slug: str, topic_signal: str) -> int:
        db = self.store_db[slug]
        tmp = f"{db}.rocopy.{os.getpid()}.db"
        try:
            # Copy main + WAL/SHM for a durable post-write view (WAL-robust read).
            import shutil
            shutil.copy(db, tmp)
            for ext in ("-wal", "-shm"):
                if Path(db + ext).exists():
                    shutil.copy(db + ext, tmp + ext)
            conn = sqlite3.connect(tmp)
            try:
                row = conn.execute(
                    "SELECT count(*) FROM observations WHERE topic_signal = ?",
                    (topic_signal,),
                ).fetchone()
                return int(row[0]) if row else 0
            finally:
                conn.close()
        finally:
            for ext in ("", "-wal", "-shm"):
                try:
                    os.remove(tmp + ext)
                except OSError:
                    pass

    def wait_observation(self, slug: str, topic_signal: str, deadline_s: float = 15.0) -> int:
        """Read-as-barrier positive control: poll the slug's own store until its
        marker appears, bounded. Returns the count once present (>=1) or the
        final count (0) on timeout — a 0 at the call site is a hard fidelity
        failure, never a silent pass."""
        end = time.monotonic() + deadline_s
        while time.monotonic() < end:
            n = self.count_observations(slug, topic_signal)
            if n >= 1:
                return n
            time.sleep(0.5)
        return self.count_observations(slug, topic_signal)

    # -- vnc-050 scoped headless tokens (real `client-bundle` CLI) -----------
    def cli(self, *args: str, umask: int = -1) -> subprocess.CompletedProcess:
        """Run a command over the daemon's data dir. `umask=0` is what `docker exec`
        can give it (#1113); -1 inherits ours."""
        return subprocess.run(
            [self.binary, "--project-dir", str(self._proj), *args],
            env=self._env, capture_output=True, text=True, timeout=60, umask=umask,
        )

    def cli_as_root(self, *args: str) -> subprocess.CompletedProcess:
        """`docker exec -u 0` with umask 0000. Needs passwordless sudo."""
        env = [f"{k}={v}" for k, v in self._env.items()]
        return subprocess.run(
            ["sudo", "-n", "env", *env, "sh", "-c", 'umask 0000; exec "$@"', "sh",
             self.binary, "--project-dir", str(self._proj), *args],
            capture_output=True, text=True, timeout=60,
        )

    @property
    def config_path(self) -> Path:
        """The `config.toml` that `project register` and `project delete` edit."""
        return self.token_path.parent / "config.toml"

    def slug_dir(self, slug: str) -> Path:
        return self._home / ".unimatrix" / slug

    def log_text(self) -> str:
        """The log of the current (or last) boot."""
        return (self._home / "daemon.log").read_text(errors="replace")

    def cli_without_project_dir(self, *args: str) -> subprocess.CompletedProcess:
        """Run from an unrelated directory without `--project-dir`: same HOME and
        slug stores, but another data dir (and token table) than the daemon's."""
        elsewhere = self._home / "elsewhere"
        elsewhere.mkdir(exist_ok=True)
        return subprocess.run(
            [self.binary, *args], cwd=elsewhere,
            env=self._env, capture_output=True, text=True, timeout=60,
        )

    def _cli(self, args: list[str]) -> subprocess.CompletedProcess:
        return self.cli("client-bundle", *args)

    def issue_client_token(self, slug: str) -> str:
        """Run `client-bundle <slug>` (no flags) and return the bundle's token."""
        r = self._cli([slug])
        if r.returncode != 0:
            raise RuntimeError(f"client-bundle {slug} rc={r.returncode}: {r.stderr[-400:]}")
        return _bundle_token(r.stdout.strip())

    def mint_token(self, slug: str, mode: str, label: str) -> str:
        """Mint a scoped token via `client-bundle --headless` against the
        running daemon's data dir; return the secret decoded from the bundle."""
        r = self._cli([slug, "--headless", "--mode", mode, "--label", label])
        if r.returncode != 0:
            raise RuntimeError(f"mint {label} failed rc={r.returncode}: {r.stderr[-400:]}")
        return _bundle_token(r.stdout.strip())

    def revoke_token(self, slug: str, label: str) -> subprocess.CompletedProcess:
        return self._cli([slug, "--revoke", label])

    def list_tokens(self, slug: str) -> subprocess.CompletedProcess:
        return self._cli([slug, "--list"])

    def _post(self, url: str, body: dict, token: str, sid: str | None = None):
        headers = {
            "Authorization": f"Bearer {token}",
            "Content-Type": "application/json",
            "Accept": "application/json, text/event-stream",
        }
        if sid:
            headers["Mcp-Session-Id"] = sid
        req = urllib.request.Request(url, data=json.dumps(body).encode(),
                                     method="POST", headers=headers)
        try:
            with urllib.request.urlopen(req, context=self._ssl_ctx(), timeout=60) as resp:
                return resp.status, dict(resp.headers), resp.read().decode(errors="replace")
        except urllib.error.HTTPError as e:
            return e.code, dict(e.headers), e.read().decode(errors="replace")

    def mcp_open(self, slug: str, token: str) -> tuple[int, str | None]:
        """initialize + notifications/initialized on `/v1/{slug}/mcp`.
        Returns (status, session_id)."""
        url = f"{self.base}/v1/{slug}/mcp"
        st, hdrs, _ = self._post(url, {
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                       "clientInfo": {"name": "infra001-headless", "version": "0"}},
        }, token)
        sid = next((v for k, v in hdrs.items() if k.lower() == "mcp-session-id"), None)
        if st == 200 and sid:
            self._post(url, {"jsonrpc": "2.0", "method": "notifications/initialized"}, token, sid)
        return st, sid

    def mcp_call(self, slug: str, token: str, sid: str, tool: str, args: dict,
                 call_id: int = 2) -> tuple[int, dict | None, str]:
        """tools/call; returns (http_status, parsed JSON-RPC message or None, raw)."""
        st, _, raw = self._post(f"{self.base}/v1/{slug}/mcp", {
            "jsonrpc": "2.0", "id": call_id, "method": "tools/call",
            "params": {"name": tool, "arguments": args},
        }, token, sid)
        msg = None
        for line in raw.splitlines():
            line = line.strip()
            if line.startswith("data:"):
                line = line[5:].strip()
            if line.startswith("{"):
                try:
                    cand = json.loads(line)
                except ValueError:
                    continue
                if cand.get("id") == call_id:
                    msg = cand
        return st, msg, raw

    def observe_record_as(self, slug: str, token: str, session_id: str, topic_signal: str) -> tuple[int, str]:
        body = json.dumps({
            "type": "RecordEvent", "event_type": "tool_use", "session_id": session_id,
            "timestamp": 0, "payload": {}, "topic_signal": topic_signal,
        }).encode()
        req = urllib.request.Request(
            f"{self.base}/v1/{slug}/observe", data=body, method="POST",
            headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json"},
        )
        try:
            with urllib.request.urlopen(req, context=self._ssl_ctx(), timeout=30) as resp:
                return resp.status, resp.read().decode(errors="replace")
        except urllib.error.HTTPError as e:
            return e.code, e.read().decode(errors="replace")

    def query(self, slug: str, sql: str, params: tuple = ()) -> list[tuple]:
        """WAL-robust read-only snapshot query of the slug's store."""
        import shutil
        db = self.store_db[slug]
        tmp = f"{db}.q.{os.getpid()}.db"
        try:
            shutil.copy(db, tmp)
            for ext in ("-wal", "-shm"):
                if Path(db + ext).exists():
                    shutil.copy(db + ext, tmp + ext)
            conn = sqlite3.connect(tmp)
            try:
                return conn.execute(sql, params).fetchall()
            finally:
                conn.close()
        finally:
            for ext in ("", "-wal", "-shm"):
                try:
                    os.remove(tmp + ext)
                except OSError:
                    pass
