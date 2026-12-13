#!/usr/bin/env bash
# Author-only: starts ../rheo-lde-web/web.sh. Not for public use.
set -euo pipefail

root=$(cd "$(dirname "$0")" && pwd)
echo "librechat.sh: author testing only; not for public use" >&2
exec "$root/../rheo-lde-web/web.sh" "$@"
