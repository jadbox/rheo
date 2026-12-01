# 0162 — One transformation intent; the effect is an explicit mode

**Status:** accepted 2026-12-01 (revised after review). The alias removal,
the named refusal, and `audit --dead-code` land with this paper; preview-first
for `simplify` is the next step, gated separately.

## Question

`compact`, `simplify`, and their synonyms all read as “reduce this to its
essentials.” Should they differ by verb, and where does the write live?

## Evidence

- **One intent, several words.** A user saying “compact this file” and
  “simplify this file” asks for the same act. Splitting them by *effect* —
  `compact` previews, `simplify` writes — is a mode hidden in a synonym: the
  user must remember which word mutates.
- **The current tree already mixes conventions.**
  `crates/plugin-lsp/src/compact.rs` and `crates/rheo-cli/tests/code_apply.rs`
  require an explicit `and save` / `and overwrite` for a write, while
  `simplify_target` (`= optimize_target`) writes immediately. Same intent,
  two defaults.
- **The alias was the worst case.** `crates/rheo-cli/src/code_prompts.rs`
  listed `["simplify ", "clean up ", "reduce ", "tidy ", "compact "]` and
  routed them all to the in-place rewrite, so `compact <path>` mutated a file
  while `compact <doc>` and `compact dead code` did not. Removing the alias is
  right under either convention.

## Decision

1. **One transformation intent.** `compact`, `simplify`, `clean up`, `reduce`,
   and `tidy` are surface synonyms. No synonym may silently have a different
   effect class.
2. **Preview is the default.** The verb prints the proposed condensation and
   the save options; it writes nothing. This is the safer default for a
   natural-language surface, and it matches the existing `code_apply`
   contract.
3. **The write is explicit.** `and save` writes a copy
   (`<stem>.condensed.<ext>`), `and overwrite` / `--apply` writes in place with
   a backup and the project's covering tests as the second gate. A new failure
   restores the source.
4. **`audit --dead-code <path>` is separate.** Detection only: a read-only
   name-reference report, never a rewrite.

## Consequences

- `simplify` becomes preview-first (a behavior change, next step); its write
  cases move to `… and overwrite`. The optimizer needs a dry-run report path,
  or the preview runs on a copy; the condenser's preview is the model.
- `compact <path>` is the same verb and mode as `compact dead code`, so the
  refusal currently in the tree is an interim stopgap, not the design.
- `audit --dead-code` is a report and does not enter the transformation mode
  table.

## Limit

`audit --dead-code` prefers the language server's workspace references
(`textDocument/rename` at the symbol), which see other files and other crates.
The name scan is a **guard**: an LSP-zero symbol the text still references is
not called dead, and the report states how many it guarded. Without a manifest
or a server, the scan is the labelled fallback. A symbol the server cannot
answer is `unresolved`, never a candidate. The scan's own limits remain: a
public item used only outside the search root, a name reached through a macro,
or two same-named methods are named limits; the report says `candidate`.
