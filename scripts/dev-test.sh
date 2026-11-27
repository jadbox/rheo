#!/usr/bin/env bash
# Fast development loop: only the tests touched by code semantics and the
# contract gates. The full workspace gate stays for commits.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo test -p rheo-reason --lib code_eval --quiet
cargo test -p rheo-reason --test value_contract_scan --quiet
cargo test -p rheo-reason --test contract_mutants --quiet
