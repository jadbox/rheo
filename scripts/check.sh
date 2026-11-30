#!/usr/bin/env zsh
# The test loop, in tiers. Pick the tier that matches the risk of the change.
#
#   check.sh fast     library tests of the crates you touched  (~8 s)
#                     the inner loop: run it on every edit
#   check.sh corpus   the Rust round-trip corpus, fast mode    (~2 s warm)
#                     run it after any reader/writer change
#   check.sh gate     the whole workspace, parallel             (~50 s)
#                     run it before a commit, with RHEO_REQUIRE_INPUTS=1
#   check.sh all      fast + corpus + gate
#
# Why tiers: the gate is 200+ test binaries and 25 s of the 50 s is spent in
# three suites that shell out to cargo. Running it after a one-line change wastes
# the machine; running only the touched crate's library tests catches most
# mistakes in seconds.
set -u
set -o pipefail
CARGO="${CARGO:-$HOME/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin/cargo}"
tier="${1:-fast}"

changed_crates() {
  local files
  files=$(git status --porcelain 2>/dev/null | awk '{print $2}')
  print -l ${(f)files} \
    | sed -n 's|^crates/\([^/]*\)/.*|\1|p' \
    | sort -u
}

run_fast() {
  local crates args
  crates=$(changed_crates)
  if [[ -z "$crates" ]]; then
    crates="rheo-reason"
  fi
  args=()
  for c in ${(f)crates}; do args+=(-p "$c"); done
  echo "fast: ${args[*]} (library tests only)"
  $CARGO test -q "${args[@]}" --lib 2>&1 | grep -E 'test result:|error|FAILED' | sed -n '1,20p'
}

run_corpus() {
  RHEO_FAST=1 RHEO_SKIP_PROBES=1 $CARGO test -q -p rheo-rust --test round_trip \
    -- --exact workspace_bodies_round_trip_without_a_wrong --nocapture 2>&1 \
    | grep -E 'round-trip:'
}

run_gate() {
  RHEO_REQUIRE_INPUTS=1 python3 scripts/test-parallel.sh 2>&1 | tail -3
}

case "$tier" in
  fast) run_fast ;;
  corpus) run_corpus ;;
  gate) run_gate ;;
  all) run_fast; run_corpus; run_gate ;;
  *) echo "usage: check.sh [fast|corpus|gate|all]" >&2; exit 2 ;;
esac
