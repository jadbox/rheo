#!/usr/bin/env bash
# Author-only: run cargo with lld and the workstation test-thread cap.
# Public builds do not need this; the tracked Cargo config uses the default
# linker so a clean clone works without lld.
set -euo pipefail
export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C link-arg=-fuse-ld=lld"
export RUST_TEST_THREADS="${RUST_TEST_THREADS:-13}"
exec "$@"
