#!/usr/bin/env bash
# Phase 1 real-code detection rows: seed a body change, keep the doc.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
exec python3 "$root/bench/mutate.py" "$@"
