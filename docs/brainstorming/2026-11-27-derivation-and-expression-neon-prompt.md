# Neon prompt — derivation law and expression representation

Date: 2026-11-27
Model: gemini-4-neon, mode plan
Advisory only. Any claim must be reproduced in a local fixture or gate before it
is called evidence.

## Files to read

- `docs/whitepaper.md` (laws; the shared effect/contract IR)
- `docs/philosophy.md` (the inherited ontology)
- `docs/testing.md` (corpus and gate plan)
- `tasks.md` (current measured state and priorities)
- `experiments/compaction/2026-11-26-experiment.md` (the last three measured
  experiments: quoted expressions, `eval`, idempotent classification)
- `crates/rheo-reason/tests/round_trip.rs` (the production funnel)
- `crates/rheo-reason/src/spec.rs` (`Spec`, `Effect`, `project_prose`,
  `synth_with`, `render_prose`)
- `crates/rheo-reason/src/code_prose.rs` (the one body explainer)
- `../dzog3d/docs/brainstorming.md` (the argument method)

## Measured state (2026-11-27)

- Prose consistency: 108/200 REFUTES, 0 false positives.
- Code→prose workspace scan: 1105 exact, 4027 refused, 0 wrong. Every
  backticked part must occur in the body (whitespace-insensitive).
- Production round trip: `exact=8 idempotent=8 derived=0 compiled=5
  refused_explain=3014 refused_spec=185 refused_synth=491 wrong=0`.
  The funnel: explain a workspace body → `project_prose` → `synth_with` with the
  declared signature → if the synthesized body differs, evaluate both on a
  sample grid and require equal values; an equal body is counted **idempotent**;
  a disagreement is a **wrong**.
- `exact` counts idempotent + derived. There is no derived body yet.
- The `eval` effect carries a whole-body call. A synthesized call must stand
  alone in an isolated crate: a method on the function's own parameter with
  literal arguments. `self::number(...)` and `trim_matches(|ch| ...)` refuse.
- Quoted expressions are data: `normalize_prose` keeps punctuation inside
  backticks, so `text.replace('_', "-")` survives the translator.

## The two questions (hard; answer both, in this order)

1. **Name one derivation law that produces a *different* equivalent body.**
   The funnel's `derived` count is 0; `exact=8` is idempotent recomposition.
   Give the smallest law that changes the body, for example tail forwarding
   (`let y = E; y` → `E`), inlining a single-use binding into a tail, or
   loop → iterator. For the law you choose, state precisely:
   (a) the effect(s) it adds to the `Spec` and the synthesis it performs;
   (b) the proof obligation — what the evaluator sample grid, the compiler, or
       a test checks, and what is *not* proved (purity, evaluation order);
   (c) the cases it must refuse, and why (side effects, multiple uses,
       evaluation order, non-`i64` types);
   (d) how many of the current `refused_synth=491` and `refused_spec=185`
       rows it could move, and the pass/fail number for one day of work
       (`derived > 0`, `wrong = 0`).
   If no such law can be sound within the "one execution model" rule, say
   exactly which soundness step fails.

2. **Should an expression be a closed term algebra in the `Spec`, or should the
   engine refuse expressions outside literals?** Today a call is carried as one
   opaque `eval` effect, a bind carries its expression as a string, and the
   quoted-expression law preserves it. Decide between:
   (a) a **closed term grammar** (terms, not Rust): give the minimal grammar,
       how spans/provenance attach, how `project_prose` stays a closed lexicon
       rather than a Rust parser, and how `synth` emits code from terms;
   (b) **refusal**: state the boundary and the measurable cost in rows.
   For either answer, give one experiment that decides it, with a pass/fail
   number and the gate it runs under (`wrong = 0`; `derived > 0` or a named
   coverage rise).

## Constraints on the answer

- Two questions only. Answer both; do not broaden into a redesign.
- Use the project's vocabulary: observed, inferred, exact, idempotent, derived,
  refused, wrong.
- A proposal without a falsifier is not an answer.
- If a premise here is false, say which and why first.
