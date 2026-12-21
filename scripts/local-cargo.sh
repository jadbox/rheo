#!/usr/bin/env bash
# Author-only: the workstation test-thread cap. Keep test parallelism at four
# threads so local runs leave capacity for other agents and the desktop.
# Default rustc already links with rust-lld; forcing `-fuse-ld=lld` only
# changed the fingerprint and made `local-cargo.sh` builds rebuild against
# plain `cargo`.
set -euo pipefail
export RUST_TEST_THREADS="${RUST_TEST_THREADS:-4}"
exec "$@"
