# 0181 — A reduction states its binders

**Status:** implemented.

## The problem

A TypeScript reduction is a closure, so it names its accumulator and its element:

```ts
return xs.reduce((sum, x) => sum + x, 0);
```

The reader stated the language-neutral mechanism — `` returns the sum of `xs` `` —
and the writer, having no names, invented `(a, b)`. The body re-emitted with
different binders: sound (consistent alpha-renaming, the body only uses them)
but not the source, and a tool that renames a user's variables is not exact.
Measured: 1 of 966 tmpagent TypeScript bodies (`oos-ts/src/lib.ts:total`).

The same holds for every language whose reduction is a closure (JS, C#, Kotlin,
Swift); a language with a builtin (`sum`, `.sum()`) names no binder and needs
none.

## The law

**A name the source wrote is a source fact.** When a reduction's sentence states
the binder pair, the IR carries it and a writer that must name a closure uses
it; a writer with a builtin ignores it. The clause is one suffix:

```
`total` returns the sum of `xs` with binders `sum` and `x`.
```

- The suffix is split **once**, at the sentence boundary, before any reduction
  parser reads the collection, so the whole-body, map+reduce, filter+map+reduce,
  and sequence-tail laws all see a clean span. It is attached to the `reduce`
  effect they produced.
- `Effect::binders` carries the pair as `accumulator and element` (empty when
  none). `Transform::binders` carries it into `Body::Reduce`, which the Block
  view already transports inside `Expr::Pipeline`.
- The pair is two identifiers. A tail that is not that shape leaves the
  collection whole, so a span that merely contains the words is not misread.
- The TypeScript writer uses the pair; the fallback `(a, b)` remains for a body
  read from a builtin.

## Why not the alternatives

- **Rename in the writer and call it canonical** (the previous state): it loses
  a source name the sentence could state. Rule 16's corollary requires a stated
  loser, and the loser was measurable and avoidable.
- **Only `(a, b)` reads as a sum, any other binder is a quoted span**: exact,
  but it loses the mechanism sentence for the most common source spelling and
  hard-codes the writer's own names in the reader.
- **A per-language binder field**: the roles (accumulator, element) are the
  fold's, not TypeScript's; one suffix serves every closure language.

## Falsifier

- `reduce((sum, x) => sum + x, 0)` reads, states the pair, and re-emits with
  `(sum, x)`; the `(a, b)` fallback still appears when the sentence names none.
- A Python `sum(xs)` / Rust `.sum()` round trip is unchanged (no binders).
- A malformed tail (`with binders `not a name` and `x``) stays part of the
  collection and refuses or quotes, never guesses.
- The 8 packages and the tmpagent sweeps do not regress.

## Measured

- tmpagent TypeScript: **966/966 exact, 954 byte-exact, 0 body refusals**
  (was 965/966, 953 byte-exact).
- 8 Python packages unchanged: **5725/5727 exact, 0 refused**.
- Rust corpus: **4376 exact, 0 wrong** (the corpus is this workspace's own
  functions, so it follows the code added).
