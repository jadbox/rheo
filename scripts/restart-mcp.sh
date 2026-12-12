#!/usr/bin/env bash
# Rebuild (optional), restart the HTTP service, and reconnect the OpenCode
# `rheo` MCP server to the current binary.
#
# Usage: scripts/restart-mcp.sh [--build]
#
# Env overrides:
#   RHEO_BIN          binary to run (default: target/debug/rheo)
#   RHEO_MCP_NAME     OpenCode MCP server name (default: rheo)
#   RHEO_SKIP_SERVE   set 1 to leave `rheo serve` alone
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${RHEO_BIN:-$ROOT/target/debug/rheo}"
NAME="${RHEO_MCP_NAME:-rheo}"
BUILD=0
for arg in "$@"; do
    case "$arg" in
        --build) BUILD=1 ;;
        -h|--help)
            sed -n '2,10p' "$0"
            exit 0
            ;;
        *)
            echo "unknown option: $arg" >&2
            exit 2
            ;;
    esac
done

cd "$ROOT"
if ((BUILD)); then
    PROFILE=()
    [[ "$BIN" == */release/* ]] && PROFILE=(--release)
    cargo build -p rheo-cli "${PROFILE[@]}"
fi
if [[ ! -x "$BIN" ]]; then
    echo "missing $BIN; run: cargo build -p rheo-cli" >&2
    exit 1
fi
BIN="$(readlink -f "$BIN")"

# Stop every running MCP child for this binary. OpenCode owns the stdio pipes,
# so a killed child is replaced by `connect` below, not by a manual spawn.
mapfile -t PIDS < <(ps -eo pid=,args= | awk -v bin="$BIN" 'index($0, bin) && / mcp serve$/ {print $1}')
if ((${#PIDS[@]})); then
    echo "stopping ${#PIDS[@]} rheo mcp server(s): ${PIDS[*]}"
    kill -TERM "${PIDS[@]}" 2>/dev/null || true
    for _ in {1..20}; do
        alive=0
        for pid in "${PIDS[@]}"; do
            kill -0 "$pid" 2>/dev/null && alive=1
        done
        ((alive)) || break
        sleep 0.1
    done
    for pid in "${PIDS[@]}"; do
        kill -KILL "$pid" 2>/dev/null || true
    done
else
    echo "no running rheo mcp server for $BIN"
fi

# Reconnect through OpenCode, so the service owns the new pipes.
if command -v opencode >/dev/null 2>&1; then
    reconnected=0
    for _ in 1 2 3 4 5; do
        if opencode api post "/api/experimental/mcp/$NAME/connect" >/dev/null 2>&1; then
            reconnected=1
            break
        fi
        sleep 1
    done
    if ((reconnected)); then
        echo "reconnected OpenCode MCP: $NAME"
    else
        echo "could not reconnect $NAME; restart the OpenCode session" >&2
    fi
else
    echo "opencode not found; a new session will spawn the MCP" >&2
fi

# The HTTP service is separate; restart it only when it was running.
if [[ "${RHEO_SKIP_SERVE:-0}" != "1" ]] && "$BIN" serve status 2>/dev/null | grep -q 'running'; then
    "$BIN" serve restart >/dev/null
    echo "restarted $("$BIN" serve status | head -1)"
fi

echo "binary: $BIN ($(stat -c %y "$BIN" 2>/dev/null | cut -d. -f1))"
if command -v opencode >/dev/null 2>&1; then
    opencode api get /api/mcp 2>/dev/null | python3 -c '
import json, sys
try:
    data = json.load(sys.stdin)
except Exception:
    raise SystemExit(0)
name = sys.argv[1]
for row in data.get("data", []):
    if row.get("name") == name:
        status = row.get("status", {}).get("status", "unknown")
        print(f"{name}: {status}")
' "$NAME" || true
fi
