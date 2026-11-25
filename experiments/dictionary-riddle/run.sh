#!/usr/bin/env bash
# Run the dictionary-to-plan riddle experiment.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
RHEO="${RHEO:-./target/debug/rheo-llm}"
[[ -x "$RHEO" ]] || { echo "missing $RHEO; run cargo build -p rheo-cli" >&2; exit 1; }

EXP=experiments/dictionary-riddle
python3 "$EXP/compile.py" --out "$EXP/catalog.rhl"

echo "== main"
"$RHEO" plan "$EXP/catalog.rhl" --goal washed_goal | tee /tmp/opencode/rheo-riddle-plan.txt
grep -q "1. drive to the car wash" /tmp/opencode/rheo-riddle-plan.txt
! grep -q "1. walk to the car wash" /tmp/opencode/rheo-riddle-plan.txt

for control in no-drive no-vehicle; do
    echo "== $control"
    python3 "$EXP/compile.py" --control "$control" --out "/tmp/opencode/rheo-$control.rhl" >/dev/null 2>&1
    if "$RHEO" plan "/tmp/opencode/rheo-$control.rhl" --goal washed_goal >/tmp/opencode/rheo-$control.out 2>&1; then
        echo "control $control unexpectedly planned" >&2
        exit 1
    fi
done

echo "riddle: drive (dictionary facts load-bearing)"
