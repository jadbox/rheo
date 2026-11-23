# 0105 — The default `agent` plugin

**Status:** Accepted (2026-11-23, measured).
**Update (2026-11-23):** the bash planner/executor now lives in `plugin-bash` (`0108`), not `rheo-reason`.
**Update (2026-11-23):** the registry is capability-based and registers `calc`, `math-lp`, `lsp`, and `agent` (`0118`); the lists below are historical.
**Update (2026-11-23):** single-line file writes use `printf` (heredoc only for
multi-line), planner basis prints one document and an unquoted quote, and
contextual how-to action prompts are normalized before
detection/planning (`In bash, how do I make a file test.txt with cat in it?`),
and a file payload drops a trailing `in it` / `in the file`.
**Context:** Action execution was a separate `rheo --agent` flag, command help
was a second plugin (`bash-help`), and the planner lived in the binary. The
agent should be the default: a prompt that asks for shell work should plan,
show its steps, ask for approval, and run them without a mode switch.

## Law

1. **One `agent` plugin.** `plugins.rs` registers `math-lp` and `agent`.
   `AgentPlugin` detects a conservative action fragment (cd, folder creation,
   file create/write/append, `run <cmd> ...`, `list files ...`) and refuses
   question-shaped prompts. Unsupported action verbs fall through to the normal
   answer path.
2. **Bash help is part of the agent.** The former `BashHelpPlugin` hooks
   (`resolve_fallback`, `lookup_command_flags`) live in `AgentPlugin`. The
   planner's `run <cmd> <modifier>` steps resolve attested flags through the
   same plugin, so a step carries its `--help`/`man` `basis`.
3. **No `--agent` flag.** `rheo <prompt>` and `rheo ask ...` consult the plugin
   before document resolution. `--yes` skips approval; otherwise the CLI prints
   a numbered, multi-line sequence of bash commands and reads `[y/N]`.
   `--json` returns `confirmation_required` with the steps, or the execution
   report.
4. **The library owns planning and execution.** `rheo_reason::action` compiles
   prompts into `Step`s, refuses absolute paths and `..` escapes, runs the
   joined script in `bwrap` (read-only host, writable root, no network), and
   reports postcondition checks. The CLI owns parsing, document basis,
   approval, and JSON.
5. **Tests use `./tmpagent`.** The agent CLI test runs under
   `tmpagent/agent-mode-<pid>`; `/tmpagent/` is git-ignored.

## Measurement

| check | result |
|---|---|
| `cargo test --test cli agent_plugin_plans_sequences_without_a_flag` | bare prompt plans and aborts on empty stdin; `ask ... --yes` creates `test/` and `hello.txt`, verifies both; `../escape.txt` refuses; `run ls sorted by name` resolves `ls --sort=name`; `run ls sorted by unicorn` refuses with `no attested flag` |
| `rheo plugins` | `math-lp, agent` |
| `rheo --help` | lists the `agent` plugin and the action-prompt usage |

## Boundary

- The planner is a small deterministic fragment, not a general shell model; an
  unsupported action refuses with the clause named.
- A question-shaped prompt never reaches execution.
- The `rheo-agent` binary keeps its catalog planner, LP `solve`/`make`/`study`,
  and trace `learn` tools; the default agent is the plugin in `rheo`.

**Falsifiers:** a normal document question is hijacked into a plan; a plan runs
without approval or `--yes`; a path escapes the root; a `run <cmd>` step invents
a flag without a `--help`/`man` basis; `--agent` still exists.
