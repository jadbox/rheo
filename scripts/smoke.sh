#!/usr/bin/env bash
# A clean-checkout smoke: build the CLI, run the bundled six-act demo, and
# initialize the MCP server. No lexicon and no corpus; a fresh clone can run it.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
base="${RHEO_SMOKE_DIR:-/mnt/storage/opencode}"
mkdir -p "$base"
# The worktree must be a sibling of the repo: the engine resolves its
# `../dzog3d/crates/rheo-algebra` path dependency from there.
work="$(mktemp -d "$(dirname "$root")/rheo-smoke.XXXXXX")"
target="$(mktemp -d "$base/rheo-smoke-target.XXXXXX")"
cleanup() {
  git -C "$root" worktree remove --force "$work" >/dev/null 2>&1 || true
  rm -rf "$target"
}
trap cleanup EXIT

git -C "$root" worktree add --detach "$work" HEAD >/dev/null
cd "$work"
CARGO_TARGET_DIR="$target" cargo build -q -p rheo-cli
exe="$target/debug/rheo"

echo "== demo"
"$exe" demo examples/demo | tee "$base/rheo-smoke-demo.log"
grep -q "acts: 6/6" "$base/rheo-smoke-demo.log"

echo "== mcp"
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  | "$exe" mcp serve > "$base/rheo-smoke-mcp.log"
grep -q '"name":"rheo"' "$base/rheo-smoke-mcp.log"
grep -q 'rheo_write' "$base/rheo-smoke-mcp.log"

echo "== smoke: ok"
