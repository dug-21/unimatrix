#!/usr/bin/env bash
# e2e-cert <dir>: self-signed localhost cert for wiring-e2e (ported from nan-024-e2e.yml).
# Last stdout line is the cert dir (consumed by ci-pr.sh); also exported to $GITHUB_ENV in CI.
set -euo pipefail

if [ -z "${1:-}" ]; then
  echo "T1-GATE e2e-cert ERROR prereq missing dir argument"
  exit 2
fi
command -v openssl >/dev/null 2>&1 || { echo "T1-GATE e2e-cert ERROR prereq missing openssl"; exit 2; }

mkdir -p "$1"
cd "$1"
if ! MSYS_NO_PATHCONV=1 openssl req -x509 -newkey rsa:2048 -nodes -keyout key.pem -out cert.pem -days 2 \
  -subj "/CN=localhost" -addext "subjectAltName=DNS:localhost,IP:127.0.0.1" >&2; then
  echo "T1-GATE e2e-cert ERROR openssl certificate generation failed"
  exit 2
fi
d="$(pwd -W 2>/dev/null || pwd)"
if [ -n "${GITHUB_ENV:-}" ]; then
  echo "E2E_CERT_DIR=$d" >> "$GITHUB_ENV"
fi
echo "$d"
