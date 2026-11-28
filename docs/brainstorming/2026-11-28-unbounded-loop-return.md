# Next slice: the unbounded loop and the return statement

Status: design note, not yet implemented. Written 2026-11-28 after the
assignment slice (exact 1407, wrong 0).

## The two shapes the reader still cannot state

```rust
loop {                       // an unbounded loop: no pattern, no iterator
    step();
    if done { break; }       // a break is a statement, not a tail
}

return value;                // an early return in the middle of a block
```

Both are language universals — Rust `loop`/`return`, TypeScript
`for (;;)`/`return`, Python `while True`/`return`. They are not Rust-specific
rules; they are the two statements every imperative fragment needs and the
clause grammar currently lacks.

## Why the clause grammar is the right home

A clause is a statement; a statement is a clause. The grammar already has:

```text
bind        let x = v;
stmt        s;
state       x = v;  (set)   xs.push(v);  (append)
retif       if c { return v; }
when        if c { … } else { … }
loop        for p in iter { … }
return      the tail
```

The missing rows are:

```text
loop [ … ]        an unbounded loop body, closed by `endloop`
returns v         a bare return inside a block (a statement, not the tail)
```

`returns v` already exists as a clause; the projection must decide whether it
is the block's tail or a statement. Rule: a `return` effect is a tail only at
the top level of the function body; inside a `loop`/`when` block it is an
early-return statement. The block already knows its depth (`build_sequence`'s
`scoped` flag), so this is one condition, not a new law.

## Counterfactuals

- **Would `break` need its own clause?** No. `break` and `continue` are
  statements with no value; the existing `stmt` clause restates them, and the
  emitter writes the raw text. They are already projectable as `then `break``.
  Only `return v` is special because it carries a value whose type the emitter
  checks.
- **Would an unbounded loop be a `while`?** No. `while c { … }` has a
  condition and is a different statement; it can wait. `loop { … }` has no
  condition at all, which is precisely why it needs the empty header.
- **Would `Stmt::Loop` with empty pattern/iter be a lie?** It is the same
  statement with no bound variable; the emitters choose `loop {` /
  `for (;;) {` / `while True:`. A separate `Stmt::Forever` would duplicate the
  body and the validation for no gain.
- **Does this hard-code Rust?** No: the clause is `loop [ … ]`, and each
  emitter picks its own eternal-loop spelling. The reader accepts `loop {`,
  which other languages spell differently, behind their own adapters.

## Falsifiers

- `loop { … }` with a `break` and a statement after the loop must compose;
  if the composer cannot place the `endloop`, it must decline, not guess.
- A `return` inside a loop must never be lowered as the function tail: the
  round trip evaluates samples, and a tail return would exit the loop early.
- The unbounded loop must not claim a body that contains a nested `match`
  (its arms are not clauses yet); that body stays refused by name.

## Order of work

1. `Stmt::Return { value }` (Rust/TS/Python), validated as one expression.
2. Projection: `returns v` inside a block → `Stmt::Return`; at top level →
   the tail. One `scoped` test.
3. Reader: `loop { … }` → `loop [ … ]` when every statement is a clause.
4. Measure the round trip; `wrong` must stay 0. Then snake `food_at`.
