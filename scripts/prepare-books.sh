#!/usr/bin/env bash
# Extract plain text from the three local books.
# The first two are image scans; the script reports empty extraction and points
# at pdf-to-text.sh.
set -euo pipefail

BOOKS_DIR="${BOOKS_DIR:-$HOME/Downloads/books}"
OUT_DIR="${OUT_DIR:-$PWD/corpora/text}"

command -v pdftotext >/dev/null || {
    echo "missing pdftotext; install poppler" >&2
    exit 1
}

mkdir -p "$OUT_DIR"

books=(
    "html5-pocket-reference|Oreilly.HTML5.Pocket.Reference.5th.Edition[A4].pdf"
    "practice-of-dzogchen|the-practice-of-dzogchen.pdf"
    "undivided-universe|The_Undivided_universe.pdf"
)

for entry in "${books[@]}"; do
    name="${entry%%|*}"
    file="${entry#*|}"
    src="$BOOKS_DIR/$file"
    out="$OUT_DIR/$name.txt"
    if [[ ! -f "$src" ]]; then
        echo "missing: $src" >&2
        exit 1
    fi
    pdftotext -layout "$src" "$out"
    bytes="$(wc -c <"$out")"
    if (( bytes < 1000 )); then
        echo "WARN: $out is $bytes bytes; likely an image scan." >&2
        echo "      run scripts/pdf-to-text.sh \"$src\"" >&2
    else
        echo "wrote $out ($bytes bytes)"
    fi
done
