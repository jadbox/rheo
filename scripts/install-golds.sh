#!/usr/bin/env bash
# Link the local derived-gold data back into the test paths for
# `--features derived-gold`. The links and the data are git-ignored; the public
# repo ships only authored gold.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
data=${RHEO_GOLD_DIR:-$root/tests/golds/untracked}
manifest=$data/manifest.tsv
if [ ! -f "$manifest" ]; then
    echo "missing $manifest; put the derived gold files and manifest.tsv there" >&2
    exit 1
fi
while IFS=$'\t' read -r name rel; do
    case "$name" in \#*|'') continue ;; esac
    target=$root/$rel
    mkdir -p "$(dirname "$target")"
    ln -sfn "$data/$name" "$target"
done < "$manifest"
