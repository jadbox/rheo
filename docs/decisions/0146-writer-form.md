# 0146 — The writer's form for a value conditional

**Status:** accepted, 2026-11-28.

## Question

Which spelling does the writer choose for `returns A when C; otherwise B` —
the value form (`if C { A } else { B }`), an early return (`if C { return A; } B`),
or, in TypeScript, a ternary?

## Evidence

```text
workspace corpus, two-arm value law:
  value form        3364 exact
  early return      3359 exact   (−5)

workspace corpus, guard chain (>2 arms):
  value form        3364
  early return      3364          (no corpus body uses this law)

out-of-sample, the four form-only misses:
  oos-rust clamp      early return; fixed by the chain change
  oos-rust truncate   early return; goes through when/otherwise
  oos-suite average   early return; goes through when/otherwise
  oos-ts total        reduce((sum, x) => ...) vs the emitter's `a, b`
```

The sentence carries the arms, not the spelling. `total` is a different loss:
the lambda's parameter names are not in the prose at all, so no emitter can
recover them.

## Constraints

- one law, many projections: the choice may differ per adapter, but the IR
  keeps one effect;
- no corpus regression: exact must not fall;
- the out-of-sample set is evidence, not a target to fit.

## Decision

1. A two-arm value conditional keeps the **value form**. It is the corpus's
   majority by five bodies; the early-return spelling lost that measurement.
2. A guard chain emits **early returns**. It is corpus-neutral (nothing in the
   workspace uses the law) and it makes `clamp` round-trip out of sample.
3. The TypeScript ternary is **not adopted**. `classNameFor` is one body of
   evidence and there is no TypeScript corpus to weigh it; it stays a
   form-only miss.

## Loser

The early-return spelling for the two-arm law: −5 workspace exact, +0 out of
sample. Recorded so it is not re-proposed as a style preference.

## Falsifier

If a larger out-of-sample Rust set shows two-arm conditionals written as early
returns more often than as values, flip rule 1 and re-measure both corpora.

## Note

The form question is not about intelligence: both spellings are lawful
projections of the same effects. The measurement decides which one the writer
should prefer, and the loser stays documented.
