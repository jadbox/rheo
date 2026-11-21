#!/usr/bin/env bash
# Fetch the latest Kiwix wikipedia_en_top_nopic ZIM.
# The file is about 2.75 GB. The script prints the URL and size, checks free
# space, and requires --yes before downloading.
set -euo pipefail

ZIM_DIR="${ZIM_DIR:-/mnt/storage/opencode/rheo-llm/zim}"
BASE="https://download.kiwix.org/zim/wikipedia/"
YES=0
DRY=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --yes) YES=1; shift ;;
        --dry-run) DRY=1; shift ;;
        --dir) ZIM_DIR="${2:?--dir needs a path}"; shift 2 ;;
        -h|--help)
            echo "usage: $0 [--dry-run] [--yes] [--dir PATH]"
            exit 0
            ;;
        *) echo "unknown option: $1" >&2; exit 1 ;;
    esac
done

command -v curl >/dev/null || {
    echo "missing curl" >&2
    exit 1
}

listing="$(curl -fsSL "$BASE")"
latest="$(grep -oE 'wikipedia_en_top_nopic_[0-9-]+\.zim' <<<"$listing" | sort -u | tail -1)"
if [[ -z "$latest" ]]; then
    echo "could not find wikipedia_en_top_nopic in $BASE" >&2
    exit 1
fi

url="${BASE}${latest}"
size="$(curl -fsSIL "$url" | awk 'tolower($1)=="content-length:" { value=$2 } END { print value }' | tr -d '\r')"
if [[ -z "$size" ]]; then
    echo "could not read the size of $url" >&2
    exit 1
fi
human="$(numfmt --to=iec-i --suffix=B "$size" 2>/dev/null || echo "$size bytes")"

echo "url:  $url"
echo "size: $human"
echo "dest: $ZIM_DIR/$latest"

if (( DRY == 1 )); then
    exit 0
fi
if (( YES == 0 )); then
    echo "refusing to download without --yes (about $human)" >&2
    exit 1
fi

mkdir -p "$ZIM_DIR"
free_kb="$(df -Pk "$ZIM_DIR" | awk 'NR == 2 { print $4 }')"
need_kb=$(( (size + 1023) / 1024 ))
if (( free_kb < need_kb )); then
    echo "not enough free space in $ZIM_DIR: need ${need_kb} KiB, have ${free_kb} KiB" >&2
    exit 1
fi

curl -fL --progress-bar -o "$ZIM_DIR/$latest" "$url"

if curl -fsSL "${url}.sha256" -o "$ZIM_DIR/$latest.sha256" 2>/dev/null; then
    if ! (cd "$ZIM_DIR" && sha256sum -c "$latest.sha256"); then
        echo "checksum failed; deleting the download" >&2
        rm -f "$ZIM_DIR/$latest"
        exit 1
    fi
else
    echo "no .sha256 published; record the size and date in the manifest" >&2
fi

echo "wrote $ZIM_DIR/$latest"
