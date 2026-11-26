#!/usr/bin/env bash
# Start the rheo web stack (rheo-serve + LibreChat) and (re)start its Cloudflare tunnel.
set -euo pipefail

root=$(cd "$(dirname "$0")" && pwd)

"$root/web/scripts/up.sh"

systemctl --user restart cloudflared-rheo.service
systemctl --user is-active --quiet cloudflared-rheo.service
echo "web: cloudflared-rheo.service active — https://rheo.jonathandunlap.com"
