#!/usr/bin/env bash
# install.sh — build `rheo` and `rheo-read`, then place them under one prefix.
#
#   scripts/install.sh                 # release binaries copied to ~/.local/bin
#   scripts/install.sh --prefix DIR
#   scripts/install.sh --dev           # symlink to target/release
#   scripts/install.sh --dev=debug     # symlink to target/debug
#   RHEO_PREFIX=~/bin scripts/install.sh
#
# A copy is a snapshot; a link tracks the build. Both modes project the same
# artifacts, so the binary and the name on PATH are the same thing.
set -euo pipefail

root=$(cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
prefix=${RHEO_PREFIX:-$HOME/.local}
copy=1
profile=release

usage() {
    cat <<'EOF'
install.sh — build rheo and rheo-read, then place them under one prefix.

  scripts/install.sh                 release copy in ~/.local/bin
  scripts/install.sh --prefix DIR
  scripts/install.sh --dev           symlink to target/release
  scripts/install.sh --dev=debug     symlink to target/debug
  RHEO_PREFIX=~/bin scripts/install.sh
EOF
}

while [[ $# -gt 0 ]]; do
    case $1 in
        --prefix)
            prefix=${2:?--prefix requires a directory}
            shift 2
            ;;
        --dev)
            copy=0
            shift
            ;;
        --dev=*)
            copy=0
            profile=${1#--dev=}
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            echo "install: unknown argument \`$1\`" >&2
            usage >&2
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

target=${CARGO_TARGET_DIR:-$root/target}
flags=()
[[ $profile == release ]] && flags+=(--release)
cargo build --locked "${flags[@]}" -p rheo-cli -p rheo-read

bin=$prefix/bin
mkdir -p "$bin"
for name in rheo rheo-read; do
    if ((copy)); then
        install -Dm755 "$target/$profile/$name" "$bin/$name"
        echo "installed: $bin/$name"
    else
        ln -sfn "$target/$profile/$name" "$bin/$name"
        echo "linked:    $bin/$name -> $target/$profile/$name"
    fi
done

"$bin/rheo" --version >/dev/null

case ":$PATH:" in
    *":$bin:"*) ;;
    *) echo "note: $bin is not on PATH" ;;
esac
if [[ -d $root/training/lexicons ]]; then
    echo "lexicons:  export RHEO_LEXICONS=$root/training/lexicons"
fi
echo "pdf:       export RHEO_PDF_SCRIPT=$root/scripts/pdf-to-text.sh"
