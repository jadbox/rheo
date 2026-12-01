# 0164 — A conditional tail is a value with a stated form

**Status:** accepted; implementation pending (the reader form and the shared
`Expr` are the work).

## Context

A body that ends in a conditional has two source spellings:

```python
if step <= 0:            return 2 if step > 0 else 1
    return 0
return 1 + f(step)
```

The reader states both as `returns 0 when step <= 0; otherwise 1 + f(step)`.
`sequence_body` then stringifies that tail with `chain_expression`, which
spells Rust (`if c { a } else { b }`), and the Python emitter prints the
string verbatim:

```
return if step <= 0 { 0 } else { 1 + f(step) }
```

That is invalid Python, and it is not refused — `check` reports `not exact`.
A docstring makes the body a sequence, so the common docstring-plus-early-return
function hits it. The scout measured it on a real package (`restock_depth`).

## Decision

1. **The form is part of the sentence.** The reader records the source's
   spelling in `Effect.form`: `branch` for a body-level `if` whose arms return,
   `ternary` for a conditional expression. A sentence with no form refuses; the
   writer never picks one.
2. **The shared tail is a value, not a spelling.** `Body::Sequence.tail` and
   `Block`'s tail carry a structured conditional (`Expr::Conditional { arms,
   default, form }`), not a string in one language's syntax. `Block` already
   has `Tail::Branch`; the expression row is its value form.
3. **Each emitter spells the stated form.** TypeScript `c ? a : b`; Rust
   `if c { a } else { b }`; Python `a if c else b` for `ternary`, and
   `if c:` / `return a` / `return b` for `branch`.

## Losers

- **Print `chain_expression` everywhere** (today): invalid Python; the shared
  IR carries Rust punctuation.
- **Always write the ternary**: valid, but the branch source is not
  byte-exact and the source form is lost, against the form law.
- **Refuse every conditional tail**: sound, but drops the most common Python
  early-return body.

## Falsifier

A Python function with a docstring and an early-return branch is byte-exact;
the same function written as a ternary is byte-exact; a sentence whose form is
not stated (or is not one of the two) refuses by name. A TypeScript or Rust
body that already round-trips keeps its form.

## Boundary

`Effect.form` is set by the reader (Python/Rust/TypeScript), the projector
carries it, `Expr::Conditional` lives in `block.rs`, and only the emitter
spells it. No per-language branch in the shared law.
