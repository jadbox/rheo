# 0237 — One typed operation kernel for CLI, MCP, and service

**Status:** Accepted (2026-12-22).

## Source

V24.4 catalog parity: service `/mcp` exposed a hand-written subset while
stdio MCP advertised the full registry, so `read`/`grep`/`write`/`ask`/
`review`/`change` drifted by adapter.

## Laws

1. **One registry.** `rheo-cli/src/operations.rs` owns the typed `Operation`
   enum, schemas, aliases, and in-process executor. `rheo-ops` exposes it as a
   library; `rheo-serve` depends on `rheo-ops`.
2. **One projection.** `rheo_ops::kernel` projects canonical names onto service
   names (`rheo_read`, `rheo_grep`, ..., `rheo-help`) and executes calls with
   one `mcp::call` envelope. Service `/mcp` adds root injection and keeps
   legacy-only native tools.
3. **No second dispatcher.** A shared operation is never reimplemented in the
   service; superseded native definitions and handlers are deleted.

## Evidence

- `rheo-cli --test v23_user_testing
  v24_service_mcp_executes_shared_operations_in_process`
- `rheo-serve --lib
  mcp_catalog_projects_shared_registry_and_keeps_legacy_native_tools`

## Falsifiers

- A shared call returns a different payload shape through stdio MCP and
  `/mcp`, or `/mcp` advertises a duplicate shared tool name.
