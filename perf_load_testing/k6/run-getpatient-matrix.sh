#!/usr/bin/env bash
set -euo pipefail

# Compatibility entry point. The actual focused runner lives in db/.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec "$SCRIPT_DIR/../db/run-parallel-latency.sh" "$@"
