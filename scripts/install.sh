#!/usr/bin/env bash
# install.sh — put `rheo` and `rheo-read` under one prefix.
#
#   scripts/install.sh                 # release copy in ~/.local/bin
#   scripts/install.sh --prefix DIR
#   scripts/install.sh --dev           # symlink to target/release
#   scripts/install.sh --dev=debug     # symlink to target/debug
#   RHEO_PREFIX=~/bin scripts/install.sh
#
# `cargo install` copies a snapshot and names it `rheo-llm`; this script renames
# the copy to `rheo`, the only name on PATH. `--dev` skips the copy and links
# `rheo` to the build output instead, so the next `cargo build` is the install.
set -euo pipefail

root=$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
prefix=${RHEO_PREFIX:-$HOME/.local}
link=0
profile=release

while [[ $# -gt 0 ]]; do
    case $1 in
        --prefix)
            prefix=${2:?--prefix requires a directory}
            shift 2
            ;;
        --dev)
            link=1
            shift
            ;;
        --dev=*)
            link=1
            profile=${1#--dev=}
            shift
            ;;
        -h | --help)
            sed -n '2,12p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "install: unknown argument \`$1\`" >&2
            exit 2
            ;;
    esac
done

case $profile in
    debug | release) ;;
    *)
        echo "install: --dev takes debug or release, not \`$profile\`" >&2
        exit 2
        ;;
esac

bin=$prefix/bin
mkdir -p "$bin"

if ((link)); then
    build=()
    [[ $profile == release ]] && build=(--release)
    cargo build --quiet "${build[@]}" -p rheo-cli --bin rheo-llm
    cargo build --quiet "${build[@]}" -p rheo-read
    ln -sfn "$root/target/$profile/rheo-llm" "$bin/rheo"
    ln -sfn "$root/target/$profile/rheo-read" "$bin/rheo-read"
    rm -f "$bin/rheo-llm"
    echo "linked:    $bin/rheo -> $root/target/$profile/rheo-llm"
    echo "linked:    $bin/rheo-read -> $root/target/$profile/rheo-read"
else
    cargo install --path "$root/crates/rheo-cli" --bin rheo-llm --root "$prefix" --force
    cargo install --path "$root/crates/rheo-read" --root "$prefix" --force
    mv -f "$bin/rheo-llm" "$bin/rheo"
    echo "installed: $bin/rheo"
    echo "installed: $bin/rheo-read"
fi

case ":$PATH:" in
    *":$bin:"*) ;;
    *) echo "note: $bin is not on PATH" ;;
esac
if [[ -d $root/training/lexicons ]]; then
    echo "lexicons:  export RHEO_LEXICONS=$root/training/lexicons"
fi
echo "pdf:       export RHEO_PDF_SCRIPT=$root/scripts/pdf-to-text.sh"
