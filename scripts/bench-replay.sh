#!/usr/bin/env bash
# Replay pinned merged commits through the write gate.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
exec python3 "$root/bench/replay.py" "$@"
