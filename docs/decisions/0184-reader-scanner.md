# 0184 — The reader may use the source scanner, not the LSP client

**Status:** accepted (resolves the `whitepaper:549` contradiction)

## Facts

- `docs/whitepaper.md:549` states: "`rheo-read` does not build the LSP or bash
  clients."
- `crates/rheo-read/src/ops.rs:1136` calls `plugin_lsp::scan_workspace(root)`.
  That function (`plugin-lsp/src/tested.rs`) is a pure Rust source scan: it
  walks `src`, parses `fn`/`#[test]`, and reports untested public functions. It
  starts no process and owns no analyzer.
- `crates/rheo-read/Cargo.toml` depends on `plugin-lsp`. The reader never
  references `plugin_lsp::client`.

## Decision

The rule's subject is the **client** — a live `rust-analyzer` process and its
protocol — not a static source scan. The reader may use the scanner for the
structural policy audit; it may not build or launch the client. The sentence is
corrected in wording to:

> `rheo-read` does not build the LSP or bash clients; it may use the plugin's
> pure source scanner for the structural audit.

The wording edit belongs to the user's uncommitted whitepaper pass; the decision
is the authority until then.

## Falsifier

The reader references `plugin_lsp::client`, spawns an analyzer, or the audit's
"public tested" check needs a live server. Then the dependency is a violation,
not a scanner use.

## Follow-up (a cleaner graph, not a correctness fix)

A Rust source scan is the Rust adapter's domain. Moving `tested.rs` to
`rheo-rust` and calling it from there would let `rheo-read` drop `plugin-lsp`
entirely. That is recorded, not done: it moves a tested module and its API, and
it does not change any answer.
