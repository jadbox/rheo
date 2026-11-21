#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
facts="${1:-10000}"
samples="${2:-50}"
top_k="${3:-256}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
cargo run --release --quiet --bin rheo-retrieval -- \
  --mode truth --facts "$facts" --samples 1 --truth "$tmp/truth.tsv" >/dev/null
for mode in memory table bm25 bfs; do
  cargo run --release --quiet --bin rheo-retrieval -- \
    --mode "$mode" --facts "$facts" --samples "$samples" --top-k "$top_k" \
    --depth 2 --truth "$tmp/truth.tsv"
done
