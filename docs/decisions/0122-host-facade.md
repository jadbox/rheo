# 0122 — One host facade for the CLI and the service

**Status:** Accepted (2026-11-23, first seam).
**Context:** The OpenAI/MCP service lived inside the `rheo-cli` binary and
reached into private CLI functions (`answer_json`, `ask::load_document`,
`workspace_root`). The lower-level code was shared, but the policy layer was
not. A standalone service project would have copied or exposed binary-private
functions.

## Law

1. **The engine stays pure.** `rheo-reason` has no host, plugin, or transport
   dependency.
2. **`rheo-host` owns shared policy.** It owns exact query projection, document
   loading and cache, certificate checks, workspace resources, and global-library
   resources. It has no HTTP, OpenAI, MCP, or terminal code.
3. **The CLI and service are adapters.** `rheo-cli` renders transcripts and exit
   codes; the service renders OpenAI messages, SSE, and MCP JSON-RPC.
4. **Host types are domain types.** `QueryAnswer`, `Document`, `Resource`, and
   `QueryAnswer::json` replace adapter-private JSON builders. The reader's typed
   `Reply` remains separate.
5. **Planning has one implementation.** Both surfaces call `Host::plan`; the
   service returns a plan, never executes it. `Host::help` is the same cited
   command-help path used by planning and by the `rheo_help` tool.
6. **State is explicit.** `HostOptions` carries root, document cache, PDF
   script, and library enablement. The service and CLI cannot silently use
   different roots or caches.

## Shape

```text
rheo-reason      parser, closure, proofs, certificates
rheo-host        query, documents, resources, certificates
rheo-cli         local adapter: ask, agent, serve, flags, output
rheo-read        typed document reader
```

The service remains in `rheo-cli` for now because its planning path still
depends on the CLI-owned command-help registry. A later extraction to
`rheo-serve` is a packaging step, not a semantic one.

## Boundaries

- `Host::load` returns a `QuerySession`; the CLI uses it for multiple queries,
  statistics, and `--say`. `Host::query` is the one-shot service convenience.
- `Host::answer` is the one exact JSON projection for both adapters.
- `Host::document` and `Host::read_resource` own path confinement and the PDF
  cache. The service imports uploads, then asks the host to read them.
- `Host::resources` is the only workspace/library enumerator.
- `Host::help` owns command-help lookup; `plugin_host` delegates to it.
- `ask` still owns its document-reading policy; only the loader and cache moved.
- `Host::plan` is the one bash planner.
- The service's research/tool choice stays an adapter policy.

## Measurement

| check | result |
|---|---|
| `cargo test --workspace` | 123 suites, 0 failures |
| `cargo clippy --workspace` | clean |
| `cargo test -p rheo-host` | query/document/resource tests pass |
| service integration | query, documents, resources, library on/off, plan, research, start/stop |
| CLI | `answer_json` delegates to `rheo_host::answer`; the default query path uses `QuerySession`; `ask::load_document` delegates to the host loader |

**Falsifiers:** the service calls a CLI-private answer/document/resource function;
the CLI and service build different query JSON; a second document cache or
resource enumerator appears; a host dependency on `plugin-lsp` or HTTP.
