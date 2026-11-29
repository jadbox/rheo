# 0156 — The identity belongs to the fold law

**Status:** accepted. 2026-11-29.

## Question

Is the accumulator seed a constant of the emitter, or a fact the sentence
carries?

## Evidence

A real multi-file project (20 functions across three files) was read, blanked,
rewritten from its prose, and tested. Nineteen of twenty bodies came back
correct; `initials` did not:

```text
sentence  initials binds out to ""; for each word in words(text), adds
          word[0].toUpperCase() to out; returns out
emitted   words(text).map(...).reduce((a, b) => a + b, 0)
```

A string concatenation started from the numeric identity. The fold law knew
`0` and `1`; the emitter hardcoded them in three places.

## Decision

The identity is part of the fold: `0`, `1`, or `""`. It is carried on the
reduce effect, through `Body::Reduce` and the block pipeline's `Pipeline`
node, into the emitter. A seed that is not one of those literals refuses, so
the emitter never invents an identity the sentence did not state.

## Measured

```text
dogfood, tmpagent/report (3 files, 20 functions, own node tests)
  before   19 of 20 · 1 projection refusal
  after    20 of 20
TS/JS scan 96 exact · 24 refused (unchanged)
Rust corpus 3397 fast / 3402 full · wrong 0 · gate 47 s
```

## Loser

The emitter-side constants: three sites each assumed a numeric seed. Deleted;
the identity now has exactly one source.

## Falsifier

A fold whose seed is a non-literal expression (a unit value, an owned empty
vector) would refuse rather than read. That is the current boundary and it is
named, not silent.
