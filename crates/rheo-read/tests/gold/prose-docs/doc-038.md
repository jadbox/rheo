# Reader sequence composer — Neon prompt (2026-11-28)

## Context

`rheo-llm` maps prose ⇄ code through one closed IR. The **writer** (code→prose)
and the **projection** (prose→spec) now agree on a clause sequence:

```text
`preview` binds `mut lines` to `vec![…]`; then `lines.extend(…)`; returns `lines`.
`rules` binds `out` to `[]`; for each `i` in `1..=3` [appends `'odd'` to `out` when `i & 1`; appends `'row'` to `out`]; returns `out.join('')`.
`f` when `c`, then `return None`; binds `x` to `v`; returns `x`.
```

`sequence::sequence_spec` projects those clauses to effects (`bind`, `stmt`,
`state`, `guard`, `retif`, `loop … endloop`, `return`); `synth_body` lowers them
to `block::Block` statements; Rust and TypeScript emit them. Loop bodies are
delimited by an explicit `endloop` effect, and a fence is a *run* of backticks
(`` `` … `` `` for a span that itself contains one). The engine's round trip is
exact on 1251 of ~5,000 workspace bodies with **wrong = 0** (a body must
re-explain from its own sentence or refuse by name).

The **reader** is narrower than the projection. `explain_body` handles leading
bindings, then one shape; anything else refuses. The 1,920 explanation refusals
are:

```text
315  trailing steps after the bindings     (a binding, then more statements)
253  not a single conditional              (if/else with a block body)
239  trailing steps after the loop         (loop, then more statements)
218  a destructuring binding is not the shape
164  nested block
143  a binding body is not one expression
 89  a control or binding statement is not the loop sequence
 64  an else on the loop branch is not the shape
```

Most of these are the *same* gap: a statement body is a sequence, and the
reader has no sequence composer. The projection already accepts the sentence
form the composer would emit.

## The hard question

Design the reader's sequence composer so that **explain → project → emit is
fidelity-preserving** (`wrong = 0`) and **injective**: every sentence it emits
projects back to the same block. The writer must stay readable
(``binds `x` to `v`; then `s`; …``), not become a serialization format.

Question 1: With a flat effect list, `;` separators, values that may contain
`;`, backticks, braces, or nested sentences, and guards that scope one
statement, what is the minimal *injective* clause grammar? Is a bracketed loop
body plus a `retif` clause sufficient for nested control, or is a recursive
`[ … ]` block needed for `if`/`match` bodies too? Give the disambiguation rule
precisely (delimiters, precedence, and what must refuse).

Question 2: Should the composer be one recursive function over statements
(`explain_block`) — bindings, guarded statements, loops, early returns, a tail —
or a per-shape set of laws? If one function, state its invariants and the point
where recursion must refuse (a shape with no clause), and how to keep the
"a clause is restated, never invented" provenance rule. What is the smallest
first slice that removes the four largest buckets without widening the
projection?

## Constraints

- No LLM in the answer path; no string similarity, stemming, or embeddings.
- Soundness before features: a smaller exact fragment beats a larger guess;
  every refusal is named and every claim has a span.
- One law, many projections; no per-language branch in the engine.
- Measured gates: `RHEO_REQUIRE_INPUTS=1 cargo test --workspace`, clippy clean,
  `round_trip` wrong = 0, the generated crates' own tests, and the node-gated
  TypeScript fixtures.

Two questions maximum. Be concrete about what to delete.
