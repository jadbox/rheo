#!/usr/bin/env bash
# CI/pre-commit wrapper: the working diff must be witnessed.
# Exit 1 on weak/compile; 0 on witnessed or partial (unchecked files named).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
bin=${RHEO_BIN:-$root/target/debug/rheo}
exec "$bin" gate --root "$root" --test "${RHEO_TEST:-cargo test -q}" "$@"
