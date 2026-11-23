#!/usr/bin/env bash
# install.sh — install `rheo` and `rheo-llm`, then link `rheo` beside them.
#
#   scripts/install.sh                 # ~/.local/bin
#   scripts/install.sh --prefix /usr/local
#   RHEO_PREFIX=~/bin scripts/install.sh
#
# The binaries are installed with `cargo install`; `rheo` is a symlink to
# `rheo-llm`, so one binary and one name. The lexicons and the PDF script stay
# in the checkout and are reported as environment variables.
set -euo pipefail

root=$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
prefix=${RHEO_PREFIX:-$HOME/.local}

while [[ $# -gt 0 ]]; do
    case $1 in
        --prefix)
            prefix=${2:?--prefix requires a directory}
            shift 2
            ;;
        -h | --help)
            sed -n '2,10p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "install: unknown argument \`$1\`" >&2
            exit 2
            ;;
    esac
done

cargo install --path "$root/crates/rheo-cli" --bin rheo-llm --root "$prefix" --force
cargo install --path "$root/crates/rheo-read" --bin rheo-read --root "$prefix" --force

bin=$prefix/bin
mkdir -p "$bin"
ln -sf "$bin/rheo-llm" "$bin/rheo"

echo "installed: $bin/rheo-llm"
echo "installed: $bin/rheo-read"
echo "linked:    $bin/rheo -> $bin/rheo-llm"
case ":$PATH:" in
    *":$bin:"*) ;;
    *) echo "note: $bin is not on PATH" ;;
esac
if [[ -d $root/training/lexicons ]]; then
    echo "lexicons:  export RHEO_LEXICONS=$root/training/lexicons"
fi
echo "pdf:       export RHEO_PDF_SCRIPT=$root/scripts/pdf-to-text.sh"
