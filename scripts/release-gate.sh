#!/usr/bin/env bash
# The launch gate. Run from the repository root with the lexicons present
# (`rheo doctor --fix`) and the local corpora in place; RHEO_REQUIRE_INPUTS=1
# turns a missing input into a failure rather than a skip.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

echo "== build"
cargo build --release

echo "== clippy (warnings are errors)"
cargo clippy --workspace --all-targets -- -D warnings

echo "== tests (strict inputs, all binaries in parallel)"
RHEO_REQUIRE_INPUTS=1 GATE_WALL_LIMIT=1800 GATE_SUITE_TIMEOUT=900 \
  python3 scripts/test-parallel.sh

echo "== demo (the bundled six-act fixture)"
cargo test -p rheo-cli --test demo

echo "== doctor"
./target/release/rheo doctor

echo "== release gate: ok"
