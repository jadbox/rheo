# 0164 — A branch's form is its clause: value chain or bracket

**Status:** implemented (2026-12-01). Supersedes the draft's `Expr::Branch`; the
clause choice already carries the form.

## Context

The same sentence can describe two source forms:

```rust
if y > 0 { 1 } else { 2 }          // an expression
```
```python
if n > 0: return 2.5               // a statement branch
return 1.5
```

Both readers once stated `returns 1 when c; otherwise 2`. That is the
**expression** form. In a clause sequence, `sequence_body` lowers it to a
Rust-shaped tail (`if c { 1 } else { 2 }`), which is exact for Rust and
invalid Python. With a docstring (a preceding statement), a Python function
emitted `return if c { 0 } else { … }` and `check` said `not exact`.

A ternary is not this case: Python's `2 if c else 1` is read as a quoted
value and is already byte-exact.

## Decision

**The form is the clause, not a new IR node.**

- The value chain `returns a when c; otherwise b` is the **expression** form.
  A reader whose source is an expression (Rust's `if` value) states it; the
  shared chain tail spells it in the emitter's own syntax.
- The bracket `when c [returns a]; returns b` is the **statement** form. A
  reader whose source is a statement (Python's early return) states it when the
  branch follows a preceding clause; the sequence builder already turns it into
  a `ReturnIf` and a tail, and every emitter spells that.
- A **whole-body** Python guard keeps the chain spelling: the whole-sentence
  law reads it as the branch and round-trips it exactly, so the concise
  explanation survives.

No `Expr::Branch` and no new body variant: the clause grammar already had both
spellings, and the projector already builds a guard/return sequence from the
bracket. The bug was a reader choosing the expression spelling for a statement.

## Losers

- **Keep the chain for every Python guard**: a docstring turns it into a
  shared expression tail, and Python emits Rust braces (invalid).
- **Add `Expr::Branch`**: a new IR node for a distinction the clause already
  carries; the draft proposed it before the clause was checked.
- **Bracket every guard, including a whole-body one**: exact, but it replaces
  the readable `returns a when c; otherwise b` with statement syntax for no
  gain.

## Falsifier

- A Python function with a docstring and an early return checks
  **byte-exact**; the no-docstring guard stays exact.
- A Rust `let` + `if/else` value stays **byte-exact** (the chain form).
- An `elif` chain after a docstring emits valid Python; it is **not** exact
  (the writer spells `elif` as `if`), a named form gap for the next pass.

## Boundary

The reader states the form; the shared sequence law and the emitters are
unchanged. No per-language branch in the engine.
