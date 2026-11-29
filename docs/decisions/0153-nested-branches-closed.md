# 0153 — Nested branches: closed for now

**Status:** three attempts, three losses. 2026-11-29.

Nested `when` arms (a branch whose arm is itself a conditional) are the last
large reading family: 7 refusals on the 67-file scan, and the source of the
`not one outcome expression` and `not a single conditional` remainder.

## Measured attempts

```text
1  blanket bracket    workspace 3395 → 3172 (−223)   reverted
2  narrowed bracket   workspace 3395 → 3345 (−50)    reverted
3  `nested [ … ]`     workspace 3395 → 3176 (−219)   reverted
```

Each attempt rendered nested arms correctly on a fixture and then changed the
form of ordinary branch arms in the corpus, because the arm sentence is what
the writer re-emits. The bracket (or keyword) is not the problem: the *arm
path* is shared, so any new spelling on it moves every arm that already has
one.

## What a future design must do

Give a nested branch a body that never enters the arm sentence: e.g. a
`Stmt::When` nested directly in `then` via a new effect pair, with the reader
emitting the inner branch as a *separate clause run* and the projector
building the frame without reusing `when c, X`. That is a block-IR change,
not a clause spelling, and it must be measured on the scan before the
workspace.

## Until then

The family is out of scope. The reading path's remaining refusals are the
composer; time is better spent where gains are additive (the TypeScript
adapter, the translator rows that have clauses).
