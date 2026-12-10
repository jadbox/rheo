#!/usr/bin/env bash
# The honest gate: the default run is green over every non-ignored target; the
# known corpus reds are published, not hidden. `--strict` fails on them.
set -uo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" = "--strict" ]; then
  echo "== strict: every target, including the ignored corpus golds =="
  cargo test --workspace --no-fail-fast -q -- --ignored
  exit $?
fi

echo "== default gate: every non-ignored test target =="
cargo test --workspace --no-fail-fast -q || exit 1

echo
echo "== known reds (ignored; the causes are in the attributes) =="
for suite in bohm_gold hiley prompts_holdout; do
  echo "-- $suite"
  cargo test -p rheo-read --test "$suite" --no-fail-fast -q -- --ignored 2>&1 | tail -2
done
exit 0
