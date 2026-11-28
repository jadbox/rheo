#!/usr/bin/env bash
# Fast development gate: engine + non-LSP CLI tests (~1-2 minutes, not the
# ~15-minute full gate).
# The commit gate remains the full `RHEO_REQUIRE_INPUTS=1 cargo test --workspace`
# plus clippy; this only shortens the iteration loop.
set -euo pipefail
cd "$(dirname "$0")/.."
RHEO_REQUIRE_INPUTS=1 cargo test --workspace --exclude rheo-cli
cargo test -p rheo-cli --test ask --test dune_dynamic
cargo test -p rheo-host --test prompt_bank
