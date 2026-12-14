#!/usr/bin/env bash
# Harvest real mutation rows from the contract census (writes bench/scale.json).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
exec python3 "$root/bench/harvest.py" "$@"
