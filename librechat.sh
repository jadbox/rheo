#!/usr/bin/env bash
# Author-only: starts the private web stack. Not for public use.
set -euo pipefail

root=$(cd "$(dirname "$0")" && pwd)
web=${RHEO_WEB_DIR:-$root/../rheo-lde-web}
if [ ! -x "$web/web.sh" ]; then
    echo "librechat.sh: author-only; $web/web.sh not found" >&2
    echo "Install the private web stack at ../rheo-lde-web or set RHEO_WEB_DIR." >&2
    exit 2
fi
echo "librechat.sh: author testing only; not for public use" >&2
exec "$web/web.sh" "$@"
