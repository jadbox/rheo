#!/usr/bin/env bash
# Run the tests a change can reach, not the whole workspace.
#
# A src change runs that crate's lib tests; a tests/<stem>.rs change runs that
# exact test target. The full 498-target gate is for a cross-crate refactor or
# a release, not every edit — it takes ~3:30, while a scoped lib run is seconds.
#
# Usage:
#   scripts/test_scope.sh            # unstaged changes vs HEAD
#   scripts/test_scope.sh HEAD~2     # a commit range
#   scripts/test_scope.sh --full     # the honest full gate, once
set -uo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" = "--full" ]; then
  exec scripts/gate.sh
fi

base="${1:-HEAD}"
files=$(git diff --name-only "$base" -- 'crates/*' || true)
if [ -z "$files" ]; then
  echo "no crate changes since $base"
  exit 0
fi

declare -A libs tests
while IFS= read -r file; do
  [ -z "$file" ] && continue
  crate=$(printf '%s\n' "$file" | cut -d/ -f2)
  case "$file" in
    crates/*/src/*.rs) libs["$crate"]=1 ;;
    crates/*/tests/*.rs)
      stem=$(basename "$file" .rs)
      tests["$crate:$stem"]=1
      ;;
    *) : ;;
  esac
done <<< "$files"

echo "scoped since $base:"
for crate in "${!libs[@]}"; do echo "  -p $crate --lib"; done
for key in "${!tests[@]}"; do echo "  -p ${key%%:*} --test ${key##*:}"; done

status=0
for crate in "${!libs[@]}"; do
  echo "== $crate lib"
  cargo test -q -p "$crate" --lib --no-fail-fast || status=1
done
for key in "${!tests[@]}"; do
  crate=${key%%:*}
  stem=${key##*:}
  echo "== $crate --test $stem"
  cargo test -q -p "$crate" --test "$stem" --no-fail-fast || status=1
done
exit "$status"
