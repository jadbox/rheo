# 0231 — Propositional quote and glossary refinement

**Status:** Accepted (2026-12-20).

## Source

V8.5 quality pass on the two propositional boundary defects left in decisions
0229 and 0230: a spaced possessive inside a quoted clause broke the outer
frame scan, and a one-word fragment attested by another sentence tied a long
attested disjunct.

## Law

1. **One apostrophe predicate.** A spaced possessive suffix (`children 's`) is
   an apostrophe for both `sentences` and `positions_outside_quotes`; it never
   opens or closes a quote.
2. **Glossary coverage score.** Disjunction candidates score
   `(attested_sides, attested_clause_chars)`: maximize attested sides, then
   total normalized clause length. A short substring match cannot tie a fully
   attested side; unresolved ties still refuse.

## Evidence

- `propositional::tests::spaced_possessive_inside_quotes_preserves_outer_frame_boundary`
- `propositional::tests::glossary_prefers_longer_attested_clause_over_short_fragment`
- `cargo test -p rheo-reason --lib propositional` **21 passed**;
  `cargo test -p rheo-reason --lib` **975 passed**; clippy `-D warnings` clean.
- JustLogic **1040/1050** (was 1037), 4 wrong definite (same generator
  artifacts), 1 wrong uncertain, 5 refused.
- FOLIO **101/204**, 0 wrong definite, 81 uncertain, 22 refused.

## Falsifiers

- `cargo test -p rheo-reason --lib propositional`
- JustLogic and FOLIO keep 0 wrong definite and the same denominator.
