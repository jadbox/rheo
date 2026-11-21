#!/usr/bin/env bash
# OCR a page range of the two scanned books with pdftoppm + tesseract.
# This is slow; start with a small range and expand only when the gold set needs
# it.
set -euo pipefail

BOOKS_DIR="${BOOKS_DIR:-$HOME/Downloads/books}"
OUT_DIR="${OUT_DIR:-$PWD/corpora/text}"
WORK_DIR="${WORK_DIR:-$PWD/corpora/tmp/ocr}"
PAGES="1-20"
DPI=300
LANG_CODE="eng"
KEEP=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --pages) PAGES="${2:?--pages needs START-END}"; shift 2 ;;
        --dpi) DPI="${2:?--dpi needs a value}"; shift 2 ;;
        --lang) LANG_CODE="${2:?--lang needs a value}"; shift 2 ;;
        --keep) KEEP=1; shift ;;
        -h|--help)
            echo "usage: $0 [--pages START-END] [--dpi N] [--lang eng] [--keep]"
            exit 0
            ;;
        *) echo "unknown option: $1" >&2; exit 1 ;;
    esac
done

start="${PAGES%%-*}"
end="${PAGES##*-}"
if ! [[ "$start" =~ ^[0-9]+$ && "$end" =~ ^[0-9]+$ ]] || (( start < 1 || end < start )); then
    echo "invalid page range: $PAGES" >&2
    exit 1
fi

command -v pdftoppm >/dev/null || {
    echo "missing pdftoppm; install poppler" >&2
    exit 1
}
command -v tesseract >/dev/null || {
    echo "missing tesseract; install tesseract" >&2
    exit 1
}

mkdir -p "$OUT_DIR" "$WORK_DIR"

books=(
    "practice-of-dzogchen|the-practice-of-dzogchen.pdf"
    "undivided-universe|The_Undivided_universe.pdf"
)

for entry in "${books[@]}"; do
    name="${entry%%|*}"
    file="${entry#*|}"
    src="$BOOKS_DIR/$file"
    out="$OUT_DIR/$name.ocr.txt"
    work="$WORK_DIR/$name"
    if [[ ! -f "$src" ]]; then
        echo "missing: $src" >&2
        exit 1
    fi
    rm -rf "$work"
    mkdir -p "$work"
    echo "OCR $file pages $start-$end at ${DPI} dpi -> $out"
    pdftoppm -f "$start" -l "$end" -r "$DPI" -gray -png "$src" "$work/page"
    : >"$out"
    while IFS= read -r page; do
        printf '\n\n===== %s =====\n\n' "$(basename "$page")" >>"$out"
        tesseract "$page" stdout -l "$LANG_CODE" 2>/dev/null >>"$out"
    done < <(find "$work" -maxdepth 1 -name 'page-*.png' | sort)
    echo "wrote $out ($(wc -c <"$out") bytes)"
    if (( KEEP == 0 )); then
        rm -rf "$work"
    else
        echo "kept page images in $work"
    fi
done
