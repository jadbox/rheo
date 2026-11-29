# 0154 — One statement grammar; a loop body is a sequence

**Status:** accepted. 2026-11-29.

## Question

Does a TypeScript loop body need its own statement law, or is it the same
sequence with different delimiters?

## Evidence

The adapter had grown three statement parsers:

```text
explain_bound   next_statement -> TsStatement -> clause text
loop_block      an inline parser for pushes, bindings and guards
while_body      a third copy of the clause match, plus one-line guards
```

Eight consecutive commits added 40-70 lines each to `code_ts.rs` and deleted
nothing; the file passed 2700 lines. Each new shape was a fourth spelling of
something a previous shape already read. Two defects were found only because
the copies disagreed: `leading_binding` scanning across a `;`, and
`loop_statement` splitting an assignment in the append order.

## Decision

One statement grammar (`next_statement`), one clause projection
(`statement_clause`). A top-level sequence, a `while` body and a `for` body
differ in their delimiters, not in their statements. A body statement that
cannot be named is restated (`then `X``), which the block IR already carries
as `Stmt::Store`.

A descending index loop is the range reversed, `(0..n).rev()`, not a new
effect: the header is a spelling of the iterator, and the emitter recognizes
the suffix. `index_range` in the projector peels a `.rev()` because a sum or
product does not depend on its order.

## Measured

```text
TS/JS scan (17 files, 188 functions)   76 -> 80 exact · 44 -> 38 refused
  for-loop header family                5 -> 3 refused
Rust corpus                            3397 fast / 3402 full · wrong 0
code_ts.rs                             176 insertions, 205 deletions
```

End to end: `mirror` (descending loop, binding, subscript set) written from
its sentence and byte-identical to the source.

## Losers

- `appends v to t when c` as the loop-body guard spelling: still accepted by
  the projector, no longer produced; the clause law's `when c, then …` is the
  one spelling (the Rust adapter already emits it inside brackets).
- the `sets` verb in `loop_statement`: it printed `sets <value> to <target>`,
  and a set is not an accumulator.
- `loop_block`'s private parser and its copy of the clause match: deleted.

## Falsifier

A statement that needs a different clause in a loop body than at top level.
None found; the three copies disagreed about nothing except the guard's
position, which is now one law.
