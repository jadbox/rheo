#!/usr/bin/env bash
# A small LDE demo: a text's own definitions, contrasts, passages, and refusals.
# Every answer is a cited assembly or a named refusal; no sentence is generated.
set -uo pipefail
if [ "$#" -lt 1 ]; then
  echo "usage: lde-demo.sh <text> [question ...]" >&2
  exit 2
fi
text="$1"
shift
bin="${RHEO_BIN:-./target/debug/rheo-discourse}"
if [ "$#" -eq 0 ]; then
  set -- \
    "What is the implicate order?" \
    "How does the implicate order differ from the explicate order?" \
    "What does the text say about the holomovement?" \
    "What is the holographic brain?"
fi
for question in "$@"; do
  printf '\nQ: %s\n' "$question"
  "$bin" "$text" "$question" || true
done
