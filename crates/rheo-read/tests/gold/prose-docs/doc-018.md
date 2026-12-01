# 0123 — `rheo-serve` is the service adapter

**Status:** Accepted (2026-11-23).
**Context:** `0122` extracted the host policy but left the HTTP/OpenAI/MCP
adapter inside the `rheo-cli` binary. That kept a private path from the service
to `rheo-cli` (notably the checkout PDF script) and meant the service could not
be deployed independently.

## Law

1. **`rheo-serve` owns the network adapter.** It contains the HTTP server,
   OpenAI chat/SSE, MCP JSON-RPC, tool schemas, lifecycle, and service tests.
2. **It depends on `rheo-host`, not `rheo-cli`.** The service cannot call CLI
   private functions or CLI argument parsing.
3. **One service implementation.** `rheo-serve` exposes `command(args)` for the
   standalone binary and `cli_command(args)` for the `rheo-llm serve` wrapper;
   both share the same code.
4. **The PDF script is explicit.** `rheo-serve` resolves the checkout script
   from `--pdf-script`, `RHEO_PDF_SCRIPT`, or ancestors of the executable and
   working directory. It does not use a CLI-private `workspace_root`.
5. **The wrapper stays thin.** `rheo-llm serve ...` delegates to
   `rheo_serve::cli_command`; the CLI owns no server state.
6. **The host remains policy-only.** `rheo-host` has no HTTP, OpenAI, or MCP
   types.

## Shape

```text
rheo-reason
   ↑
rheo-host ── rheo-cli (ask, agent, flags, terminal output)
   ↑
rheo-serve (HTTP, OpenAI, MCP) ── rheo-serve binary
```

## Measurement

| check | result |
|---|---|
| `cargo test --workspace` | 126 suites, 0 failures |
| `cargo clippy --workspace` | clean |
| `cargo test -p rheo-serve` | unit, bin, integration, and doc suites pass |
| `rheo-serve` binary | start/status/stop and OpenAI/MCP tests pass |
| `rheo-llm serve` wrapper | start/status/stop delegates correctly |
| dependency check | no `rheo_cli` import in `rheo-serve` |

The integration suite moved from `crates/rheo-cli/tests/serve.rs` to
`crates/rheo-serve/tests/serve.rs`.

**Falsifiers:** `rheo-serve` imports `rheo-cli`; the CLI builds its own server
state; the service uses a CLI-private path helper; the standalone and wrapper
entry points produce different behavior.
