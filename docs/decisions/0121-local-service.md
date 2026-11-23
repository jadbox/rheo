# 0121 — Local OpenAI-compatible and MCP service

**Status:** Accepted (2026-11-23, measured with OpenCode non-interactive).
**Context:** The CLI could answer a query or a document question but exposed no
process boundary. External agents need a local endpoint with the OpenAI chat
shape and the MCP tools/resources shape, without adding a model or a second
reasoner.

## Law

1. **One adapter, one engine.** `rheo-llm serve` is a thin HTTP adapter over
   `rheo-reason`. It does not call a model, execute shell commands, or add a
   planner of its own.
2. **OpenAI surface.** `GET /v1/models` and
   `POST /v1/chat/completions`. Chat requests support `tools` and
   `tool_choice`; `stream: true` returns OpenAI-style SSE chunks and
   `[DONE]`. `stream: false` returns one completion.
3. **MCP surface.** `POST /mcp` (also `/v1/mcp`) speaks JSON-RPC 2.0:
   `initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`,
   `resources/read`, `resources/templates/list`, and `prompts/list`.
4. **Engine tools.** `rheo_query` answers a ground query against an inline
   program or a workspace `.rhl`; `rheo_check` verifies a `.rheom`;
   `rheo_read_resource` reads a workspace resource; `rheo_list_resources`
   lists resources. A tool call is returned only for a tool the caller
   declared, including OpenCode's normalized `<server>_<tool>` name.
5. **Resources are workspace-local.** URIs are `rheo:///<relative path>`;
   absolute paths and `..` refuse. Allowed extensions are `.rhl`, `.rheom`,
   `.txt`, `.md`, `.json`, `.tsv`, and `.lex`. The root is `--root`
   (default `.`).
6. **The chat adapter is deterministic.** A user message that is a JSON
   `{program, query}`, a `query ... in <path>`/`prove ... from <path>` clause,
   `check <path>`, `read <path>`, or a tool request maps to an exact action.
   Anything else returns a refusal, not a fluent guess.
7. **Lifecycle.** `serve run` is foreground; `serve start` detaches with
   `setsid`, writes a PID file, and waits for `/health`; `serve stop` sends
   `SIGTERM`; `serve status` reports the PID and health. State defaults to
   `$XDG_STATE_HOME/rheo` or `~/.local/state/rheo`, keyed by bind port.
8. **Local by default.** The default bind is `127.0.0.1:8787`. A non-loopback
   bind is allowed explicitly and warned about. There is no authentication;
   do not expose the service to an untrusted network.

## Endpoints

```text
GET  /health
GET  /v1/models
POST /v1/chat/completions
POST /mcp
POST /v1/mcp
```

## Tool calling

The request's `tools` array is authoritative. A JSON user message
`{"program_path":"sign.rhl","query":"sign(bob,treaty)"}` with
`rheo_query` declared returns:

```json
{
  "finish_reason": "tool_calls",
  "message": {
    "role": "assistant",
    "content": null,
    "tool_calls": [{
      "id": "call_...",
      "type": "function",
      "function": {
        "name": "rheo_query",
        "arguments": "{\"program_path\":\"sign.rhl\",\"query\":\"sign(bob,treaty)\"}"
      }
    }]
  }
}
```

A following `tool` message is returned as the final assistant content. The MCP
`tools/call` path executes the same tools directly.

## Measurement

| check | result |
|---|---|
| `crates/rheo-cli/tests/serve.rs` | 2 integration tests: chat, tool call, tools/list, resources/list, resources/read, start/status/stop |
| `serve::tests` | URI round-trip, tool inventory, prefixed tool names |
| `cargo test --workspace` | 121 suites, 0 failures |
| `cargo clippy --workspace` | clean |
| OpenCode non-interactive, tool query | `opencode run --standalone --model rheo/rheo-llm` → `rheo_rheo_query` → `{"status":"proven","tier":"observed"}` |
| OpenCode non-interactive, resources | `list resources` → `rheo_rheo_list_resources`; `read resource rheo:///notes.txt` → the file text |
| Streaming | `stream: true` returns `chat.completion.chunk` frames and `[DONE]` |

The OpenCode project used a custom OpenAI-compatible provider with
`baseURL=http://127.0.0.1:8799/v1`, `capabilities.tool_call=true`, and a remote
MCP server at `/mcp` with `codemode:false`; the run was `opencode run
--standalone --model rheo/rheo-llm --auto --format json`.

## Boundaries

- No model generation and no free-form chat. The adapter answers exact
  requests or refuses.
- No shell execution in the service; it reads only workspace resources and
  evaluates pure programs.
- No auth, no TLS, no multi-user state. Keep it on loopback or put it behind a
  local proxy.
- The service is in `rheo-cli`; `rheo-reason` remains process-free.

**Falsifiers:** a chat answer without a proof or explicit refusal; a tool call
for an undeclared tool; a resource read outside `--root`; a missing sandbox
claim in a service answer; a start that survives `stop`; a stale PID reported as
running.
