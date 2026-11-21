#!/usr/bin/env bash
# Report the local corpora and the tools needed to prepare them.
set -euo pipefail

BOOKS_DIR="${BOOKS_DIR:-$HOME/Downloads/books}"

echo "tools:"
for tool in pdftotext pdfinfo pdftoppm tesseract zimdump zimsearch sha256sum numfmt; do
    if command -v "$tool" >/dev/null 2>&1; then
        echo "  $tool: $(command -v "$tool")"
    else
        echo "  $tool: missing"
    fi
done

echo
echo "books in $BOOKS_DIR:"
books=(
    "the-practice-of-dzogchen.pdf"
    "The_Undivided_universe.pdf"
    "Oreilly.HTML5.Pocket.Reference.5th.Edition[A4].pdf"
)
for file in "${books[@]}"; do
    src="$BOOKS_DIR/$file"
    if [[ -f "$src" ]]; then
        echo "  ok   $file ($(stat -c%s "$src") bytes)"
    else
        echo "  miss $file"
    fi
done

echo
echo "local corpora:"
for dir in corpora/text corpora/zim corpora/tmp; do
    if [[ -d "$dir" ]]; then
        du -sh "$dir"
    else
        echo "  $dir: absent"
    fi
done

if [[ -f corpora/manifest.toml ]]; then
    echo
    echo "manifest: corpora/manifest.toml"
else
    echo
    echo "manifest: absent (copy corpora/manifest.example.toml)"
fi
