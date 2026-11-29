# 0148 — `mut` stays in the sentence

**Status:** refused, measured. 2026-11-29.

## Proposal

Drop the leading `mut` from the binding clause:

```text
`skip` binds `index` to `0`; while …      (was: binds `mut index`)
```

The writer would derive `mut` from whether the body rebinds or mutates the
name, exactly as the TypeScript writer derives `const`/`let`. The argument is
sound in principle: mutability is a projection detail, and `mut` is the only
Rust keyword left in the sentence.

## Measurement

Three derivations were built and run against the workspace corpus
(`wrong` counts bodies that do not compile, from the probe gate):

```text
derivation                         exact          wrong
------------------------------------------------------------
baseline (`mut` in the sentence)   3375            0
naive: scan every store's text     2707           many
precise: statement-level places    3076           38
over-approximate quoted blocks     2965           29
```

`wrong` never reached zero. The misses are mutations that no statement
scanner can see:

* a receiver call inside a guard condition — `if seen.insert(token) { … }`;
* an indexed or deref write inside a quoted block — `*counts.entry(k) += 1`;
* `text_lines.next()` as a `match` scrutinee.

To be sound the writer must decide whether a receiver call takes `&mut self`
(`insert`, `next`, `sort`) or `&self` (`len`, `get`, `display`). That is the
borrow checker, not a sentence law. Over-approximating (`mut` on every
receiver) drives exactness down toward the naive reading and still misses
conditions unless it also scans them.

## Decision

`mut` stays. It is the minimal sound carrier of a fact the writer cannot
derive from a sentence whose body is partly quoted. The prose cost is one
word; the alternative is a writer that guesses at borrows.

## Revisit

The condition is the same one that blocks the rest of the work: quoted blocks.
When the IR sees every statement of every binding's body, the derivation is
exact and `mut` can leave the sentence. Until then, 0148 is closed.
