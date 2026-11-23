# 0119 — Open plans, one clause authority, and verifier services

**Status:** Accepted (2026-11-23, phases 2.1–2.5 measured).
**Context:** `0118` recorded the plugin foundation review and deferred the hard
part. `PlanStep` was a closed host enum; detection and planning were two passes;
`LspPlugin` split the prompt and called the bash planner directly; `repair.rs`
owned the verifier inside the driver; and the reader had a second plugin
contract. This decision lands phases 2.1–2.5 and records what remains.

## Law

1. **A plan is a vector of open steps.** `plugin_api::Plan` is
   `Vec<Box<dyn StepKind>>`. A step owns `kind`, read-only status, preview,
   JSON, execution, and whether it needs verification. `StepHost` lends the
   root, the current directory, file reads, existence checks, and sandboxed
   command execution. A new step kind does not edit the driver.
2. **The host is the composition root.** `ClausePlanner` is stateful per
   plugin. The host splits the prompt once and asks each action plugin, in
   registration order, to plan each clause. `Claim` is `NotMine`, `Plan`,
   `Help`, or `Refuse`; `PlanFailure` keeps the help/refuse distinction. A
   plugin never splits the prompt and never calls another plugin.
3. **Clause segmentation is neutral, boundary vocabulary is not.**
   `plugin_api::split_clauses(prompt, starts_clause)` owns quote and separator
   handling; the host passes the union of the shell verb and LSP grammar
   predicates. `plugin-bash::split_clauses` remains a compatibility wrapper.
4. **Edits coalesce, shell order does not.** All edits planned from one
   snapshot apply as one batch; an edit after a shell step is refused because
   the shell could change the file. `coalesce` moves edits to the first edit
   position only after that check.
5. **A verifier is a service capability.** `Verifier` has `detects`, `check`,
   and `repair`, and returns the neutral `CheckResult`/`Diagnostic`/
   `Suggestion` types. `CargoVerifier` is the Rust implementation
   (`cargo check`, rustc suggestions, then LSP quick fixes). The driver asks
   the registry for the first verifier that detects the root; it no longer
   hardwires `Cargo.toml` or imports `plugin-bash`/`plugin-lsp` internals.
   Verifiers are not prompt plugins and do not change `rheo plugins` order.
6. **A language is a profile.** `LanguageProfile` carries the server binary,
   override variable, language id, source extension, index label, symbol query
   prefix, and probe buffer. `Session::open_with`, source walking, discovery,
   and error text read the profile. The Rust clause grammar is still
   Rust-flavored; a second language needs planner vocabulary as well as a
   profile.
7. **One contract, two answer projections.** `plugin-api` now owns `Plugin`,
   `NormalizePlugin`, `PrePlugin<Answer>`, `FallbackPlugin`, `RefinePlugin`,
   `HelpProvider`, and `ActionPlugin`, plus one `PreContext` with an optional
   document and one `FallbackOutput` with an optional suggestion. The CLI uses
   `PluginAnswer` (text/JSON/exit). The reader uses its typed `Reply`, because
   every document answer carries a proof; `Reply` is the ledger projection,
   `PluginAnswer` is the pre/fallback projection.

## Measurement

| check | result |
|---|---|
| `cargo test --workspace` | 120 suites, 0 failures |
| `cargo clippy --workspace` | clean |
| `rheo plugins` | `calc, math-lp, lsp, agent` (verifier is not a prompt plugin) |
| mixed plan | `rename add to sum in src/lib.rs and then run cargo check` plans the LSP edit, then the shell check, in prompt order |
| help fallback | `run ls sorted by unicorn` still prints the cited `ls --help` listing |
| hard refusal | `rename missing to x in src/lib.rs` still fails with no command-help listing |
| edit execution | both edits from one snapshot apply together; a failed edit leaves files untouched |
| reader | `cargo test -p rheo-read` 42 + calculation/carpentry/consensus/cues/definition suites pass |
| verifier | post-edit `cargo check` gate and rustc repair pass `agent_repairs_compiler_errors` |

## Boundaries kept honest

- The reader registry and the CLI registry are separate instances because the
  CLI shells out to `rheo-read`. They share `plugin-api`, not a process.
  `0120` splits the CLI into its own composition root; merging the two registry
  instances is still open.
- The reader's pre answer remains `Reply`; flattening it to text/JSON would
  drop the proof fields the reader exists to carry.
- `plugin-lsp`'s clause parsers still mention Rust syntax (`fn`, `.rs`). The
  client, session, discovery, and source walk are profile-driven; the grammar
  is the next profile surface.
- `plugin-bash` keeps `Executor` for its own tests and for `CargoVerifier`;
  the driver uses `StepHost` instead.

**Falsifiers:** a new step kind edits `agent.rs`; a plugin splits the prompt
itself; an edit after a shell step executes; the driver names `Cargo.toml`; a
verifier appears in `rheo plugins`; `rheo plugins` order changes; a reader
answer loses its typed verdict; `PluginAnswer` is used where a proof-bearing
`Reply` is required.
