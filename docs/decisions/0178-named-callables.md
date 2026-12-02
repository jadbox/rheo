# 0178 — A callable's name is its binding site

**Status:** accepted (implemented 2026-12-02; measurement in `tasks.md`).

## The problem

Fifty-six of the sixty-one refusals in `tmpagent` are callables with no declared
name: a callback passed to a call whose first argument is a label.

```ts
test("label", () => { assert.equal(label("a"), "first"); });
bench("parse", () => { parse(text); });
suite.add("encode", () => { encode(value); });
```

The file names functions but every read yields nothing, so the report is
`the file names functions but none was read`. Three frameworks, one relation.
Law 15 says *a name the tool prints is a name it accepts*; the callable has no
identifier to print.

## Decision

**A callable bound at a call argument takes its owner from the binding site:
`callee("label")`.** The identity is the callee and the label literal, both the
source's own spelling; the span is the literal and the body. `explain` and
`check` accept exactly that string. The name is a *label*, not an identifier: it
may contain spaces and quotes, and it is printed with the source's own quotes.

- A `describe("group", () => { … })` is the same law and nests: its body holds
  further named callables, each owned by its own call.
- A repeated `(callee, label)` in one file is qualified by the call's line,
  `callee("label")@12`. A bare duplicate is ambiguous and refuses by name rather
  than silently binding the later body.
- A callable with no string-literal label (`xs.map(x => …)`) is not a named
  body: it stays an expression in its enclosing body.
- The writer re-emits the **call**: the original arguments in order, the
  callback's parameters and body re-indented. The name is never written into the
  source; it is the span's label.
- `check` re-reads the emitted call and compares its sentence with the source's.

## Why not the alternatives

- **A synthetic name** (`callback@12`, `<arrow>`) is a name the source does not
  print. It satisfies the letter of law 15 and fails its reason: provenance. A
  user cannot find `callback@12` in the file.
- **A framework list** (`node:test`, `bun:test`, `tinybench`) is three spellings
  of one relation; a fourth framework would need a table row. The law is the
  call shape, not the callee's name.
- **One body per file** loses every callable after the first.

## Boundary

The relation is *a call with a string-literal argument and a function or arrow
argument*. It does not require the label to be first if the language has a
named-argument form; the adapter states which argument is the label. A callback
whose body is not a block or an expression arrow (a class method reference, a
bound method, a generator) refuses by name. The name is not an entity id: it
never appears in a claim, an inference, or a ledger row outside its file.

## The companion shape

A bodyless declaration (`export function f(x: T): U` in a `.d.ts`) is a
**contract row**, not a body: the checker lists the signature and never
re-emits it. That is a separate, smaller law; it is not folded into this one.

## Falsifier

- Two identical labels in one file resolve to two distinct bodies, or the second
  refuses by name; neither is silently dropped.
- A callback with no literal label is not registered as a body.
- The emitted call keeps its argument order and its label's quotes.
- A file that reads no body still refuses (a zero is not a pass).

## Acceptance

The fifty-six files read their callbacks under `callee("label")`; the reader
never invents an identifier; the three frameworks are exercised by one law; the
gold corpora and the Rust/Python adapters are unchanged.

## Implementation sketch

One pass in the adapter that owns the syntax: find call expressions whose label
argument is a string literal and whose body argument is a function or arrow;
register each under `callee("label")` (line-qualified on a duplicate); explain
the body with the existing clause grammar. The writer emits the call from the
same span. TypeScript and JavaScript are one language; Python's module-level
lambda and Rust's anonymous items have no instance in the corpus and stay out
until one appears.

**The adapter's statement about the callee word.** A callee is the source's
receiver root and the property the call is made through
(`suite` + `add` → `suite.add`). A fluent chain is one receiver, so
`bench.add('x', …).add('y', …)` names both calls `bench.add(…)`; the
intermediate call does not enter the name. A computed member (`obj[key]`) has no
stable spelling and is not named. The label is argument one: TypeScript and
JavaScript have no named arguments. A statement-level call's function-literal
arguments are scanned even when the call itself is not named (a `describe` with
a template label), and a module-level `for`/`if`/`try` body is still a statement
scope; a function body that is not a group is not scanned. A repeat that
survives the line qualifier (two calls on one line) is reported by name, never
bound to one site.
