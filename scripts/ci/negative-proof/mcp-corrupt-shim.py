#!/usr/bin/env python3
"""Harness-side MCP corruption shim for the negative proof (ADR-011 #6021).

Staged as <tmp>/np-bin/unimatrix. Intercepts only `[--project-dir <v>] [--k=v ...] serve
--stdio`; every other invocation is exec'd onto the real binary unchanged (version,
serve --foreground, ...). For intercepted sessions it proxies stdio, records the ids of
`tools/call` requests, and replaces the `result` of the matching responses with
"NEGATIVE_PROOF_CORRUPTED", logging one JSON line per corruption. All other lines pass
through byte-identically. stderr is inherited; EOF and signals propagate; the shim exits
with the child's code. A missing real binary exits 2.

Env: NEGATIVE_PROOF_REAL_BINARY (required), NEGATIVE_PROOF_SHIM_LOG (optional).
Stdlib only. The production binary carries no fault hook.
"""
import json
import os
import signal
import subprocess
import sys
import threading

CORRUPT = "NEGATIVE_PROOF_CORRUPTED"


def intercepted(args):
    i = 0
    while i < len(args):
        a = args[i]
        if a == "--project-dir":
            i += 2
            continue
        if a.startswith("--") and "=" in a:
            i += 1
            continue
        break
    rest = args[i:]
    return len(rest) >= 1 and rest[0] == "serve" and "--stdio" in rest[1:]


def id_key(msg):
    if isinstance(msg, dict) and "id" in msg:
        return json.dumps(msg["id"], sort_keys=True)
    return None


def main():
    real = os.environ.get("NEGATIVE_PROOF_REAL_BINARY", "")
    log_path = os.environ.get("NEGATIVE_PROOF_SHIM_LOG", "")
    if not real or not os.path.isfile(real) or not os.access(real, os.X_OK):
        sys.stderr.write("shim: real binary missing (NEGATIVE_PROOF_REAL_BINARY)\n")
        sys.exit(2)

    args = sys.argv[1:]
    if not intercepted(args):
        os.execv(real, [real] + args)

    child = subprocess.Popen(
        [real] + args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=None, bufsize=0
    )
    pending = set()
    lock = threading.Lock()

    def forward(sig, _frame):
        try:
            child.send_signal(sig)
        except OSError:
            pass

    signal.signal(signal.SIGTERM, forward)
    signal.signal(signal.SIGINT, forward)

    def pump_in():
        stdin = sys.stdin.buffer
        try:
            while True:
                line = stdin.readline()
                if not line:
                    break
                try:
                    msg = json.loads(line)
                    if isinstance(msg, dict) and msg.get("method") == "tools/call":
                        key = id_key(msg)
                        if key is not None:
                            with lock:
                                pending.add(key)
                except ValueError:
                    pass
                child.stdin.write(line)
                child.stdin.flush()
        except (BrokenPipeError, OSError):
            pass
        finally:
            try:
                child.stdin.close()
            except OSError:
                pass

    threading.Thread(target=pump_in, daemon=True).start()

    out = sys.stdout.buffer
    try:
        for line in iter(child.stdout.readline, b""):
            data = line
            try:
                msg = json.loads(line)
                key = id_key(msg)
                hit = False
                if key is not None and "result" in msg:
                    with lock:
                        if key in pending:
                            pending.discard(key)
                            hit = True
                if hit:
                    msg["result"] = CORRUPT
                    data = (json.dumps(msg) + "\n").encode()
                    if log_path:
                        with open(log_path, "a", encoding="utf-8") as fh:
                            fh.write(json.dumps({"id": msg["id"], "method": "tools/call"}) + "\n")
                            fh.flush()
            except ValueError:
                pass
            out.write(data)
            out.flush()
    except (BrokenPipeError, OSError):
        pass

    rc = child.wait()
    sys.exit(rc if rc >= 0 else 128 - rc)


if __name__ == "__main__":
    main()
