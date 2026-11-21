#!/usr/bin/env bash
# Measure the functional snapshot and shared branch view at 0, 1, 10, and 100 branches.
# Each count runs in its own process so VmHWM/VmRSS are comparable.
set -euo pipefail
cd "$(dirname "$0")/.."

facts="${1:-10000}"
kind="${2:-assume}"
modes="${3:-snapshot view snapshot-affected view-affected}"
for mode in $modes; do
    for branches in 0 1 10 100; do
        cargo run --release --quiet --bin rheo-branch -- \
            --facts "$facts" --branches "$branches" --kind "$kind" --mode "$mode"
    done
done
