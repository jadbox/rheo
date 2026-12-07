#!/usr/bin/env bash
# pdf-to-text.sh — convert a PDF to page-marked plain text.
#
# A PDF with a text layer is extracted with pdftotext. An image-only scan is
# rendered at 300 DPI and OCR'd with Tesseract 5. EasyOCR is an optional GPU
# engine. PaddleOCR-VL-1.6 is the documented layout fallback; it is not wired in
# here because this book's clean print does not need it.
#
# Pages are separated by a form feed and a marker line:
#
#   \f=== page 30 ===
#
# Examples:
#   scripts/pdf-to-text.sh book.pdf
#   scripts/pdf-to-text.sh --first 30 --last 31 --keep book.pdf
#   scripts/pdf-to-text.sh --force-ocr --dpi 400 book.pdf
#   scripts/pdf-to-text.sh --engine easyocr --lang en book.pdf
#
# Arch/CachyOS dependencies:
#   sudo pacman -S --needed poppler tesseract tesseract-data-eng
# EasyOCR is optional:
#   pip install easyocr   # CUDA PyTorch recommended for GPU use

set -euo pipefail

usage() {
    cat <<'EOF'
usage: pdf-to-text.sh [options] INPUT.pdf

options:
  -o, --output FILE   Output text (default: INPUT.txt)
      --engine NAME   auto | text | tesseract | easyocr (default: auto)
      --plain         use the plain pdftotext page text instead of the
                      column-aware bbox extraction (default for text)
      --layout        emit layout lines (left/top/width/height/font) from the
                      text layer; used for document regions, not prose
      --first N       First PDF page, 1-based (default: 1)
      --last N        Last PDF page, 1-based (default: last page)
      --dpi N         Render resolution for OCR (default: 300)
      --lang LANG     OCR language (default: eng)
      --psm N         Tesseract page segmentation mode (default: 3)
      --force-ocr     Ignore an existing text layer
      --keep          Keep rendered page images and per-page text
      --work-dir DIR  Work directory (default: a temporary disk directory)
  -h, --help          Show this help

notes:
  * auto uses the text layer when it has text, otherwise Tesseract.
  * The text layer is extracted column-aware by default: pdftotext -bbox word
    coordinates are split at each page's column gutter (left column fully,
    then right; running heads stay at the top). Pages whose coordinates are
    sparse fall back to the plain page text. --plain forces the old plain
    extraction. The column extractor is pdf_columns.py beside this script;
    keep the two files together.
  * Tesseract at 300 DPI with psm 3 reads clean two-column book pages in
    column order; inspect a sample before a full-book run.
  * --layout needs a PDF text layer; it preserves each line's x/y and font
    metrics so a document region can be detected from layout, not guesswork.
  * EasyOCR returns detection-order text and usually needs more cleanup.
  * For layout-heavy scans, PaddleOCR-VL-1.6 is the measured fallback.
EOF
}

die() {
    echo "pdf-to-text: $*" >&2
    exit 1
}

input=""
output=""
engine=auto
first=1
last=""
dpi=300
lang=eng
psm=3
force_ocr=0
keep=0
layout=0
plain=0
work_dir=""

while (($#)); do
    case "$1" in
        -o | --output)
            (($# >= 2)) || die "$1 needs a value"
            output=$2
            shift 2
            ;;
        --engine)
            (($# >= 2)) || die "$1 needs a value"
            engine=$2
            shift 2
            ;;
        --first)
            (($# >= 2)) || die "$1 needs a value"
            first=$2
            shift 2
            ;;
        --last)
            (($# >= 2)) || die "$1 needs a value"
            last=$2
            shift 2
            ;;
        --dpi)
            (($# >= 2)) || die "$1 needs a value"
            dpi=$2
            shift 2
            ;;
        --lang)
            (($# >= 2)) || die "$1 needs a value"
            lang=$2
            shift 2
            ;;
        --psm)
            (($# >= 2)) || die "$1 needs a value"
            psm=$2
            shift 2
            ;;
        --work-dir)
            (($# >= 2)) || die "$1 needs a value"
            work_dir=$2
            shift 2
            ;;
        --force-ocr)
            force_ocr=1
            shift
            ;;
        --layout)
            layout=1
            shift
            ;;
        --plain)
            plain=1
            shift
            ;;
        --keep)
            keep=1
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        --)
            shift
            break
            ;;
        -*)
            die "unknown option: $1 (try --help)"
            ;;
        *)
            [[ -z $input ]] || die "only one input PDF is supported"
            input=$1
            shift
            ;;
    esac
done
if (($#)); then
    [[ -z $input ]] || die "only one input PDF is supported"
    input=$1
fi
[[ -n $input ]] || {
    usage >&2
    exit 2
}
[[ -f $input ]] || die "not a file: $input"
case "$engine" in
    auto | text | tesseract | easyocr) ;;
    *) die "unknown engine: $engine" ;;
esac
[[ $first =~ ^[1-9][0-9]*$ ]] || die "--first must be a positive page number"
[[ -z $last || $last =~ ^[1-9][0-9]*$ ]] || die "--last must be a positive page number"
[[ $dpi =~ ^[1-9][0-9]*$ ]] || die "--dpi must be a positive integer"
[[ $psm =~ ^[0-9]+$ ]] || die "--psm must be a number"

command -v pdfinfo >/dev/null || die "pdfinfo is missing: sudo pacman -S poppler"
pages=$(pdfinfo "$input" | awk '/^Pages:/ { print $2; exit }')
[[ $pages =~ ^[0-9]+$ ]] || die "could not read the page count"
[[ -n $last ]] || last=$pages
((first >= 1 && first <= pages)) ||
    die "--first $first is outside 1..$pages"
((last >= first && last <= pages)) ||
    die "--last $last is outside $first..$pages"

# Progress is one throttled updating line on a terminal, never per-page spam.
# The host sets RHEO_PDF_PROGRESS=1 only when its own stderr is a TTY; because
# it pipes the child's stderr to forward the `\r` bytes, it attests that with
# RHEO_PDF_PROGRESS_HOST_TTY. A direct invocation still needs a real stderr TTY.
progress=0
if [[ ${RHEO_PDF_PROGRESS:-0} == 1 ]]; then
    if [[ -t 2 || ${RHEO_PDF_PROGRESS_HOST_TTY:-0} == 1 ]]; then
        progress=1
    fi
fi
progress_every=${RHEO_PDF_PROGRESS_EVERY:-10}
[[ $progress_every =~ ^[1-9][0-9]*$ ]] || progress_every=10
total=$((last - first + 1))

if [[ -z $output ]]; then
    output=${input%.[Pp][Dd][Ff]}.txt
fi
[[ $output != "$input" ]] || die "output would overwrite the input"

# Prefer a persistent disk work area over tmpfs: a 300 DPI book scan is large.
if [[ -n $work_dir ]]; then
    mkdir -p "$work_dir"
    work=$work_dir
    cleanup=0
else
    if [[ -d /mnt/storage/opencode && -w /mnt/storage/opencode ]]; then
        work=$(mktemp -d /mnt/storage/opencode/pdf-to-text.XXXXXX)
    else
        work=$(mktemp -d "${TMPDIR:-/tmp}/pdf-to-text.XXXXXX")
    fi
    cleanup=1
fi
((keep)) && cleanup=0
if ((cleanup)); then
    trap 'rm -rf "$work"' EXIT
fi

has_text=0
if command -v pdftotext >/dev/null; then
    probe_mid=$(((first + last) / 2))
    for page in "$first" "$probe_mid" "$last"; do
        chars=$(pdftotext -f "$page" -l "$page" "$input" - 2>/dev/null |
            tr -d '[:space:]' | wc -c)
        layout_chars=$(pdftotext -layout -f "$page" -l "$page" "$input" - 2>/dev/null |
            tr -d '[:space:]' | wc -c)
        if ((chars > 200 || layout_chars > 200)); then
            has_text=1
            break
        fi
    done
fi

if [[ $engine == auto ]]; then
    if ((has_text && !force_ocr)); then
        engine=text
    else
        engine=tesseract
    fi
elif ((force_ocr)) && [[ $engine == text ]]; then
    die "--force-ocr conflicts with --engine text"
fi
if [[ $engine == text ]] && ((!has_text)); then
    die "no text layer on pages $first..$last; use --engine tesseract"
fi
if ((layout)); then
    ((force_ocr)) && die "--layout conflicts with --force-ocr"
    ((plain)) && die "--plain conflicts with --layout"
    [[ $engine == text ]] || die "--layout requires a PDF text layer (--engine text)"
    command -v pdftohtml >/dev/null || die "pdftohtml is missing: sudo pacman -S poppler"
    command -v python3 >/dev/null || die "python3 is required for --layout"
fi
if ((plain)) && [[ $engine != text ]]; then
    die "--plain requires a PDF text layer (--engine text)"
fi

started=$SECONDS
case "$engine" in
    text)
        if ((layout)); then
            ((progress)) && printf '\rextracting layout pages %d..%d' "$first" "$last" >&2
            pdftohtml -xml -stdout -i -f "$first" -l "$last" "$input" >"$work/layout.xml" 2>/dev/null
            if ! grep -q '<text ' "$work/layout.xml"; then
                die "--layout found no positioned text: pdftohtml emitted no text elements although the PDF has a text layer (scanned image with an embedded OCR layer). Drop --layout for the column-aware text extraction."
            fi
            cat >"$work/layout.py" <<'PY'
import html
import re
import sys

page = 0
with open(sys.argv[1], encoding="utf-8", errors="replace") as source:
    for raw in source:
        line = raw.strip()
        if line.startswith("<page "):
            match = re.search(r'number="(\d+)"', line)
            if match:
                page = int(match.group(1))
                print(("\f" if page > 1 else "") + f"=== page {page} ===")
            continue
        if not line.startswith("<text "):
            continue
        match = re.search(r'<text ([^>]*)>(.*?)</text>', line)
        if not match:
            continue
        attrs, body = match.groups()

        def attr(name):
            found = re.search(name + r'="([^"]*)"', attrs)
            return found.group(1) if found else "0"

        text = html.unescape(re.sub(r"<[^>]+>", "", body)).strip()
        if not text:
            continue
        print(
            f'=== line left={attr("left")} top={attr("top")} '
            f'width={attr("width")} height={attr("height")} font={attr("font")} ==='
        )
        print(text)
PY
            python3 "$work/layout.py" "$work/layout.xml" >"$output"
            ((progress)) && printf '\rextracting layout pages %d..%d\n' "$first" "$last" >&2
        elif ((plain)); then
            command -v pdftotext >/dev/null || die "pdftotext is missing: sudo pacman -S poppler"
            pdftotext -f "$first" -l "$last" "$input" - |
                awk -v first="$first" -v total="$total" -v progress="$progress" \
                    -v every="$progress_every" 'BEGIN { RS = "\f" } {
                    printf "%s=== page %d ===\n%s\n",
                        (NR == 1 ? "" : "\f"), NR + first - 1, $0
                    if (progress && NR <= total && (NR % every == 0 || NR == total)) {
                        printf "\rextracting page %d/%d", NR, total > "/dev/stderr"
                    }
                } END {
                    if (progress) {
                        printf "\rextracting page %d/%d\n", total, total > "/dev/stderr"
                    }
                }' >"$output"
        else
            # Column-aware extraction: pdftotext -bbox word coordinates,
            # split at each page's column gutter. Pages with sparse
            # coordinates fall back to the plain page text.
            command -v pdftotext >/dev/null || die "pdftotext is missing: sudo pacman -S poppler"
            command -v python3 >/dev/null || die "python3 is required for column-aware extraction (or use --plain)"
            ((progress)) && printf '\rextracting pages %d..%d (columns)' "$first" "$last" >&2
            pdftotext -bbox -f "$first" -l "$last" "$input" "$work/bbox.html"
            pdftotext -f "$first" -l "$last" "$input" "$work/plain.txt"
            # The extractor lives beside this script (pdf_columns.py) so it
            # is unit-testable on canned coordinates; a copied script without
            # its sibling refuses by name (--plain remains the escape hatch).
            script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
            columns_py="$script_dir/pdf_columns.py"
            [[ -f $columns_py ]] || die "pdf_columns.py is missing beside pdf-to-text.sh (expected $columns_py); restore it or use --plain"
            python3 "$columns_py" "$work/bbox.html" "$work/plain.txt" "$first" >"$output"
            ((progress)) && printf '\rextracting pages %d..%d (columns)\n' "$first" "$last" >&2
        fi
        ;;
    tesseract | easyocr)
        command -v pdftoppm >/dev/null || die "pdftoppm is missing: sudo pacman -S poppler"
        if [[ $engine == tesseract ]]; then
            command -v tesseract >/dev/null ||
                die "tesseract is missing: sudo pacman -S tesseract tesseract-data-eng"
            tesseract --list-langs 2>/dev/null | grep -qx "$lang" ||
                die "tesseract language '$lang' is missing (tesseract-data-$lang)"
        else
            command -v python3 >/dev/null || die "python3 is required for EasyOCR"
            python3 -c 'import easyocr' 2>/dev/null ||
                die "easyocr is not installed: pip install easyocr"
        fi
        if ((progress)); then
            printf '\rrendering pages %d..%d at %d DPI' "$first" "$last" "$dpi" >&2
        fi
        pdftoppm -f "$first" -l "$last" -r "$dpi" -gray -png "$input" "$work/page"
        shopt -s nullglob
        images=("$work"/page-*.png)
        shopt -u nullglob
        ((${#images[@]})) || die "pdftoppm produced no pages"
        if [[ $engine == tesseract ]]; then
            : >"$output"
            total=${#images[@]}
            done_pages=0
            for img in "${images[@]}"; do
                name=${img##*/}
                name=${name%.png}
                number=${name##*-}
                number=$((10#$number))
                page_txt=$work/page-$number.txt
                done_pages=$((done_pages + 1))
                if ((progress)) &&
                    ((done_pages % progress_every == 0 || done_pages == total)); then
                    printf '\rextracting page %d/%d' "$done_pages" "$total" >&2
                fi
                if ! tesseract "$img" "${page_txt%.txt}" -l "$lang" --psm "$psm" \
                    -c preserve_interword_spaces=1 2>"$work/tesseract.err"; then
                    cat "$work/tesseract.err" >&2
                    die "tesseract failed on page $number"
                fi
                ((number == first)) || printf '\f' >>"$output"
                printf '=== page %d ===\n' "$number" >>"$output"
                cat "$page_txt" >>"$output"
            done
        else
            python3 - "$lang" "${images[@]}" >"$output" <<'PY'
import os
import sys

try:
    import easyocr
except ImportError:
    sys.exit("easyocr is not installed: pip install easyocr")

try:
    import torch
    gpu = torch.cuda.is_available()
except ImportError:
    gpu = False

aliases = {
    "eng": "en", "chi_sim": "ch_sim", "chi_tra": "ch_tra",
    "fra": "fr", "deu": "de", "spa": "es", "ita": "it",
    "jpn": "ja", "kor": "ko", "rus": "ru", "por": "pt",
}
lang = aliases.get(sys.argv[1], sys.argv[1])
reader = easyocr.Reader([lang], gpu=gpu)
if os.environ.get("RHEO_PDF_PROGRESS") == "1":
    print(f"easyocr: {lang}, gpu={gpu}", file=sys.stderr)
for index, path in enumerate(sys.argv[2:]):
    page = int(path.rsplit("-", 1)[1].split(".")[0])
    prefix = "" if index == 0 else "\f"
    print(f"{prefix}=== page {page} ===")
    for line in reader.readtext(path, detail=0, paragraph=True):
        print(line)
PY
        fi
        if ((progress)); then
            printf '\rextracting page %d/%d\n' "$total" "$total" >&2
        fi
        ;;
esac

# A scan that yields whitespace is a failed extraction, not an empty document.
if ! awk '{
        sub(/=== page [0-9]+ ===/, "")
        if ($0 ~ /[[:alnum:]]/) { found = 1; exit }
    } END { exit(found ? 0 : 1) }' "$output"; then
    die "no text extracted: pages $first..$last produced whitespace only"
fi

elapsed=$((SECONDS - started))
bytes=$(wc -c <"$output")
printf 'engine=%s pages=%d..%d dpi=%d output=%s bytes=%d elapsed=%ds\n' \
    "$engine" "$first" "$last" "$dpi" "$output" "$bytes" "$elapsed"
if ((keep)); then
    printf 'work=%s\n' "$work"
fi
