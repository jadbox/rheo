# 0108 — `plugin-bash`: the bash domain leaves the engine

**Status:** Accepted (2026-11-23, measured).
**Context:** `rheo-reason` had grown an `action` module with bash-specific
grammar (`printf`, `cat`, `mv`, `--help` lookup, `bwrap` execution). Only the
`AgentPlugin` uses it; the engine should stay domain-free.

## Law

1. **`crates/plugin-bash`** (no dependencies) owns the bash action domain:
   `Page`, `Step`, `Check`, `Execution`, `plan`, `execute`, shell quoting,
   clause grammar, sandbox execution, and the attested command catalog home.
2. **`--help` resolves flags, subcommands, and documented values.** A modifier
   such as `compile` matches the `build` description (`Compile the current
   package`) and plans `cargo build`. A value-hint option documents its choices
   (`birth time: birth, creation; with --sort=time`); a stem-matched query
   (`created` -> `creation`) selects a concrete value and honors the
   cross-reference (`--sort=time`). No command- or prompt-specific table is
   involved. If no concrete value is attested, the driver prints the closest
   options from the command's own help (partial matcher, up to five); it never
   invents a value (`--sort=WORD` stays a placeholder).
3. **`rheo-reason` is domain-free.** `pub mod action` is removed; the engine no
   longer knows bash, `printf`, `mv`, or `bwrap`.
4. **The plugin hook is the seam.** `CliPlugin::plan_action(&ActionContext)`
   carries the prompt, root, basis pages, and a `HelpLookup` closure.
   `AgentPlugin` (in `plugin_host.rs`) calls `plugin_bash::plan`; the driver
   calls `plugin_bash::execute` after approval. The plugin is the only caller.
5. **The library feeds the plugin, not the core.** The selected document's
   pages are passed into `plugin-bash`; the attested command catalog belongs
   there. The bash book is already in the global library.
6. **Package layout:** `crates/plugin-bash` (plugin domain), `crates/plugin-agent`
   (**update 2026-11-23:** the historical `plugin-agent` crate was removed by
   `0109`; the plugin interface is capability-based per `0118`)
   (file-based agent tools), `crates/plugin-calc`, `crates/plugin-lp`.

## Measurement

| check | result |
|---|---|
| `cargo test -p plugin-bash` | 4 passed: multi-step, payload tail, create-then-rename, path refusal |
| `cargo test --test cli` | 26 passed, including the rename prompt and the dynamic `ls` fallback |
| `Run ls to sort by date created?` | `ls --time=creation --sort=time` from the help choices; no command-specific branch |
| `cargo test --workspace` | passed |
| clippy | 0 warnings |

## Boundary

- The static CLI still links `plugin-bash`; disabling the agent plugin removes
  the call path, not the crate from the binary. True build-time optionality
  needs the bin in a separate `rheo-cli` crate with optional plugin deps.
- `cmd_help` (the `--help`/`man` fetcher) stays in the CLI; `plugin-bash` takes
  a `HelpLookup` closure, so it has no process-spawning policy.
- The attested command catalog is a `plugin-bash` concern; it is the next layer
  for mapping library material to command forms.

**Falsifier:** `rheo-reason` references `printf`/`mv`/`bwrap`; a non-agent plugin
can trigger the bash planner; the core library no longer builds without the
plugin crate.
