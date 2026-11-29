# 0146 — The writer's form for a value conditional

**Status:** accepted, 2026-11-28.

## Question

Which spelling does the writer choose for `returns A when C; otherwise B` —
the value form (`if C { A } else { B }`), an early return
(`if C { return A; } B`), or, in TypeScript, a ternary?

## Evidence (both spellings measured)

```text
two-arm value law        value form   early return
  workspace corpus          3364        3359   (−5)

guard chain (>2 arms)    value form   early return
  workspace corpus          3364        3364   (no corpus body uses it)
  rust-tools clamp_page      exact       not exact
  oos-rust clamp             not exact   exact
  ⇒ one body each way: zero-sum on the out-of-sample set

out-of-sample form-only misses at the start:
  oos-rust clamp     early return
  oos-rust truncate  early return (when/otherwise path)
  oos-suite average  early return (when/otherwise path)
  oos-ts total       reduce((sum, x) => ...) vs the emitter's `a, b`
```

`total` is not a form decision at all: the lambda's parameter names are not
carried by the prose, so no emitter can recover them. That is a known loss,
like a comment, not a law gap.

## Decision

Keep the **value form** for both the two-arm law and the guard chain.

1. The two-arm early return loses five workspace bodies and gains nothing.
2. The chain early return trades `clamp` for `clamp_page`: no net, so the
   corpus form stands.
3. The TypeScript ternary is not adopted: `classNameFor` is one body of
   evidence and there is no TypeScript corpus to weigh it.

## Losers

- early return for the two-arm law: −5 workspace exact.
- early return for the guard chain: zero-sum (one body each way).
- the TypeScript ternary: not measured beyond one body.

## Falsifier

If a larger out-of-sample Rust set shows either spelling dominating by a
clear margin, flip the corresponding rule and re-measure the workspace.

## Note

Both spellings are lawful projections of the same effects. The sentence
carries the arms, not the form, so the writer picks one and the other is a
form-only miss by construction. That is not a defect to fix by adding laws;
it is a property of the representation.
