# Connecting a Client to a Remote Unimatrix Server

Connect Claude Code, Codex CLI, or Gemini CLI to a remote Unimatrix instance over HTTPS. A client attaches with a single `init` command that wires both the MCP tool surface and the pure-JS HTTP hook client automatically. Telemetry then flows over the per-slug route `POST /v1/{slug}/observe` — there are no hand-rolled curl hook scripts and no local `unimatrix` platform binary on the client machine.

## Prerequisites

- Node.js >= 22 on the client machine, with `npx` access to `@dug-21/unimatrix`. The remote attach is pure JS — no platform binary and no ONNX model are required, so it runs on Linux, macOS (Apple Silicon), and Windows.
- A running Unimatrix server reachable over HTTPS (the container HTTPS posture: TLS-only port 8443, `GET /health` the only unauthenticated endpoint).
- At least one project registered on the server (`unimatrix project register <slug>`) and a connection bundle emitted for it (see below). A client never mints a slug; it attaches to one the operator has already registered.

---

## Attach modes

There are two ways to attach a client. The **canonical** path is the per-project connection bundle (`init --bundle <blob>`). The **legacy** `--remote <url> --token <tok>` path is documented for completeness only.

### Bundle attach (canonical)

The operator emits a per-project connection bundle on the server, then the client consumes it.

**1. Operator emits the bundle (on the server):**

```bash
docker exec <container> unimatrix --project-dir /data client-bundle <slug> --label <client>-<slug>
```

Outside a container, run `unimatrix client-bundle …` as the server's user, with the server's `--project-dir`. The project must be registered.

Stdout is a single opaque `unimatrix-bundle:` (`v:2`) blob — it carries the server-composed MCP and observe endpoint URLs (the slug is already baked in by the server), a new bearer token, and the certificate's `sha256:` fingerprint. The token works on this project only; every other project answers `403`. The blob is shown once. Stderr echoes the URLs, fingerprint, label, mode, slug and the command that revokes the token, never the token itself. Without `--label`, a label is generated.

> **The bundle is this project's Admin credential.** `agent_id` is self-asserted, so whoever holds a default bundle can declare `human` and quarantine entries or enroll agents in this project. Give untrusted or automated clients a [`--headless`](#headless-automation-access) bundle.

**2. Client attaches (on the client machine):**

```bash
npx @dug-21/unimatrix init --bundle <blob>
```

The bundle path takes **no `--slug`** — the blob already encodes the slug, and the client composes no paths. `init` wires the pure-JS HTTP hook client into `.claude/settings.local.json` (via the per-machine shim `~/.unimatrix/bin/unimatrix`) and registers a `stdio` `unimatrix` MCP server per machine in `~/.claude.json` under `projects[<root>]` (a fingerprint-pinned stdio→HTTPS bridge; owned entries in project `.mcp.json` are removed), so a bundle attach gives the full `context_*` MCP tool set over HTTPS, not just telemetry. The bearer credential (token, `observe_url`, `mcp_url`, and the certificate fingerprint) is written out-of-tree to `~/.unimatrix/<projectHash>/remote.json` (mode 0600) — never inside the repo working tree — so a stray `git add -A` cannot commit a live credential. `init` validates connectivity with a pinned `Ping` over fingerprint-pinned HTTPS before writing config.

**3. Telemetry flows automatically.** The wired hook client reads `observe_url` and the certificate fingerprint from the credential store and POSTs `HookRequest` frames to the server-composed `POST /v1/{slug}/observe` route over fingerprint-pinned HTTPS. The client posts to the finished URL verbatim, and the server refuses its token on any other project.

### Direct attach (legacy)

> **Legacy.** This `--remote <url> --token <tok>` form is documented for completeness only. It is effectively unused, will not be invested in, and does **not** support cloud MCP — cloud MCP is bundle-only. Prefer bundle attach above.

```bash
npx @dug-21/unimatrix init --remote https://uni.example.com --token <token>
```

`<token>` must be a token from a bundle issued for the project; the host token is refused. This wires the HTTP hook client for telemetry only. `init` does not register a `unimatrix` MCP server on this path and emits a loud, deterministic message stating that cloud MCP requires a `v:2` bundle. The path forward for a legacy client is to migrate to a `v:2` bundle.

---

## How telemetry works

The `init`-wired pure-JS hook client reads `observe_url` and the certificate fingerprint from the out-of-tree credential store and POSTs `HookRequest` frames to `/v1/{slug}/observe` over fingerprint-pinned HTTPS. Sync events (`UserPromptSubmit`, `PreCompact`, `SubagentStart`) request `Accept: text/plain` so the server formats injection text; fire-and-forget events stream transcript deltas in a separate POST so the server's per-session buffer stays authoritative. The client is fail-open (exit 0 always, never blocks the host CLI) and uses a disk-backed event queue for graceful degradation.

The client pins the server's exact leaf certificate by its `sha256:` fingerprint — there is no certificate-authority trust path — so a self-signed cert is trusted by pinning rather than by a CA. The published port is TLS-only 8443; `GET /health` is the only unauthenticated endpoint.

Multiple distinct LLM CLIs (Claude Code, Codex CLI, Gemini CLI) attach the same server identically, each as a separate client connection. Each client instance is bound to exactly one project; a different project means a separate bundle and a separate client instance.

---

## Certificate rotation

When the operator rotates the server certificate, re-emit the bundle and re-run the attach on each client:

```bash
unimatrix client-bundle <slug> --label <client>-<slug>-2   # operator: new fingerprint and token
npx @dug-21/unimatrix init --bundle <blob>   # each client: re-attach
```

A presented certificate that does not match the pinned fingerprint is rejected with a clear, diagnosable mismatch error directing you to re-bundle. See [docs/cert-rotation.md](cert-rotation.md) for the operator rotation procedure.

---

## Tokens

### Client tokens

Every `client-bundle` run issues a new token bound to one project. To replace one, issue a new bundle, re-attach the client, then revoke the old label:

```bash
docker exec <container> unimatrix --project-dir /data client-bundle <slug> --label <client>-<slug>-2
docker exec <container> unimatrix --project-dir /data client-bundle <slug> --revoke <client>-<slug>
```

Labels are unique across the whole server and can never be reused.

Run the commands as shown, as the server's user or as root. Any other user is refused, because the server could not read the files it would create.

On a new data volume, start the server once before you run any command as root. Until then nothing shows which user the server runs as, so everything the command creates stays owned by root and the server cannot use it.

If `project register` was run as root with an older version, the store belongs to root and the server does not start: `failed to open store for slug '<slug>'` with `attempt to write a readonly database`. To repair it, give the store directory back to the server's user. The data and the client tokens are kept:

```bash
docker run --rm -v <volume>:/data busybox chown -hR 65532:65532 /data/.unimatrix/<slug>
docker start <container>
```

This `chown -hR` is the only repair for a root-owned store. It is also the one printed by `snapshot --slug` (see [Snapshots of a project](#snapshots-of-a-project)).

### Editing a project's `config.toml`

`/data/.unimatrix/<slug>/config.toml` holds the project's own settings, for example its categories. No command changes them, so edit the file by hand and restart the server:

```bash
docker cp <container>:/data/.unimatrix/<slug>/config.toml .
# edit config.toml
docker cp config.toml <container>:/data/.unimatrix/<slug>/config.toml
docker restart <container>
```

The server writes this file with mode `0644`: only its owner, the server's user (UID 65532), can change it. On a bind mount, a host user with another UID needs `sudo` or a root container to edit it. Keep it readable for the server and not writable by group or others, or the server does not start.

### Tokens and `project delete`

| Command | Client tokens of the project |
|---|---|
| `project delete <slug>` | Kept. The data is preserved, and registering the slug again brings back the same project for the same clients. To cut a client off, use `--revoke`. |
| `project delete <slug> --purge --confirm <slug>` | All revoked, before the data is destroyed. |

Both commands remove the project's `[[projects]]` stanza from `config.toml`. The file is rewritten, so comments in it are lost. A running server keeps serving the project until it restarts.

**To purge a project in a container**, de-register it, restart, then purge. Purge is refused while a server is serving the project, and it changes nothing in that case:

```bash
docker exec <container> unimatrix --project-dir /data project delete <slug>
docker restart <container>
docker exec <container> unimatrix --project-dir /data project delete <slug> --purge --confirm <slug>
```

Or stop the server and purge from a one-off container with the same volume:

```bash
docker stop <container>
docker run --rm -v <volume>:/data <image> --project-dir /data project delete <slug> --purge --confirm <slug>
docker start <container>
```

- Purge prints the label of each token it revokes. A token that also covers other projects is revoked entirely, and purge names those projects.
- Purge covers every `tokens.json` under `/data/.unimatrix/`, not only the one of the given `--project-dir`. If one of them cannot be read, purge names it and changes nothing.
- If purge fails partway, fix the reported error and run it again. It also works when only tokens are left and the data is already gone.
- A failure such as `failed to revoke the client tokens in <path>/tokens.json` means that table's owner does not match the user that ran purge. The project's stanza is already removed, and the tokens in earlier tables are already revoked and printed. Re-run the purge as root (`docker exec -u 0 <container> unimatrix --project-dir /data project delete <slug> --purge --confirm <slug>`). The re-run revokes only tokens that are still active, so it is safe.
- If `config.toml` cannot be written (read-only, or bind-mounted as a single file), the command stops before it changes anything. Remove the project's `[[projects]]` stanza by hand, restart the server, then run the command again.
- `project register <slug>` refuses a slug that has no store while tokens of an earlier project with that name are active. It lists their labels. Run the purge command above, then register again.
- To rebuild a lost store with `project register` and `import` on the same host, purge first, then issue new bundles. Restoring the project's directory from a backup keeps the old bundles working.

**Limits of `project delete`:**

- **After an upgrade, restart every server before any purge.** A server that still runs an older version is not detected, and a purge would delete a store that is in use.
- Purge detects servers on the same kernel only. A command run on a macOS host does not see a server inside a Docker VM. Do not move or replace a project's directory while a server is running.
- On a filesystem without file locking (`flock`), the server logs a warning and serves the project, and purge is refused with instructions for removing the project by hand.
- Only the `config.toml` of the given `--project-dir` is edited. If the global config or `UNIMATRIX_CONFIG` still declares the project, the command prints a warning. **Stanzas in the `config.toml` of another `--project-dir` are neither removed nor reported.** Remove them by hand: that server skips the purged project at boot, or does not start if it was its only one, and it would serve a new project later registered under the same name.
- `register` and purge refuse names of 16 hex characters, symlinks, and directories that hold a server's own files or do not look like a project store.

**A project whose store is missing.** At boot, a declared project without a store is skipped with an `ERROR` in the log, and its requests get `404`. The server does not start if no declared project has a store. Check first that the data volume is mounted, or restore the project's directory from a backup. If the data is gone for good, run `project delete <slug>`. If the container does not stay up, use the `docker run --rm` form above.

**A `WARN` that the model cache is writable by other users** needs a new download, not only new permissions. See [Model Cache Permissions](../README.md#model-cache-permissions).

### Snapshots of a project

`snapshot --slug` copies one project's store while the server runs. It writes a new directory per run, `/data/archive/<slug>/<UTC-timestamp>/` in the container (`~/archive/<slug>/<UTC-timestamp>/` on a workstation), with `unimatrix.db` and `vector/`. The command prints that path on stdout and nothing else on stdout. The location is fixed: `--project-dir` selects neither the store nor the archive, and `--out` cannot be combined with `--slug`.

Take a dry run first. It shows the plan and the result of every check, opens no database and writes nothing. It exits non-zero when the real run would be refused. It does not check whether the target is writable.

<!-- smoke:snapshot -->
```bash
docker exec <container> unimatrix --project-dir /data snapshot --slug <slug>
```

<!-- smoke:dry-run -->
```bash
docker exec <container> unimatrix --project-dir /data snapshot --slug <slug> --dry-run
```

- **Sensitive.** A snapshot holds agent IDs, session IDs and the full query history. Do not commit it or share it outside your environment. Delete it after use.
- **No pruning.** Nothing deletes snapshots. They use the same disk as the live stores, so delete the ones you no longer need.
- **Backups.** Snapshots are part of `/data` backups. They remain after `project delete --purge`.
- **Ownership.** On a bind mount, the files belong to the server's user (UID 65532).
- **Who may run it.** The server's user, or root, which continues as the owner of the store's database. Any other user is refused.
- **Free space.** A snapshot needs room for one full copy (database, WAL and index). If there is less, or the space cannot be determined, the command refuses before writing. `snapshot --out` does the same for the directory of `--out`; choose a directory on another disk then.
- **Index.** The index in `vector/` is the last saved state, so it can lag the database. To take an eval baseline, restart the server before the snapshot (GH #1246). The warnings mean: fewer entries are searchable than the database holds; the index could not be verified (an index without checksums); or there is no usable index, so `vector/` is empty.
- **Index and database.** The comparison of index and database does not prove that they belong together.
- **Eval baselines.** A project with its own `config.toml` needs a matching eval profile, because the snapshot does not contain that file.

**Refusals and repairs.** The command prints a repair only for the store base, for `archive` and for what is under them. For a directory elsewhere, or one reached through a link, it prints the path and the system error, and the operator decides. No repair command is printed when the store base or `archive` is itself a link, or when the path of `HOME` contains a link or `..` (for example `/home` -> `/usr/home`): use a bind mount instead of a link for another disk, or set `HOME` to its path without links and `..`. The repairs are:

- An unreadable directory under the store base: `chown -h` to the server's user, or `chmod u+rx` or `chmod u+rwx`, as the command names.
- An `archive` that others can write to: `chmod go-w`.
- An `archive` or `archive/<slug>` that the server's user cannot write to or read: `chown -h` or `chmod`, as the command names.
- A store whose database and store base have different owners: `chown -hR` on the store directory. For a linked `unimatrix.db` whose target is outside the store directory, `chown -hR` does not change the target; the error says so.
- A root-owned store: `chown -hR` on the store directory is the only repair.

The command prints the exact line; its `<mount>` is the volume or host path, which is `<volume>` in the blocks below. The image has no shell or `chown`, so run the repairs with a busybox container:

<!-- smoke:repair-dir -->
```bash
docker run --rm -v <volume>:/data busybox chown -h 65532:65532 '<directory>'
```

<!-- smoke:repair-mode -->
```bash
docker run --rm -v <volume>:/data busybox chmod go-w '<directory>'
```

Use `chmod u+rx` or `chmod u+rwx` in the same form when the command names one of them.

<!-- smoke:repair-store -->
```bash
docker run --rm -v <volume>:/data busybox chown -hR 65532:65532 /data/.unimatrix/<slug>
docker start <container>
```

**Deleting snapshots.** The image has no `rm`, so use busybox. Delete one snapshot, or the `.partial` directories of interrupted runs, only when no snapshot is running. A `.partial` directory is an interrupted run.

<!-- smoke:delete-snapshot -->
```bash
docker run --rm -v <volume>:/data busybox rm -r /data/archive/<slug>/<timestamp>
```

<!-- smoke:delete-partial -->
```bash
docker run --rm -v <volume>:/data busybox sh -c 'rm -r /data/archive/<slug>/*.partial'
```

### Host token

`{data_dir}/token` is a host-wide operator token, not a client credential. No bundle contains it, and the server refuses it by default (`401`, `legacy token disabled`).

An operator can enable it with `[http] legacy_token_enabled = true` or `UNIMATRIX_LEGACY_TOKEN_ENABLED=true`. It is then accepted on **every** project with read-write access, never Admin. The server logs a warning at each boot while it is enabled.

To replace its value:

```bash
docker exec <container> unimatrix --project-dir /data rotate-host-token
```

The running server accepts the new value and refuses the old one without a restart. The command prints the file path, never the value. Client tokens are not affected.

---

## Upgrading from 0.12.x

Bundles issued by 0.12.x without `--headless` carry the host token. After the upgrade every one of them gets `401`, and **hook telemetry stops without an error on the client**, so work through the full list of clients. `--headless` bundles keep working.

To avoid a gap for a client, give it an interim `--headless --mode read-write` bundle on 0.12.x before step 1 (no Admin), then a default bundle in step 4. Labels are never reused, so the interim and default bundles need different labels, for example `<client>-<slug>-interim` and `<client>-<slug>`. Once the client is attached with its step-4 bundle, revoke the interim token:

```bash
docker exec <container> unimatrix --project-dir /data client-bundle <slug> --revoke <client>-<slug>-interim
```

**Slugs purged and registered again before the upgrade.** `project register` only checks for stale tokens when a slug has no store. A slug that was purged and then registered again on 0.12.x already has a store, so its old `--headless` tokens stay active and the upgrade does not revoke them. For each such slug, list its tokens and revoke every active label created before the re-registration:

```bash
docker exec <container> unimatrix --project-dir /data client-bundle <slug> --list
docker exec <container> unimatrix --project-dir /data client-bundle <slug> --revoke <label>
```

Do this before step 4 so that no client keeps a token from before the purge.

1. **Back up `tokens.json`**, if it exists (it holds hashes, not tokens). First find what backs `/data`:

   ```bash
   docker inspect -f '{{range .Mounts}}{{if eq .Destination "/data"}}{{.Type}} {{.Name}} {{.Source}}{{end}}{{end}}' <container>
   ```

   The output is `volume <name> <path>` or `bind <path>`. Use `<mount>` below: the volume name for `volume` (Compose prefixes it with the project name, e.g. `unimatrix_unimatrix-data`), or the host path for `bind`. `<hash>` is the directory under `/data/.unimatrix/`.

   ```bash
   docker run --rm -v <mount>:/data busybox \
     cp -p /data/.unimatrix/<hash>/tokens.json /data/.unimatrix/<hash>/tokens.json.bak
   ```

2. **Upgrade** the image and restart.
3. **Rotate the host token**, so that the value inside the old bundles can never be used again:

   ```bash
   docker exec <container> unimatrix --project-dir /data rotate-host-token
   ```

4. **Re-issue a bundle for every client of every project**, and attach it:

   ```bash
   docker exec <container> unimatrix --project-dir /data client-bundle <slug> --label <client>-<slug>   # server
   npx @dug-21/unimatrix init --bundle <blob>                                                  # client
   ```

   Give CI jobs and scripts `--headless` bundles instead.
5. **Check each client off a list** of the machines, repositories and CI jobs that used a 0.12.x bundle, and [verify each one](#2-client-works-a-real-authenticated-context_-op-over-the-pinned-tls-bundle). The server cannot find missed clients for you: after the rotation an old bundle is just an unknown token (a generic `401`). The boot warning only names projects that have no active token at all.

Old bundles cannot be restored after step 3, and enabling the host token does not bring them back. Issue new ones.

**Rolling back to 0.12.x.** Those versions reject a `tokens.json` that contains `admin` tokens, and then refuse every scoped token, including `--headless` ones. Stop the server, restore the backup from step 1, and start the old version:

```bash
docker run --rm -v <mount>:/data busybox \
  cp -p /data/.unimatrix/<hash>/tokens.json.bak /data/.unimatrix/<hash>/tokens.json
```

Restoring the backup has two side effects:

- **Tokens revoked after the backup come back to life.** The backup predates those revocations, so each one is valid again. This includes tokens revoked by `project delete --purge`. Keep a record of every `--revoke` label you run and every label a purge prints after step 1, and after the restore run `docker exec <container> unimatrix --project-dir /data client-bundle <slug> --revoke <label>` again for each one.
- **If step 3 was skipped, old bundles work on every project again.** The host token file is not part of the backup, so its value is unchanged and the old bundles' embedded host token is accepted on every project. Run step 3 before any rollback.

Tokens issued after the backup are lost, so re-issue those bundles.

### Root-owned `tokens.lock` (0.12.x only)

This applies while you run 0.12.x, including after a rollback to it. Newer versions lock the data directory itself and ignore `tokens.lock`: they neither read, change nor remove a leftover one, and it needs no repair unless you roll back.

Do not run the 0.12.x credential commands (`client-bundle --headless`, `client-bundle --revoke`) at the same time as any credential command of a newer version against the same data directory. They do not lock each other out, so a token or a revocation can be lost.

Running `client-bundle --headless` or `--revoke` as root on 0.12.x leaves `{data_dir}/tokens.lock` and `tokens.json` owned by root with mode `0600`. The server user (UID 65532) can then open neither: the server refuses every headless token, and `client-bundle --headless` and `--revoke` fail with `tokens.json lock open failed`. Running them as root again does not help, because 0.12.x never hands the files over.

Give both files back to the server user. The image is distroless: it has no shell or `chown`, so this runs outside the container. Use the `<mount>` from the `docker inspect` in step 1 of the upgrade above:

- Named volume (`volume`):

  ```bash
  docker run --rm -v <mount>:/data busybox \
    chown -h 65532:65532 /data/.unimatrix/<hash>/tokens.lock \
      /data/.unimatrix/<hash>/tokens.json
  ```

- Bind mount (`bind`), on the host:

  ```bash
  sudo chown -h 65532:65532 <mount>/.unimatrix/<hash>/tokens.lock \
    <mount>/.unimatrix/<hash>/tokens.json
  ```

After this, the default container user can run the commands again. A root-owned `tokens.json` also has to be repaired this way if you upgrade.

---

## Proxy-Terminated Deployments

When TLS is terminated by a reverse proxy (nginx, Caddy, cloud load balancer), set `[tls] enabled = false` in the server's `config.toml`. The server binds plain HTTP; the proxy handles TLS. Bearer token auth still applies — the proxy does not handle authentication.

---

## Headless automation access

CI jobs, scripts, and other non-interactive agents attach with a **scoped headless token** minted per slug. Each token is bound to exactly one slug, carries a fixed mode (`read` or `read-write`), and is revocable by label without touching any other client. It never receives Admin.

### Mint, list, revoke (server host)

```bash
unimatrix project register alpha          # existing step; slugs are never minted by clients
unimatrix client-bundle alpha --headless --mode read --label ci-read --trust ca > ci-read.bundle
unimatrix client-bundle alpha --list      # stderr table: label, mode, slugs, created, state — no secrets
unimatrix client-bundle alpha --revoke ci-read
```

- Stdout is one `unimatrix-bundle:` blob and nothing else; store it as a CI secret immediately — it is shown once and the server keeps only a hash. Stderr echoes URLs, trust, label, mode and slug, never the token.
- Labels are unique forever: a revoked label cannot be reused. A revoked token is rejected with `401` on its next request; audit rows it wrote keep its `token:<label>` attribution.
- Set `UNIMATRIX_PUBLIC_URL` on the server before minting, or the bundle carries a placeholder URL.

### Mode semantics

| Mode | Capabilities | Observe / telemetry | Learning signals |
|---|---|---|---|
| `read` | Read + Search | rejected `403`; the client logs one warning, latches observe off for that token (no further posts), and the job does **not** fail | none recorded |
| `read-write` | Read + Search + Write + SessionWrite | accepted | recorded |
| `admin` | `read-write` + Admin | accepted | recorded |

`context_cycle_review` requires Write, because it stores the review it derives: a `read` token cannot run it.

`admin` is the mode of a default bundle and cannot be requested with `--headless`. It allows Admin only to an `agent_id` that holds Admin in that project. `read` and `read-write` never grant Admin. A token bound to `alpha` gets `403` on every `/v1/<other-slug>/…` route.

Residual gap: within a token's ceiling the `agent_id` argument is self-asserted (a `read-write` token with no `agent_id` writes as `anonymous`). The ceiling, not `agent_id`, is the security boundary.

### Trust: pinned vs CA

- **Pinned (default, `--trust pin`)**: the bundle carries the server leaf's `sha256:` fingerprint; use this with the self-signed cert the server provisions.
- **CA (`--trust ca`)**: the bundle carries `fp: null` and the client verifies the server cert against the CA store with hostname checking. Use it only when the server presents a CA-issued cert (for example behind a proxy with a public cert). For a private CA, point Node at it with `NODE_EXTRA_CA_CERTS=/path/to/ca.pem`.
- `NODE_TLS_REJECT_UNAUTHORIZED` is **ignored** on the CA path: certificate verification cannot be switched off. Never set it as a workaround — fix the trust chain instead.

### Attach with `UNIMATRIX_BUNDLE` (no `init`)

The bridge and the observe client read the bundle straight from the environment; no `init`, no `remote.json`, no project hash.

| Variable | Meaning |
|---|---|
| `UNIMATRIX_BUNDLE` | The headless bundle. Takes precedence over every other credential source. |
| `UNIMATRIX_PROJECT_ROOT` | Required with any headless variable. Absolute path of the repository the headless credential belongs to; headless env applies only when the working directory is inside it. Without it, hooks and the MCP bridge treat every directory as not a Unimatrix project and exit 0 silently. |
| `UNIMATRIX_REMOTE_HEADERS` | JSON object of extra request headers, e.g. for an access proxy. |
| `NODE_EXTRA_CA_CERTS` | Private CA bundle for `--trust ca` bundles. |

- `UNIMATRIX_BUNDLE` cannot be combined with `UNIMATRIX_REMOTE_MCP_URL`, `UNIMATRIX_REMOTE_URL`, `UNIMATRIX_REMOTE_TOKEN` or `UNIMATRIX_REMOTE_FINGERPRINT`; the client exits with an error naming the conflicting variable.
- An empty value is treated as unset (no trimming).
- PowerShell is not supported as a hook shell.
- `UNIMATRIX_REMOTE_MCP_URL` and `UNIMATRIX_REMOTE_URL` must be `https://` URLs; any other scheme is rejected (the token is never sent in cleartext). The hook logs one stderr line and exits 0; the bridge exits 1.
- If the MCP `initialize` fails (refused token, unreachable or hung server), the bridge returns a JSON-RPC error, writes one stderr line naming the failure (e.g. `mcp-bridge: auth 401: token invalid or revoked`), and exits 1 when the client closes it. `claude -p` still exits 0, so runners must check `mcp_servers[].status` in the `init` event of its `stream-json` output.
- One `mcp-bridge: MCP endpoint returned HTTP 422` stderr line is normal in a healthy Claude Code session: it comes from a probe sent before `initialize`. Do not treat any stderr output as a failure.

### Extra headers (`UNIMATRIX_REMOTE_HEADERS`)

```bash
export UNIMATRIX_REMOTE_HEADERS='{"CF-Access-Client-Id":"<id>","CF-Access-Client-Secret":"<secret>"}'
```

At most 32 headers, names must be valid HTTP tokens, values printable ASCII up to 8 KiB, and no case-insensitive duplicates. Reserved names cannot be set: `Authorization`, `Mcp-Session-Id`, `Host`, `Content-Length`, `Content-Type`, `Transfer-Encoding`, `Connection`, `Accept`. Header values are never logged.

### Direct HTTPS (curl)

Any HTTP client can speak MCP Streamable HTTP directly. Decode the bundle (Node is enough; `CA` is only needed for a private CA):

```sh smoke
MCP_URL=$(node -e 'console.log(JSON.parse(Buffer.from(process.argv[1].slice(17),"base64url")).mcp_url)' "$UNIMATRIX_BUNDLE")
TOKEN=$(node -e 'console.log(JSON.parse(Buffer.from(process.argv[1].slice(17),"base64url")).token)' "$UNIMATRIX_BUNDLE")
CURL="curl -sS --fail ${CA:+--cacert $CA} -H Content-Type:application/json -H Accept:application/json,text/event-stream"
```

Initialize and confirm the session, then call a tool:

```sh smoke
$CURL -H "Authorization: Bearer $TOKEN" -D headers.txt \
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"curl","version":"0"}}}' \
  "$MCP_URL" > /dev/null
SID=$(grep -i '^mcp-session-id:' headers.txt | cut -d' ' -f2 | tr -d '\r')
$CURL -H "Authorization: Bearer $TOKEN" -H "Mcp-Session-Id: $SID" \
  -d '{"jsonrpc":"2.0","method":"notifications/initialized"}' "$MCP_URL" > /dev/null
```

```sh smoke
$CURL -H "Authorization: Bearer $TOKEN" -H "Mcp-Session-Id: $SID" \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"context_lookup","arguments":{"query":"deploy"}}}' \
  "$MCP_URL"
```

With a pinned (self-signed) bundle, curl cannot pin by fingerprint; use the bridge below, or `--cacert` the server's own `cert.pem`.

### Generic MCP client (stdio bridge)

Any MCP client that launches a stdio server can use the bridge with the bundle in its environment:

```json mcp-config
{
  "mcpServers": {
    "unimatrix": {
      "command": "npx",
      "args": ["-y", "@dug-21/unimatrix", "mcp-bridge"],
      "env": { "UNIMATRIX_BUNDLE": "<bundle>", "UNIMATRIX_PROJECT_ROOT": "/absolute/path/to/repo" }
    }
  }
}
```

The bridge expects a real MCP client: it relays requests after the `initialize` handshake completes. For shell scripts and CI, use the curl recipe above.

### GitHub Actions example

Store the bundle as a repository secret. This is an example for your own workflow — Unimatrix ships no workflow file.

```yaml
jobs:
  knowledge:
    runs-on: ubuntu-latest
    env:
      UNIMATRIX_BUNDLE: ${{ secrets.UNIMATRIX_BUNDLE_CI_READ }}
      UNIMATRIX_PROJECT_ROOT: ${{ github.workspace }}
    steps:
      - uses: actions/setup-node@v4
        with:
          node-version: 24
      - name: Search Unimatrix
        run: |
          MCP_URL=$(node -e 'console.log(JSON.parse(Buffer.from(process.argv[1].slice(17),"base64url")).mcp_url)' "$UNIMATRIX_BUNDLE")
          TOKEN=$(node -e 'console.log(JSON.parse(Buffer.from(process.argv[1].slice(17),"base64url")).token)' "$UNIMATRIX_BUNDLE")
          CURL="curl -sS --fail -H Content-Type:application/json -H Accept:application/json,text/event-stream"
          $CURL -H "Authorization: Bearer $TOKEN" -D headers.txt \
            -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"gha","version":"0"}}}' \
            "$MCP_URL" > /dev/null
          SID=$(grep -i '^mcp-session-id:' headers.txt | cut -d' ' -f2 | tr -d '\r')
          $CURL -H "Authorization: Bearer $TOKEN" -H "Mcp-Session-Id: $SID" \
            -d '{"jsonrpc":"2.0","method":"notifications/initialized"}' "$MCP_URL" > /dev/null
          $CURL -H "Authorization: Bearer $TOKEN" -H "Mcp-Session-Id: $SID" \
            -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"context_search","arguments":{"query":"release checklist"}}}' \
            "$MCP_URL"
```

With a `read` bundle the search succeeds and `context_store` is rejected with a capability error. With a `read-write` bundle `context_store` on the bundle's slug succeeds; any other slug returns `403`.

---

## Verifying the connection

### 1. Liveness (server is up)

The `/health` endpoint requires no authentication:

```bash
curl https://<host>:8443/health
```

Returns:

```json
{"version": "x.y.z", "schema_version": 27}
```

Use this for Docker HEALTHCHECK or external monitoring. Note: `/health` proves only
that the server is *up* — not that *your client works*. For that, do step 2.

The image's own `HEALTHCHECK` runs `unimatrix health` instead. If that command finds the state directories writable by other users, it corrects their modes and writes a `WARNING:` line to stderr only. Under Docker that is the health-check log, which keeps the last 5 results, not `docker logs`:

```bash
docker inspect -f '{{range .State.Health.Log}}{{.Output}}{{end}}' <container>
```

### 2. Client works (a real authenticated `context_*` op over the pinned-TLS bundle)

After `unimatrix init --bundle …` writes the MCP entry to `~/.claude.json`, confirm the attached client can
perform a real operation over the pinned-TLS bundle path — not just reach `/health`. This
reads the bridge command your `init --bundle` wrote into `~/.claude.json` (under
`projects[<root>]`; `$CLAUDE_CONFIG_DIR/.claude.json` if set) and drives one stateless
`context_status` call through it. Run it from the project root (requires `jq`):

```bash
printf '%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"verify","version":"1.0.0"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"context_status","arguments":{}}}' \
  | node "$(jq -r --arg p "$PWD" '.projects[$p].mcpServers.unimatrix.args[0]' ~/.claude.json)" \
         "$(jq -r --arg p "$PWD" '.projects[$p].mcpServers.unimatrix.args[1]' ~/.claude.json)"
```

A non-error JSON-RPC result (no `"error"` field, no `"isError": true`) confirms the client
performs real `context_*` operations over the pinned-TLS bundle. This is the same check the
release smoke's client-works gate runs (`docker-http-posture-smoke.sh`, Gate 9).

---

_Verified on v0.12.0_
