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
    extraction.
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
            cat >"$work/columns.py" <<'PYEOF'
import bisect
import html as H
import re
import sys

WORD = re.compile(
    r'<word xMin="([\d.]+)" yMin="([\d.]+)" xMax="([\d.]+)" yMax="([\d.]+)">([^<]*)</word>'
)
PAGE = re.compile(r'<page width="([\d.]+)" height="([\d.]+)"')


def median_height(words):
    heights = sorted(w[3] - w[1] for w in words if w[3] > w[1])
    return heights[len(heights) // 2] if heights else 1.0


def cluster_lines(words, tol):
    """Group words into lines by yMin proximity to the line's first (lowest)
    word. Returns (y, [words]) pairs in y order; words sort by x later."""
    if not words:
        return []
    ordered = sorted(words, key=lambda w: (w[1], w[0]))
    lines = []
    cur = [ordered[0]]
    cur_y = ordered[0][1]
    for w in ordered[1:]:
        if w[1] - cur_y <= tol:
            cur.append(w)
        else:
            lines.append((cur_y, cur))
            cur = [w]
            cur_y = w[1]
    lines.append((cur_y, cur))
    return lines


def render(words, tol):
    return [
        (y, " ".join(w[4] for w in sorted(line, key=lambda w: w[0])))
        for y, line in cluster_lines(words, tol)
    ]


def find_boundary(words, width):
    """Return (boundary, gutter_lo, gutter_hi) for a two-column split, or None.

    Among boundaries both sides of which hold a substantial share of the
    page's words, prefer the widest free band (no word edges inside) with
    near-zero crossings. Single-column and table pages keep y order.
    """
    n = len(words)
    if n < 40 or width <= 0:
        return None
    lo_x = int(width * 0.15)
    hi_x = int(width * 0.85)
    if hi_x - lo_x < 10:
        return None
    size = int(width) + 2
    diff = [0] * (size + 1)
    ends = sorted(w[2] for w in words)
    starts = sorted(w[0] for w in words)
    for w in words:
        a = max(int(w[0]) + 1, 0)
        b = min(int(w[2]), size - 1)
        if a <= b:
            diff[a] += 1
            if b + 1 <= size:
                diff[b + 1] -= 1
    max_cross = max(2, 0.01 * n)
    best = None  # (-band_width, crossings, band_lo, band_hi)
    cross = 0
    for x in range(size):
        cross += diff[x]
        if x < lo_x or x > hi_x or cross > max_cross:
            continue
        left = bisect.bisect_right(ends, x)
        right = n - bisect.bisect_left(starts, x) - cross
        if left < 0.2 * n or right < 0.2 * n:
            continue
        band_lo = ends[left - 1] if left else 0.0
        si = bisect.bisect_left(starts, x)
        band_hi = starts[si] if si < n else width
        key = (-(band_hi - band_lo), cross, band_lo, band_hi)
        if best is None or key < best:
            best = key
    if best is None:
        return None
    neg_band, _cross, band_lo, band_hi = best
    if -neg_band < 0.02 * width:
        return None
    return (band_lo + band_hi) / 2, band_lo, band_hi


def page_lines(words, width):
    med = median_height(words)
    line_tol = 0.6 * med
    found = find_boundary(words, width)
    if found is None:
        return [t for _, t in render(words, line_tol)]
    boundary, band_lo, band_hi = found
    near = 0.06 * width

    def side(w):
        return 0 if (w[0] + w[2]) / 2 < boundary else 1

    # Full-width band clusters: whole-page y-clusters (loose tolerance, so a
    # running head's staggered words still cluster) holding words on both
    # sides plus a word at the gutter. Paired body lines share a y but
    # never reach the gutter.
    band_ids = set()
    band_lines = []
    for y, cluster in cluster_lines(words, 1.2 * med):
        if len({side(w) for w in cluster}) != 2:
            continue
        at_gutter = any(
            (w[0] < band_hi and w[2] > band_lo and abs((w[0] + w[2]) / 2 - boundary) <= near)
            or w[0] < boundary < w[2]
            for w in cluster
        )
        if not at_gutter:
            continue
        for w in cluster:
            band_ids.add(id(w))
        band_lines.append((y, " ".join(w[4] for w in sorted(cluster, key=lambda w: w[0]))))
    rest = [w for w in words if id(w) not in band_ids]
    left = render([w for w in rest if side(w) == 0], line_tol)
    right = render([w for w in rest if side(w) == 1], line_tol)
    ys = [w[1] for w in rest]
    top = min(ys) if ys else 0.0
    bottom = max(ys) if ys else 0.0
    head = [t for y, t in band_lines if y <= top]
    tail = [t for y, t in band_lines if y >= bottom]
    mid = [(y, t) for y, t in band_lines if top < y < bottom]
    merged = list(left)
    for y, t in mid:
        idx = next((i for i, (ly, _) in enumerate(merged) if ly > y), len(merged))
        merged.insert(idx, (y, t))
    return head + [t for _, t in merged] + [t for _, t in right] + tail


def main():
    bbox_path, plain_path, first = sys.argv[1], sys.argv[2], int(sys.argv[3])
    with open(plain_path, encoding="utf-8", errors="replace") as f:
        plain_pages = f.read().split("\f")
    with open(bbox_path, encoding="utf-8", errors="replace") as f:
        bbox = f.read()
    pages = []
    current = None
    for line in bbox.splitlines():
        m = PAGE.search(line)
        if m:
            if current is not None:
                pages.append(current)
            current = [float(m.group(1)), []]
            continue
        if current is None:
            continue
        for a, b, c, d, t in WORD.findall(line):
            text = H.unescape(t).strip()
            if text:
                current[1].append((float(a), float(b), float(c), float(d), text))
    if current is not None:
        pages.append(current)
    out = []
    for i, (width, words) in enumerate(pages):
        page_no = first + i
        plain = plain_pages[i] if i < len(plain_pages) else ""
        plain_chars = len(re.sub(r"\s", "", plain))
        word_chars = sum(len(w[4]) for w in words)
        prefix = "\f" if i > 0 else ""
        out.append(f"{prefix}=== page {page_no} ===")
        if words and word_chars >= 0.8 * max(plain_chars, 1):
            out.extend(page_lines(words, width))
        else:
            out.append(plain.strip("\n"))
    sys.stdout.write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
PYEOF
            python3 "$work/columns.py" "$work/bbox.html" "$work/plain.txt" "$first" >"$output"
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
