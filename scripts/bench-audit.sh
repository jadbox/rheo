#!/usr/bin/env bash
# False-proof audit: change one doc bound/polarity per proof; `holds` is fatal.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
exec python3 "$root/bench/audit.py" "$@"
