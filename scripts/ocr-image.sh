#!/usr/bin/env bash
# ocr-image.sh — OCR one image through the shared Tesseract path.
#
# Shared by scripts/pdf-to-text.sh (each rendered page) and rheo-host::ocr
# (HUD/frame captures). One flag table, one language check, one tool probe.
#
#   scripts/ocr-image.sh --psm 11 hud.png
#   scripts/ocr-image.sh --lang eng --psm 3 page.png

set -euo pipefail

die() {
    echo "ocr-image: $*" >&2
    exit 1
}

lang=eng
psm=3
input=""

while (($#)); do
    case "$1" in
        --lang)
            (($# >= 2)) || die "--lang needs a value"
            lang=$2
            shift 2
            ;;
        --psm)
            (($# >= 2)) || die "--psm needs a value"
            psm=$2
            shift 2
            ;;
        -h | --help)
            sed -n '2,10p' "$0"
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
            [[ -z $input ]] || die "only one image is supported"
            input=$1
            shift
            ;;
    esac
done
if (($#)); then
    [[ -z $input ]] || die "only one image is supported"
    input=$1
fi
[[ -n $input ]] || die "an image path is required"
[[ -f $input ]] || die "not a file: $input"
[[ $psm =~ ^[0-9]+$ ]] || die "--psm must be a number"
command -v tesseract >/dev/null ||
    die "tesseract is missing: sudo pacman -S tesseract tesseract-data-eng"
tesseract --list-langs 2>/dev/null | grep -qx "$lang" ||
    die "tesseract language '$lang' is missing (tesseract-data-$lang)"
exec tesseract "$input" stdout -l "$lang" --psm "$psm" \
    -c preserve_interword_spaces=1
