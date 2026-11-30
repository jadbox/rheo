#!/usr/bin/env bash
# Scan the pinned published TypeScript/JavaScript corpus.
#
# The lock is local: it names files under tmpagent/, which is git-ignored, so a
# fresh checkout must install the package set first. Every file is checked
# against its hash before the reader sees it; a changed package is a new corpus
# and needs a new lock, not a silent number.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

lock="scripts/published-ts.lock"
[ -f "$lock" ] || { echo "missing $lock" >&2; exit 2; }

files=()
while IFS=$'\t' read -r hash path; do
    case "$hash" in
        ''|'#'*) continue ;;
    esac
    [ -n "$path" ] || continue
    if [ ! -f "$path" ]; then
        echo "missing corpus file: $path" >&2
        exit 2
    fi
    actual="$(sha256sum "$path" | awk '{print $1}')"
    if [ "$actual" != "$hash" ]; then
        echo "corpus hash changed: $path" >&2
        echo "  expected $hash" >&2
        echo "  actual   $actual" >&2
        exit 3
    fi
    files+=("$path")
done < "$lock"

if [ "${#files[@]}" -eq 0 ]; then
    echo "the published corpus is empty" >&2
    exit 2
fi

echo "published corpus: ${#files[@]} files, hashes verified" >&2
exec python3 scripts/scan-ts.py "${files[@]}"
