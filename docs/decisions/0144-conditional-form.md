# 0144 — The conditional form cannot be carried without a deliberate trade

Status: measured, not landed. Ten attempts, all reverted.

## The shape

```rust
// early-return source
pub fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { return a.max(1); } gcd(b, a % b)
}

// value source
pub fn sign(x: i64) -> i64 {
    if x < 0 { -1 } else { 1 }
}
```

Both explain as `returns A when C; otherwise B` today. The projection turns
that sentence into a value-form body, so the early-return source is never
reproduced.

## What was tried and measured (scoped corpus, baseline 2515)

| change | exact |
|---|---|
| emitter value form only (earlier turns) | neutral |
| reader prefix sentence alone | 2488 |
| projection: `when_returns_chain` emits retif + tail | 2513 |
| projection + reader prefix sentence | 2498 |

The prefix sentence *is* producible: `write` on a scratch function yields
`if c { return 1; } 2`. It is simply not more exact on this corpus.

## The root cause

```text
the only channel from reader to projection is the sentence string
two source forms (early-return, value) map to one sentence
the corpus contains both, in comparable numbers
therefore any sentence change trades one set of bodies for the other:
  +gcd-style exact, −sign-style exact, net ≤ 0 on this corpus
```

An IR form bit does not help by itself: something must set it, and the only
thing available at projection time is the sentence.

## The lawful options

1. **Two sentences, not one.** The reader states which form it read
   (`when C, returns A; otherwise B` vs `returns A when C; otherwise B`) and the
   projection emits accordingly. This is what the measurements above did; it
   needs the corpus to be accepted as mixed, i.e. the trade must be accepted
   only if the net is positive. It was not, on this corpus.
2. **No form, one emission, better sentence.** Quote the whole conditional as
   one value span (`returns `(if c { a } else { b })``?) — a copy, which the
   project's rules forbid as a substitute for a law.
3. **Defer.** Record the shape as outside the fragment until a corpus where the
   early-return form dominates makes the trade positive and measurable.

## Decision

Option 3, deferred, with the measurements recorded. The falsifiers
(`numeric.rs:gcd`, the ratio sites, `sign` as the control) stay named so the
trade can be re-measured if the corpus changes.

## Re-measured 2026-11-28 (emitter side)

The sentence is the same either way; the question is which form the writer
emits for a guard chain that ends in a tail. Emitting the value form
(`if c { a } else { b }`) for every all-`ReturnIf` sequence with a tail moved
scoped exact 3243 -> 3224 (−19), wrong 0, gate not taken. Reverted.

The corpus prefers early returns; the sentence still cannot carry the form.
Option 3 stands. The class is now measured as shape, not trivia:
of 40 post-fix windows, ~7 were this seam, 31 were comments (fixed by
decision 0145) and 7 were compound updates (fixed, +79).
