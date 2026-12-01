# 0151 — The remaining scan families are one structural gap

**Status:** re-ranked, not implemented. 2026-11-29.

## What was attempted

The largest remaining refusal, `a nested control branch is not the shape` (7),
needs the sentence grammar to nest a branch inside an arm. Two measurements
before building:

```text
reader   `if a { if b { x = 1 } else { x = 2 } } else { x = 3 }`
         → REFUSED  a nested control branch is not the shape

writer   `pick when `a` [when `b`, then `sets x to 1`; otherwise `sets x to 2`];
         otherwise `sets x to 3`; returns `x`.
         → refused  no declared mechanism cue
```

So both halves are missing: the projector has no bracket `when`, and the
reader has no rendering for a block arm. Building it means a `when`/`endwhen`
effect pair, nested frames in `build_sequence`, and a reader that renders an
arm as a clause sequence — the same composer seam as 0150, which measured
−21 bodies and was reverted.

## The re-ranking

The second family, `not one outcome expression` (7), is the *same* gap from
the other side: an arm whose body is statements plus a tail.

```rust
shallow_clone   if kind == KIND_ARC { increment_shared(self.data); ptr::read(self) }
                else { self.promote_to_shared(2); … }
write_str       if … { self.put_slice(s.as_bytes()); Ok(()) } else { Err(…) }
```

That is a block as an arm — exactly `Body::BranchTail` one level down. The two
largest families are not two laws; they are one missing structure: **a block
as an arm or a branch tail**.

The leftovers are smaller and already understood:

```text
else-if is not the shape (5)   the 0146 form trade (measured zero-sum)
not a single conditional (3)   value conditionals inside a binding or a tail
binding body (1), trailing steps (1)
```

## Landed instead

`code_reader::audit` now enumerates with `library_function_names`, the same
list `check` uses, so `map` no longer explains test functions or macro
templates the checker skips. This does not move exactness; it makes the two
verbs count one file alike, which is a precondition for trusting any refusal
histogram.

## The next real swing

A branch arm that is a block. One structure, two families (~14 refusals and
several form misses). The gate is the 52-file scan, and the previous two
composer prototypes both lost; this one needs a design that does not change
the emitted form of any body that is already exact. That is a decision to
make before code, not during it.
