#!/usr/bin/env bash
# Rebuild (optional), restart the HTTP service, and reconnect the OpenCode
# `rheo` MCP server to the current binary.
#
# Usage: scripts/restart-mcp.sh [--build]
#
# Env overrides:
#   RHEO_BIN          binary to run (default: target/debug/rheo)
#   RHEO_MCP_NAME     OpenCode MCP server name (default: rheo)
#   RHEO_MCP_DIRS     extra directory-scoped connections (space-separated)
#   RHEO_MCP_DRAIN_TIMEOUT_SECS
#                     wait for in-flight MCP requests before SIGKILL (default 120)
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
    cargo build -p rheo-cli -p rheo-read-plugins "${PROFILE[@]}"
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
    DRAIN_TIMEOUT="${RHEO_MCP_DRAIN_TIMEOUT_SECS:-120}"
    DRAIN_TENTHS=$((DRAIN_TIMEOUT * 10))
    drained=1
    for ((i = 0; i < DRAIN_TENTHS; i++)); do
        alive=0
        for pid in "${PIDS[@]}"; do
            kill -0 "$pid" 2>/dev/null && alive=1
        done
        if ((!alive)); then
            drained=0
            break
        fi
        sleep 0.1
    done
    if ((drained)); then
        echo "warning: MCP drain timeout after ${DRAIN_TIMEOUT}s; killing ${PIDS[*]}" >&2
        for pid in "${PIDS[@]}"; do
            kill -KILL "$pid" 2>/dev/null || true
        done
    fi
else
    echo "no running rheo mcp server for $BIN"
fi

# Reconnect through OpenCode, so the service owns the new pipes. A connection
# is scoped by the requesting directory; reconnect the workspace, the known
# dzog3d sibling, and every path in RHEO_MCP_DIRS (space-separated).
if command -v opencode >/dev/null 2>&1; then
    directories=("$ROOT")
    [[ -d "$HOME" ]] && directories+=("$HOME")
    [[ -d "$HOME/.config/opencode" ]] && directories+=("$HOME/.config/opencode")
    sibling="$(cd "$ROOT/.." && pwd)/dzog3d"
    [[ -d "$sibling" ]] && directories+=("$sibling")
    if [[ -n "${RHEO_MCP_DIRS:-}" ]]; then
        read -r -a extra <<< "$RHEO_MCP_DIRS"
        directories+=("${extra[@]}")
    fi
    reconnected=0
    for dir in "${directories[@]}"; do
        encoded=$(python3 -c 'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1], safe=""))' "$dir")
        ok=0
        for _ in 1 2 3 4 5; do
            if opencode api post "/api/experimental/mcp/$NAME/connect" \
                -H "x-opencode-directory: $encoded" >/dev/null 2>&1; then
                ok=1
                reconnected=1
                break
            fi
            sleep 1
        done
        if ((ok)); then
            echo "reconnected OpenCode MCP: $NAME ($dir)"
        else
            echo "could not reconnect $NAME for $dir; restart that session" >&2
        fi
    done
    ((reconnected)) || echo "no directory reconnected; restart the OpenCode session" >&2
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
    for dir in "${directories[@]}"; do
        encoded=$(python3 -c 'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1], safe=""))' "$dir")
        opencode api get /api/mcp -H "x-opencode-directory: $encoded" 2>/dev/null | python3 -c '
import json, sys
try:
    data = json.load(sys.stdin)
except Exception:
    raise SystemExit(0)
name, directory = sys.argv[1], sys.argv[2]
for row in data.get("data", []):
    if row.get("name") == name:
        status = row.get("status", {}).get("status", "unknown")
        print(f"{name}: {status} ({directory})")
' "$NAME" "$dir" || true
    done
fi
