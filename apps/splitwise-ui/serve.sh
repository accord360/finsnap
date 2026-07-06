#!/usr/bin/env bash
# Serve the Splitwise UI on port 3000.
# The dev-server port is a `dx serve` CLI flag (Dioxus.toml has no field for it),
# so this wrapper bakes it in. Extra args are forwarded, e.g. ./serve.sh --platform desktop
set -euo pipefail
cd "$(dirname "$0")"
exec dx serve --port 3000 "$@"
