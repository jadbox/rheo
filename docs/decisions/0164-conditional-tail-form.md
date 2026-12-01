# 0164 — A conditional tail is a branch, not a string

**Status:** accepted; implementation pending (shared `Expr` row, reader tail,
three emitters).

## Context

Two Python spellings are measured:

```python
return 2 if n > 0 else 1              # quoted value: exact today
if n > 0: return 0                    # a branch: invalid output today
return 1 + f(n)
```

The ternary is read as one quoted value (`returns `2 if n > 0 else 1``) and
round-trips byte-exact; it needs no new law. The **branch** is read as the
guard chain `returns 0 when n > 0; otherwise 1 + f(n)`. When a statement
precedes it (a docstring is the common one), `sequence_body` stringifies the
tail with `chain_expression`, which spells Rust, and the Python emitter prints:

```
return if n > 0 { 0 } else { 1 + f(n) }
```

Invalid Python, reported as `not exact`. The scout measured it on a real
package (`restock_depth` with a docstring).

## Decision

1. **The guard-chain sentence *is* the branch form.** The ternary is already a
   quoted value, so a sentence `returns a when c; otherwise b` is unambiguous:
   the source is the branch, and the writer must emit the branch. No new form
   flag is needed; inventing one would have no reader.
2. **The tail is structured.** `Body::Sequence.tail` carries a branch value
   (`Expr::Branch { arms, default }`, the value twin of `Block`'s
   `Tail::Branch`), never a string in one language's syntax.
3. **The emitter spells the branch.** Python at a tail position writes the
   early-return statements (`if c:` / `return a` / `return b`); Rust and
   TypeScript write the branch expression they already use. The choice is the
   adapter's syntax, not the engine's.

## Losers

- **Keep `chain_expression` as a string tail** (today): Rust punctuation in
  shared IR, invalid Python, `not exact`.
- **Add a `ternary` form**: no reader produces it (the ternary is quoted);
  dead vocabulary.
- **Refuse every branch tail**: sound, but drops the ordinary Python
  docstring-plus-early-return body.

## Falsifier

A Python function with a docstring and an early-return branch is byte-exact; a
Rust or TypeScript branch tail that round-trips today keeps its bytes; a
quoted ternary stays exact. If any of the three regresses, the shape is not
yet one law.

## Boundary

`Expr::Branch` lives in `block.rs` (next to `Expr::Binary`/`Pipeline`); the
projector builds it from the guard effects; each emitter spells it. No
per-language branch in the shared law.
