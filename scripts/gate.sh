#!/usr/bin/env bash
# Two gates. `full` is the commit gate. `fast` is the iteration gate for the
# engine: clippy plus the tests that exercise the laws, skipping the
# process-spawning integration suites that dominate wall time.
#
# Measured on the workspace (2026-11-28, 6 jobs): the five slowest targets are
#   rheo-cli  tests/cli.rs          19.1s  (53 spawns)
#   plugin-lsp tests/live.rs        11.4s  (live LSP)
#   rheo-cli  tests/dune_dynamic.rs  8.4s
#   rheo-cli  tests/code_apply.rs    7.5s
#   rheo-repair tests/planner.rs     7.4s
# The fast gate leaves them out; nothing is removed from `full`.

set -euo pipefail

mode="${1:-fast}"

case "$mode" in
  fast)
    cargo clippy -p rheo-reason -p rheo-host -p rheo-cli --all-targets
    cargo test -p rheo-reason --lib
    cargo test -p rheo-reason --test round_trip
    cargo test -p rheo-reason --test spec_synthesis
    cargo test -p rheo-reason --test prose_corpus
    cargo test -p rheo-host --test update_apply
    cargo test -p rheo-cli --test audit
    cargo test -p rheo-cli --test build
    cargo test -p rheo-cli --test code_logic
    cargo test -p rheo-cli --test explain_ts
    ;;
  full)
    cargo clippy --workspace --all-targets
    RHEO_REQUIRE_INPUTS=1 cargo test --workspace
    ;;
  *)
    echo "usage: $0 [fast|full]" >&2
    exit 2
    ;;
esac
