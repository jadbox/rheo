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
   lists resources; `rheo_help` returns attested command flags;
   `rheo_build` returns a typed constructed artifact without writing it;
   `rheo_plan` plans bash commands without executing them.
   A tool call is returned only for a tool the caller declared, including
   OpenCode's normalized `<server>_<tool>` name.
5. **Resources have two roots.** Workspace resources are `rheo:///` URIs and
   stay under `--root`; the global library is `rheo-library:///` and is enabled
   by default (`--no-library` disables it). Absolute paths and `..` refuse.
   Allowed extensions are `.rhl`, `.rheom`, `.txt`, `.md`, `.pdf`, `.json`,
   `.tsv`, and `.lex`. PDF reads use the shared `ask::load_document`
   extraction cache.
6. **The chat adapter is deterministic.** A user message that is a JSON
   `{program, query}`, a `query ... in <path>`/`prove ... from <path>` clause,
   `check <path>`, `read <path>`, a documented bash action, or a tool request
   maps to an exact action. Anything else returns a refusal, not a fluent
   guess.
7. **Research is a declared external tool.** If an explicitly requested
   research query is unknown and the request declares a Perplexity tool, the
   adapter returns a tool call with the research question. A plain question
   with no local program or document also routes to the declared research tool.
   The result is external evidence; it is never admitted into the ledger
   silently.
8. **Attachments are resources.** Text, Markdown, and PDF file parts or named
   workspace paths are read through `ask::load_document`, saved under
   `uploads/`, and listed by `resources/list`; an attached `.rhl` may supply
   the program for a query. The service does not reimplement the reader and
   does not answer prose as if it were a proof.
9. **Bash is planned, not executed.** `rheo_plan` returns the ordered commands
   and basis from the shared `plugin_host::plan_shell`. The service never
   applies an edit or runs a command; the client agent executes the plan.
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
| `crates/rheo-serve/tests/serve.rs` | 6 integration tests: chat, tool call, tools/list, resources/list/read, library on/off, attachments, research, plan, start/status/stop |
| `serve::tests` | URI round-trip, tool inventory, prefixed tool names |
| `cargo test --workspace` | 121 suites, 0 failures |
| `cargo clippy --workspace` | clean |
| OpenCode non-interactive, tool query | `opencode run --standalone --model rheo/rheo-llm` → `rheo_rheo_query` → `{"status":"proven","tier":"observed"}` |
| OpenCode non-interactive, resources | `list resources` → `rheo_rheo_list_resources`; `read resource rheo:///notes.txt` → the file text |
| OpenCode non-interactive, Perplexity | one `perplexity_perplexity_ask` call for an unknown `capital(france,paris)`; returned Britannica-cited research |
| OpenCode non-interactive, human prompt | plain `What is the capital of France?` called `perplexity_perplexity_ask` once and returned the cited answer |
| Attachments | Markdown and PDF uploads become `uploads/…` resources; an attached `.rhl` answers a query |
| Bash plan | `rheo_plan` returns `mkdir -p -- planned_demo`; the service root is unchanged |
| Streaming | `stream: true` returns `chat.completion.chunk` frames and `[DONE]` |

The OpenCode project used a custom OpenAI-compatible provider with
`baseURL=http://127.0.0.1:8799/v1`, `capabilities.tool_call=true`, a remote
`rheo` MCP server at `/mcp` with `codemode:false`, and the local
`perplexity-mcp` server with `codemode:false`. The run was `opencode run
--standalone --model rheo/rheo-llm --auto --format json`. Perplexity was called
once for the unknown `capital(france,paris)` and returned a Britannica-cited
answer. `codemode:false` is required for a non-OpenCode model to see the MCP
tools in the provider tool list.

## Shared seams

The service owns transport and routing only. It does not fork the engine,
reader, or planner:

| Concern | Shared implementation |
|---|---|
| Query answer | `crate::answer_json` + `rheo-reason` |
| Certificate check | `rheo_reason::rheom::read_rheom` |
| Bash plan | `plugin_host::plan_shell` |
| Document load / PDF cache | `ask::load_document` |
| Path confinement | one `Server::resolve` |
| Resources | `rheo:///` workspace and `rheo-library:///` global library + `resources/read` |
| Prose | exposed as a resource, not answered by a second reader |

## Boundaries

- No model generation and no free-form chat. The adapter answers exact
  requests or refuses.
- No action command is executed and no edit is applied by the service.
  `rheo_plan` is a pure planner; the client agent owns execution. The only
  subprocess is the read-only PDF extraction through `scripts/pdf-to-text.sh`.
- Uploaded prose is exposed as a resource, not converted into an unproved
  answer; `rheo-read` remains the one document reader.
- No auth, no TLS, no multi-user state. Keep it on loopback or put it behind a
  local proxy.
- The service is in `rheo-cli`; `rheo-reason` remains process-free.

**Falsifiers:** a chat answer without a proof or explicit refusal; a tool call
for an undeclared tool; a resource read outside `--root`; a missing sandbox
claim in a service answer; a start that survives `stop`; a stale PID reported as
running.
