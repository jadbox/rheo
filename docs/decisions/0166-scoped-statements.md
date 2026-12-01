# 0166 — A scoped statement is a clause with a block

**Status:** accepted design; implementation pending. `with` and a statement
`try` are the first two projections.

## Context

```python
def load(path: str) -> dict:
    with open(path) as handle:
        return json.load(handle)
```

`check` refuses: `a Python control statement is not the shape: with …`. A
`try` whose body assigns rather than returns refuses the same way. Both are
ordinary daily Python (file I/O, parsing); the value forms (`try: return a
except E: return b`, a returned expression) already read.

The clause grammar has blocks for branches and loops, but no **scope**: a
statement that opens a resource (or a recovery region), runs a block, and
closes. Quoting the block would lose the binding and the header; the writer
must state the scope, not reprint a string.

## Decision

A scoped statement is a clause with a block, in the same statement tree as
`When` and `While`:

- **`Stmt::With { resource, binder, body }`** — a binding whose lifetime is the
  block. The reader states `with `<resource>` as `binder` [clauses]`; the
  adapter spells it (Python `with … as …:`, TypeScript `using`/`await using`
  where the resource is disposable, Rust a guard binding if it has one), and an
  adapter with no spelling refuses by name.
- **`Stmt::Try { attempt, error, fallback }`** — a recovery region whose bodies
  are statement lists, not just values. It is the statement twin of the
  existing `Body::Recover`; the value form stays for `try: return a`.
- The bracketed body is the clause grammar's existing block form, so nesting,
  indentation, and the writer's `{ … }`/`:` spelling are already one law.

The sentence's operands are code spans (`open(path)`, `ValueError`), so the
scope carries the source's own text; the writer emits the header verbatim and
re-indents the body.

## Losers

- **Quote the block** (`then `with …:``): the binding is lost, the writer
  reprints a string, and `check` cannot verify the body.
- **Treat `with` as a `bind` + block** with no scope marker: the writer would
  emit `handle = open(path)` and drop the context manager's exit — a semantic
  change, refused.
- **A Python-only `with` law in the engine**: the scope is general (a binding
  with a lifetime and a release); the spelling is the adapter's.

## Falsifier

`load`/`save` in the probe are byte-exact; a `try` with an assignment is
exact; a Rust or TypeScript request that uses `with` refuses by name; the
corpus keeps refused_synth 0 and wrong 0.

## Boundary

`Stmt` gains the two variants in `block.rs`; the clause grammar reads the two
clauses; each adapter spells them. No new parsing path, no quoted fallback.
