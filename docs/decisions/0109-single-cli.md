# 0109 — One CLI: `rheo-llm` / `rheo` only

**Status:** Accepted (2026-11-23, measured).
**Context:** The separate `rheo-agent` binary carried the catalog planner,
`learn`, `solve`, `make`, and `study`. It duplicated the agent surface and was
not the `AgentPlugin`. The only agent-like path should be the plugin inside
`rheo-llm`.

## Law

1. **No `rheo-agent` CLI.** The package and binary are removed. The only CLI is
   `rheo-llm` (alias `rheo`).
2. **The agent is the plugin.** Prompt→bash planning, approval, sandboxed
   execution, and checks are the default `agent` plugin; the bash domain lives
   in `plugin-bash`.
3. **Math/LP is plugin-level.** Prompt arithmetic and LP are `plugin-calc` /
   `plugin-lp`, not a separate `solve`/`make`/`study` CLI.
4. **Historical tooling is not silently re-homed.** The catalog `plan/run/ask`,
   `learn`, `solve`, `make`, and `study` commands are removed. Reintroducing any
   of them as `rheo` subcommands is a new decision with its own gate.

## Measurement

| check | result |
|---|---|
| `cargo check --workspace` | passes without `crates/plugin-agent` |
| `cargo test --test cli` | 24 passed, including agent plan/execute/rename |
| `rheo plugins` | `calc, math-lp, agent` |
| stale `rheo-agent` CLI | none; only historical decision/testing notes remain |

## Boundary

- `rheo-read` stays an internal sidecar; `rheo-llm` invokes it.
- The core engine, `plugin-bash`, and the math plugins are unchanged.
- The removed catalog/LP tools are not part of the default agent.

**Falsifier:** a `rheo-agent` binary builds or is documented as runnable; the
agent plugin cannot plan/execute without it; a removed file-based `solve`/`make`
example still claims to work.
