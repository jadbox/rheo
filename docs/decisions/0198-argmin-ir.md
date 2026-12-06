# 0198 — The argmin re-read is a body key, not the e-graph term

**Status:** accepted, 2026-12-06.
**Scope:** Neon’s `emit_core` + `lower(emitted).key() == extracted.key()` slice
on the `sort_then_first` / `banana_split` laws.

## The measured mismatch

- The e-graph rewrite’s right-hand side is
  `App("argmin", [Place(collection), Lit(key)])` (`optimize::site_term`,
  `egraph::sort_then_first_site`). It is a **proof-level operation**: no tie,
  key order, target, or empty policy.
- `Body::ArgMin` lowers to
  `Fold { init: None, source: lower_transform(transform), step: "argmin", ... }`
  with `transform`, `key: (binding, expr)`, `target`, `tie`, `order`,
  `no_winner` (`synth_body.rs:887`, `core_ir.rs:588`). It is the **full
  contract**.
- The AST lens does not read the emitted spelling. `core_ast::core_ir` on
  `candidates.into_iter().min_by_key(|x| x.score)` refuses
  `"not an accumulator or build loop"`.
  Pinned by `crates/rheo-rust/tests/core_emit_gap.rs`.

So `emit_core(term)` followed by `lower(emitted).key() == extracted.key()` is
**unprovable today**: the two keys are different shapes (`App` vs `Fold`), and
the lens that would produce the second refuses the text. A writer that emits
the string and reports the gate green would be a false green.

## Decision

1. **The re-read equality is the body key**, not the bare e-graph term.
   The writer emits from `Body::ArgMin` (the full contract); the AST lens reads
   the spelling back into `Body::ArgMin`; the gate is
   `body.key() == read_back.key()` plus `check` exact. The e-graph term remains
   the proof of the rewrite, not the re-read contract.
2. **The first slice is the AST lens**: read `min_by_key` (element) and
   `position`/`enumerate` forms into `Body::ArgMin` with the existing defaults
   (`target`, `tie`, `order`, `no_winner`), refusing an unread receiver or key.
   Then the writer/re-read test is real.
3. **Do not unify `App` and `Fold`** unless a term-level writer is required.
   The `App` carries no contract fields; collapsing it into the body fold risks
   losing tie/order. The body key is the faithful one.

## Falsifier

A writer accepted while `lower(emitted).key()` differs from the extracted term,
or a lens that reads a different `Body` than the writer emitted. The gap test is
the red-before; it is removed when the lens reads the spelling and the
differential passes.

## Loser

The naive `emit_core(term)` + key equality on the current IR is recorded as the
loser: it would pass a string test and fail the actual re-read, which is the
false-green this project has refused before (rules 66/67/140).

## Landed (2026-12-06)

- `core_ast::build_argmin` reads `coll.iter()/into_iter().min_by_key(|x| k)`
  (with the writer's trailing `.copied()`/`.cloned()` return adaptation) into
  `Body::ArgMin` with the contract defaults (`Element`, `First`, `Total`,
  `Partial`); `max_by_key` refuses by name. Test: `core_argmin`.
- `synth_rust_body` emits the argmin; re-reading the emitted source gives the
  **same `Body::key()`** (`the_argmin_writer_re_reads_to_the_same_body_key`).
- The e-graph term (`App("argmin")`) is still the proof, not the re-read
  contract; the body key is the gate. The `sort_then_first` body wiring is next.

## Next

1. `core_ast`: `min_by_key` → `Body::ArgMin` (element), with the existing
   contract defaults; a test on the real `choose_action`/`first` fixture.
2. `rheo_rust::emit_body(Body::ArgMin)` (the existing `synth_body` writer) and
   the body-key re-read test.
3. Wire `sort_then_first` to emit through the body writer; the e-graph
   certificate stays the proof; the covering test and `check` stay the oracle.

## Sources

`egraph.rs`, `optimize.rs:2537`, `synth_body.rs:887`, `core_ir.rs:588`,
`core_ast.rs`; `crates/rheo-rust/tests/core_emit_gap.rs`; rules 66/67/140.

## Addendum (2026-12-06): the sort_then_first site is an expression

The law parses `coll.sort_by_key(k); let Some(x) = coll.first() …` and emits
`{coll}.iter().min_by_key({k})` **inside the `let`** (`optimize.rs:2477`). The
emitted node is an expression, not a body tail; `body_from_ast` reads a tail
argmin, so wiring the law to `synth_rust_body` (a whole function) would need a
`Sequence`/`Let` lens, not the argmin arm. The engine also hardcodes the Rust
spelling in `optimize.rs`, while the writer is an adapter (rules 13/19).

Next slice: `sort_then_first_term(text)` returns the site's `CoreIR` argmin and
its span; the host (`rheo_host::update`) writes the expression via
`rheo_rust::core_emit`, applies the function, and `check` re-reads it. The
engine's text law stays for its own tests until the adapter migration. Falsifier:
the host's emitted function body does not read back to the same key, or the
covering test fails.
