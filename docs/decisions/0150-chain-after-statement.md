# 0150 — A value chain after a statement: provenance, not form

**Status:** analysed, not attempted. 2026-11-29.

## The finding from 0146's re-measurement

`ryu`'s `decimal_length9`:

```rust
debug_assert!(v < 1000000000);
if v >= 100000000 { 9 } else if v >= 10000000 { 8 } else { 1 }
```

The reader states it as `then `debug_assert!(…)`; returns `9` when `v >= …`;
…; otherwise `1`.` and the writer emits **early returns**, so the value-form
source is a form miss. The trace is unambiguous:

```text
kinds: ["stmt", "retif", "retif", …, "return"]
```

## Why the form toggle could not reach it

The same `retif` effect kind is produced by two different sentences:

```text
returns `9` when `v >= 100`        a value arm
when `v >= 100`, then `return 9`   an early return
```

The projection loses the distinction, so the writer cannot choose the form the
source used. 0146's claim that "the sentence carries the arms, not the form" is
true for a *standalone* chain and false inside a sequence: there the sentence
distinguishes them and the effect kind does not.

## What the law needs

1. **Provenance in the effect.** `returns V when C` inside a sequence is a
   value arm (`if_value`), not `retif`. `when C, then `return V`` stays
   `retif`.
2. **A branch tail on a statement sequence.** `Body::Sequence` carries
   `tail: Option<String>`; a value chain is a *branch*, not a string. Either
   the tail becomes a `Tail::Branch` all the way through the emitters, or the
   sequence gains a `tail_branch` field.

Both are structural. The previous composer attempts (the block-statement and
quoted-while seams) cost bodies each time; this one must be prototyped and
measured on the 52-file scan before it is believed.

## The measured stakes

52 real files: 657 exact, 60 not exact. The value-chain-after-a-statement
shape is a subset of the 60; `decimal_length9`/`decimal_length17` are two
named cases. A prototype's gate is the scan's exact count, not the workspace's.

## The next refusal family, measured

`not a single conditional` (9) and `a nested control branch is not the shape`
(7) are, in the sampled cases, **nested conditionals** and **empty bodies**:

```text
single_char_width     if c < '\u{7F}' { if c >= '\u{20}' { … } … }
d2d                   let (e2, m2) = if … { ( … ) } else { ( … ) };
truncate              if len < self.len { if … { … } }
static_drop           an empty body (comment only)
```

Both need grammar the sentence does not have: nested `when` arms for the
first, and a `does nothing` clause for the second. Neither is one table row.

## Prototype result (2026-11-29): refuted

The law was built: a `retval` effect for the postfix value arm, a
`Body::BranchTail { stmts, arms, otherwise }`, and emitters in Rust (TS and
Python refuse the shape by name). Measured:

```text
                       before   after
workspace round trip   3387     3366      (−21 exact)
52-file scan exact      657      656      (−1, +5 refusals)
```

It loses on both metrics, so it was reverted. (The tree is clean; the corpus
is back at 3387.)

### Why the premise was wrong

The reader normalizes *both* source forms to the same postfix clause:

```text
if c { return V; }      →  returns `V` when `c`
if c { V } else { W }   →  returns `V` when `c`; otherwise `W`
```

So the clause form is not the source form. Giving the *clause* provenance
inside a sequence only moves the guess: the 21 lost workspace bodies are
early-return sources whose sentence is the postfix form, re-emitted as value
chains. This is 0146's claim restated with evidence: the sentence carries the
arms, not the form, and the writer must choose one form for both.

### What would be needed (and is not worth it)

A reader that preserves the source's form would have to state it — e.g.
`returns `V` when `c` (early)` vs a different spelling — which changes the
contract for every conditional sentence. That is a new decision, not a
composer fix, and the measured trade is zero-sum in both directions on the
real set. Closed.
