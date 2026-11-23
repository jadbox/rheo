# 0118 — Plugin foundation review: capabilities instead of a grab bag

**Status:** Accepted (2026-11-23, phase 1 measured; phases 2.1–2.5 landed in `0119`; the composition root and sandbox policy landed in `0120`).
**Context:** The CLI host had one seven-hook `CliPlugin` trait, an
`ActionContext` carrying `plugin_bash::{Page, HelpLookup}`, and a closed
`PlanStep` enum. Adding a hook meant editing every plugin; the LSP plugin
reached into the bash planner; and the driver decided the help fallback by
comparing a plugin's name to `"lsp"`. A whole-engine review (plugins, host,
driver, reader boundary, verification) found these and several larger
foundation issues. This decision records the review and lands the safe first
phase; the rest is an explicit migration, not an accident.

## Law (phase 1, implemented)

1. **A plugin declares capabilities, not a hook bag.**
   `plugin_host` defines `Plugin` (name) plus `PrePlugin`, `NormalizePlugin`,
   `FallbackPlugin`, `HelpProvider`, and `ActionPlugin`. A struct implements
   only the capabilities it has; the registry stores one vector per capability.
   A new capability does not grow the other plugins.
2. **Contexts are neutral.** `crates/plugin-api` owns `Basis`, `Page`,
   `HelpMatch`, `HelpLookup`, `PreContext`/`PreOutput`,
   `FallbackContext`/`FallbackOutput`, and `ActionContext`. `plugin-bash`
   re-exports the neutral types, so its signature is unchanged and the context
   no longer names a plugin crate. `plugin-api` has no dependencies.
3. **Failures are typed.** `PlanFailure::Help` means the shell planner could
   not resolve a flag and the cited `--help` fallback is allowed;
   `PlanFailure::Refuse` is a hard code-intelligence refusal. The driver no
   longer dispatches on `plugin == "lsp"`.
4. **Order is explicit.** Registration order is precedence within a capability;
   the name order follows first registration. `calc`, `math-lp`, `lsp`, then
   `agent` remain the visible order; action precedence is `lsp` then `agent`.
5. **The host remains the composition root.** `PlanStep` (shell, edit, located,
   report) stays in the host for now because it names the concrete tool results.
   Plugins do not depend on the host or on each other through the context.
6. **The reader surface is untouched.** `CliRegistry::normalize` and `has` are
   kept for `ask`; `NormalizePlugin` exists but no built-in plugin uses it.
   `ask.rs` and `crates/rheo-read` are not part of this phase.

## Review findings, ranked

1. **Closed `PlanStep` and no execution hook.** Every new step kind edits the
   driver, renderer, JSON, and executor. A step should own preview, apply, and
   check behind a `StepKind` trait.
2. **Bash types in the planner context.** Fixed in phase 1; keep it that way.
3. **Two plugin registries.** The CLI registry and the reader's registry have
   different `PreContext` (no document at the CLI), different fallback output,
   and duplicated calc/LP implementations. They should share `plugin-api` and
   one answer model.
4. **Plugin-to-plugin composition.** `LspPlugin` calls `plugin_bash::split_clauses`
   and `Planner` to build a mixed plan. The host should split clauses once and
   ask each action plugin for a clause claim; a plugin never calls another.
5. **Name-string dispatch.** Fixed for failures; `ask` still asks
   `registry.has("agent")`. Capabilities should replace names in the ask path
   when that file is next touched.
6. **Detection and planning can drift.** `detects_action` and `plan_action` are
   two passes; the LSP plugin re-splits and re-detects. One `plan_clause`
   returning `Claim::{NotMine, Help, Refuse, Plan}` removes the drift.
7. **Silent first-wins.** Capability vectors drop duplicate registrations
   silently and stop at the first `Some`. A future registry should report
   conflicts or declare priorities; the current static set is small enough to
   keep first-wins.
8. **Answer rendering lives in plugins.** `PreOutput` carries rendered text and
   JSON; calc/LP build `Json` in the host file. The reader returns a typed
   `Reply`. One neutral answer/verdict type should replace both.
9. **The verifier is host-hardwired.** `repair.rs` imports
   `plugin_bash::Executor` and `plugin_lsp::json`, assumes `Cargo.toml`, and
   runs `cargo`. A `Verifier` capability (`detect`, `check`, `parse`,
   `quick_fixes`) would let another language or toolchain join without editing
   the driver.
10. **`plugin-lsp` is Rust-specific.** The LSP client is generic, but the
    binary name, language id, symbol kinds, `.rs` walk, and probe function are
    Rust. A `LanguageProfile` would make a second language data, not a fork.
11. **Linking defeats optionality.** The root package depends on `plugin-bash`
    and `plugin-lsp`, so `rheo-read` transitively builds them although it
    never imports them. Feature flags or a `rheo-cli` crate should own the
    plugin links.
12. **Missing sandbox is silent.** `plugin-bash` falls back to plain `bash -c`
    when `bwrap` is absent. The policy should be explicit (refuse unless the
    user opts out) and reported in JSON.
13. **The CLI host is large and mixed.** `ask.rs` is ~5k lines, `agent.rs`
    ~1k, `cmd_help.rs` ~950, `library.rs` ~750, `repair.rs` ~580,
    `plugin_host.rs` ~650. The four plugin implementations still live in
    `plugin_host.rs`; `cmd_help` is a capability in the binary, not a plugin.
14. **Doc drift.** `0105` still lists `math-lp`/`agent`; `0108` mentions a
    removed `crates/plugin-agent`; `0113` says code actions/completion are not
    consumed and lists three plan kinds. The decision headers now carry update
    notes; the whitepaper is authoritative.

## Phase 1 measurement

| check | result |
|---|---|
| `rheo plugins` | `calc, math-lp, lsp, agent` (unchanged) |
| pre-ledger | calc and math-lp answers unchanged; `resolve_pre` first-wins |
| fallback | the agent's cited `--help` still applies; a missing flag still falls back |
| action planning | LSP then shell; duplicate/missing-symbol refusals stay hard; `PlanFailure` distinguishes help from refuse |
| plugin-bash public API | `Page`/`Basis`/`HelpLookup` re-exported from `plugin-api`; no signature change |
| `cargo test -p rheo-reason --bin rheo-llm` | 34 passed |
| `cargo test --test cli` | 36 passed |
| `cargo test -p plugin-api` | 1 passed |
| `cargo test --workspace` | 120 suites, 0 failures |
| `cargo clippy --workspace` | clean |

## Migration (next phases; 2.1–2.5 are in `0119`)

**Phase 2 — plan and composition**
- Move `PlanStep` into `plugin-api` as open steps (`Exec`, `Write`, `Read`,
  `Custom`) with a `StepKind` trait: preview, read-only, execute, check.
- Add one clause authority (`split_clauses` in `plugin-api`) and replace
  `detects_action` + `plan_action` with `plan_clause -> Claim`. The host splits
  once and composes in prompt order; delete the LSP plugin's private splitter.
- Make the registry report duplicate/conflicting claims and expose capability
  queries (no `has("agent")`).

**Phase 2 — services**
- `Verifier` capability with a `CargoVerifier`; remove `plugin_lsp::json` and
  `plugin_bash::Executor` from `repair.rs`.
- A neutral `PluginAnswer`/verdict type shared with the reader; one registry
  contract for CLI and reader, with an optional document in `PreContext`.
- `LanguageProfile` for `plugin-lsp`; extensions, language id, server binary,
  index token, and symbol kinds as data.

**Phase 3 — packaging (partly landed in `0120`)**
- `rheo-cli` is the composition root; the engine no longer links bash/LSP and
  the reader no longer builds them.
- `SandboxPolicy` is explicit and surfaced as `sandbox: bwrap|none`.
- Optional feature flags for the reader's math plugins and external plugin
  loading remain out of scope until the in-tree interface is stable.

**Falsifiers for phase 1:** a plugin context names a plugin crate; a plugin
name string decides the fallback; adding a capability edits an unrelated
plugin; `rheo plugins` order changes; a hard LSP refusal prints a command-help
listing; a reader behavior changes.
