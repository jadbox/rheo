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

echo "== tests (strict inputs)"
RHEO_REQUIRE_INPUTS=1 cargo test --workspace

echo "== demo (the bundled six-act fixture)"
cargo test -p rheo-cli --test demo

echo "== doctor"
./target/release/rheo doctor

echo "== release gate: ok"
