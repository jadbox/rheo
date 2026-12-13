#!/usr/bin/env bash
# Phase 1 benchmark: the contract-corpus pilot.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
exec python3 "$root/bench/run.py" "$@"
