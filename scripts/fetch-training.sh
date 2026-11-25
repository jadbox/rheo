#!/usr/bin/env bash
# Fetch the small lexical resources used by the translator/schema stage.
# The reasoner is not trained; these are candidate senses/frames/roles.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TRAINING_DIR="${TRAINING_DIR:-$ROOT/training}"
LEX="$TRAINING_DIR/lexicons"
DRY=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --dry-run) DRY=1; shift ;;
        -h|--help)
            echo "usage: $0 [--dry-run]"
            echo "  TRAINING_DIR overrides the default $ROOT/training"
            exit 0
            ;;
        *) echo "unknown option: $1" >&2; exit 1 ;;
    esac
done

command -v curl >/dev/null || { echo "missing curl" >&2; exit 1; }
command -v tar >/dev/null || { echo "missing tar" >&2; exit 1; }
command -v python3 >/dev/null || { echo "missing python3" >&2; exit 1; }

if (( DRY == 1 )); then
    echo "would create: $LEX"
    echo "would download: WordNet 3.1"
    echo "would clone: Open English WordNet"
    echo "would download: Open English WordNet 2025 JSON"
    echo "would download: VerbNet 3.3"
    echo "manual: FrameNet, SemLink, ZIM"
    exit 0
fi

mkdir -p "$LEX"

# WordNet 3.1
if find "$LEX/wordnet-3.1" -name data.noun -print -quit 2>/dev/null | grep -q .; then
    echo "wordnet: present"
else
    echo "wordnet: downloading 3.1"
    mkdir -p "$LEX/wordnet-3.1"
    curl -fL --progress-bar \
        -o "$LEX/wn3.1.dict.tar.gz" \
        "https://wordnetcode.princeton.edu/wn3.1.dict.tar.gz"
    tar -xzf "$LEX/wn3.1.dict.tar.gz" -C "$LEX/wordnet-3.1"
    echo "wordnet: extracted"
fi

# Open English WordNet
if [[ -d "$LEX/english-wordnet/.git" ]]; then
    echo "oewn: present"
elif command -v git >/dev/null; then
    echo "oewn: cloning"
    if git clone --depth 1 \
        https://github.com/globalwordnet/english-wordnet.git \
        "$LEX/english-wordnet"; then
        echo "oewn: cloned"
    else
        echo "oewn: clone failed; continuing" >&2
    fi
else
    echo "oewn: git missing; skipped" >&2
fi

# Open English WordNet 2025 JSON: sense ids and glosses, no git checkout.
if [[ -f "$LEX/oewn-2025/entries-n.json" ]]; then
    echo "oewn-json: present"
else
    echo "oewn-json: downloading 2025"
    curl -fL --progress-bar \
        -o "$LEX/oewn-2025-json.zip" \
        "https://en-word.net/static/english-wordnet-2025-json.zip"
    mkdir -p "$LEX/oewn-2025"
    python3 -m zipfile -e "$LEX/oewn-2025-json.zip" "$LEX/oewn-2025"
    echo "oewn-json: extracted"
fi

# VerbNet 3.3
if find "$LEX/verbnet-3.3" -name '*.xml' -print -quit 2>/dev/null | grep -q .; then
    echo "verbnet: present"
else
    echo "verbnet: downloading 3.3"
    mkdir -p "$LEX/verbnet-3.3"
    curl -fL --progress-bar \
        -o "$LEX/verbnet-3.3.tar.gz" \
        "http://verbs.colorado.edu/verb-index/vn/verbnet-3.3.tar.gz"
    tar -xzf "$LEX/verbnet-3.3.tar.gz" -C "$LEX/verbnet-3.3"
    echo "verbnet: extracted"
fi

cat <<'EOF'

Manual downloads (not scripted):
- FrameNet 1.7: register at https://framenet.icsi.berkeley.edu/
  place the release under training/lexicons/framenet
- SemLink 2.0: place the mapping release under training/lexicons/semlink
- Kiwix ZIM: use scripts/fetch-zim.sh; keep it in /mnt/storage, not the repo.

Record versions, licenses, sizes, and dates in training/manifest.toml.
EOF
