#!/usr/bin/env bash
# Link the user's derived lexicons into corpora/lexicon for the local
# `derived-lexicons` test feature. The links are git-ignored; the public repo
# stores only the hand-authored argument seed.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
src=${RHEO_LEXICON_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/rheo-llm/lexicons}
dst=$root/corpora/lexicon
mkdir -p "$dst"
shopt -s nullglob
for file in "$src"/*.lex; do
    name=$(basename "$file")
    [ "$name" = argument.lex ] && continue
    ln -sfn "$file" "$dst/$name"
done
