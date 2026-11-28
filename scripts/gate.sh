#!/usr/bin/env bash
# Two gates. `full` is the commit gate. `changed` tests the crates a working
# tree actually touched, plus everything that depends on them. `fast` is the
# engine-only loop.
#
# Measured on the workspace (2026-11-28): `cargo test --workspace` runs 194
# binaries one after another, ~139 s of execution; scripts/test-parallel.sh
# runs them concurrently in ~57-86 s depending on background load. The heavy
# suites (planner, cli, live, round_trip, code_apply, dune_dynamic) are
# subprocess-bound and do not get faster from more threads.

set -euo pipefail
cd "$(dirname "$0")/.."

mode="${1:-fast}"

case "$mode" in
  fast)
    cargo clippy -p rheo-reason -p rheo-host -p rheo-cli --all-targets
    cargo test -p rheo-reason --lib
    RHEO_FAST=1 RHEO_SKIP_PROBES=1 cargo test -p rheo-reason --test round_trip
    cargo test -p rheo-reason --test spec_synthesis
    cargo test -p rheo-reason --test prose_corpus
    cargo test -p rheo-host --test update_apply
    cargo test -p rheo-cli --test audit
    cargo test -p rheo-cli --test build
    cargo test -p rheo-cli --test code_logic
    cargo test -p rheo-cli --test explain_ts
    ;;
  changed)
    packages=$(git status --porcelain \
      | awk '{print $NF}' \
      | sed -n 's#^crates/\([^/]*\)/.*#\1#p' \
      | sort -u)
    if [ -z "$packages" ]; then
      echo "no crate changes"
      exit 0
    fi
    scope=$(python3 scripts/reverse-deps.py $packages)
    echo "changed: $packages"
    echo "testing: $scope"
    args=()
    for package in $scope; do
      args+=(-p "$package")
    done
    # Iteration samples the round trip; a commit runs the full one below.
    if [ "${GATE_STRICT:-0}" != "1" ]; then
      export RHEO_FAST=1 RHEO_SKIP_PROBES=1
    fi
    RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh "${args[@]}"
    ;;
  full)
    cargo clippy --workspace --all-targets
    RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh
    ;;
  *)
    echo "usage: $0 [fast|changed|full]" >&2
    exit 2
    ;;

esac
