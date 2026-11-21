#!/usr/bin/env bash
# OCR a page window of the two scanned books with pdf-to-text.sh.
# This is slow; start with a small range and expand only when the gold set needs
# it.
set -euo pipefail

BOOKS_DIR="${BOOKS_DIR:-$HOME/Downloads/books}"
OUT_DIR="${OUT_DIR:-$PWD/corpora/text}"
PAGES="1-20"
DPI=300
LANG_CODE="eng"
KEEP=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --pages) PAGES="${2:?--pages needs START-END}" && shift 2 ;;
        --dpi) DPI="${2:?--dpi needs a value}" && shift 2 ;;
        --lang) LANG_CODE="${2:?--lang needs a value}" && shift 2 ;;
        --keep) KEEP=1 && shift ;;
        -h | --help)
            echo "usage: $0 [--pages START-END] [--dpi N] [--lang eng] [--keep]"
            exit 0
            ;;
        *) echo "unknown option: $1" >&2 && exit 1 ;;
    esac
done

start="${PAGES%%-*}"
end="${PAGES##*-}"
if ! [[ "$start" =~ ^[0-9]+$ && "$end" =~ ^[0-9]+$ ]] || ((start < 1 || end < start)); then
    echo "invalid page range: $PAGES" >&2
    exit 1
fi

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
mkdir -p "$OUT_DIR"

books=(
    "practice-of-dzogchen|the-practice-of-dzogchen.pdf"
    "undivided-universe|The_Undivided_universe.pdf"
)

for entry in "${books[@]}"; do
    name="${entry%%|*}"
    file="${entry#*|}"
    src="$BOOKS_DIR/$file"
    out="$OUT_DIR/$name.ocr.txt"
    [[ -f "$src" ]] || {
        echo "missing: $src" >&2
        exit 1
    }
    args=(
        --first "$start" --last "$end"
        --dpi "$DPI" --lang "$LANG_CODE"
        -o "$out"
    )
    ((KEEP)) && args+=(--keep)
    "$here/pdf-to-text.sh" "${args[@]}" "$src"
done
