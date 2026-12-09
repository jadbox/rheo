#!/usr/bin/env bash
# The contract corpus census: a reproducible denominator for the Understand
# faculty. Reads version-pinned crates from the local cargo registry (no
# network, no writes), prints one line per crate plus the aggregate.
#
# Usage: scripts/contract-corpus.sh [crate-version ...]
# Default: the six crates measured on 2026-12-09.
set -euo pipefail
cd "$(dirname "$0")/.."

crates=("$@")
if [ ${#crates[@]} -eq 0 ]; then
  crates=(glam-0.33.12 x11rb-protocol-0.13.2 bevy_ecs-0.20.1 time-0.3.55 bytes-1.12.1 clifford-0.3.0 aho-corasick-1.1.4 itertools-0.14.0)
fi

out=$(mktemp)
trap 'rm -f "$out"' EXIT

for crate in "${crates[@]}"; do
  dir=$(ls -d "$HOME/.cargo/registry/src"/*/"$crate" 2>/dev/null | head -1 || true)
  if [ -z "$dir" ]; then
    echo "CONTRACT dir=$crate missing (registry cleaned); skipped"
    continue
  fi
  RHEO_CONTRACT_DIR="$dir" cargo test -q -p rheo-read --test contract_corpus \
    -- --ignored --nocapture 2>&1 | grep '^CONTRACT' >>"$out" || true
done

cat "$out"
echo "--- aggregate ---"
awk '
  /^CONTRACT/ {
    for (i = 1; i <= NF; i++) {
      if ($i ~ /^engaged=/)    { split($i, a, "="); engaged    += a[2] }
      if ($i ~ /^proofs=/)     { split($i, a, "="); proofs     += a[2] }
      if ($i ~ /^findings=/)   { split($i, a, "="); findings   += a[2] }
      if ($i ~ /^refusals=/)   { split($i, a, "="); refusals   += a[2] }
      if ($i ~ /^disengaged=/) { split($i, a, "="); disengaged += a[2] }
    }
  }
  END {
    printf "CONTRACT aggregate engaged=%d proofs=%d findings=%d refusals=%d disengaged=%d\n",
      engaged, proofs, findings, refusals, disengaged
  }' "$out"
