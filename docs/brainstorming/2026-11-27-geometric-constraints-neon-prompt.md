# Neon prompt — geometric representation of constraints

Date: 2026-11-27
Model: gemini-4-neon, mode plan
Advisory only. Any claim must be reproduced in a local fixture or gate before it
is called evidence.

## Files to read

- `docs/whitepaper.md` (laws; §9 records the R5 falsification)
- `docs/philosophy.md` (the inherited ontology)
- `docs/testing.md` (corpus and gate plan)
- `docs/decisions/0004-geometric-bridge-falsified.md` (the measured result)
- `../dzog3d/docs/brainstorming.md` (the argument method)
- `docs/decisions/0140-one-answer-path.md` (not the topic; context only)

## Measured result (R5, deleted)

A feature-gated PGA bridge was implemented for `inside`, `left_of`, `before`,
`occludes`, and `distance`, using `rheo-algebra` `Pga3` rotors/translators and
`Line3`, against direct numeric formulas.

- parity and associativity passed; degenerate cases refused; no NaN;
- `inside`, 100k points: PGA 341 µs vs numeric 158 µs (2.2× slower);
- transport, 20k planes: PGA 10.70 ms vs numeric 39.96 µs (~268× slower);
- the wrapper was not materially simpler; the feature was removed.

The project's standing position:

1. The symbolic stratum is the engine. A symbolic rule never needs a blade.
2. Entailment is a category (proof DAG/free category), not a groupoid.
3. Unification is syntactic. PGA meet/join is for geometric constraints, not
   rule matching.
4. Conjunction is commutative and idempotent (`A ∧ A = A`); the Clifford
   geometric product is neither (`v v = |v|²`), so a clause cannot be a blade
   without changing the algebra.
5. No embeddings or similarity in the answer path: identity is provenance.
6. Every claim needs a proof story; a missing support refuses.

## The thesis to test

A user argues: all rules are in relation to each other; that relation is a
Clifford geometry of reflections, rotations, and translations **of logics** (not
merely of objects). In the Bohm/Hiley ontology the ground is the holomovement
and all things are geometric constraints.

## Questions (two, hard)

1. Is there a formally sound construction in which **constraints** (not
   clauses) are represented as Clifford/PGA elements such that a symbolic fold
   cannot express an answer the geometric representation can, **with a proof
   object**? Be exact: what is the vector space, what is the quadratic form and
   where does its metric come from, what is the product, and what does a
   derivation correspond to? If no such construction exists, say which step is
   impossible and why (idempotence, signature, non-associativity, lack of a
   canonical metric, or another reason).

2. Given R5, what is the smallest **measured** corpus and adapter that would
   confirm or falsify the construction in (1)? Give concrete predicates,
   fixtures, the metric to report (exactness, 0 wrong, p50/p95/p99, peak RSS),
   and the falsifier. The adapter may be a domain layer; it may not put an LLM
   or an embedding in the answer path.

## Constraints on the answer

- No citation without a primary source; mark any unverified claim.
- Distinguish (a) a representation change, (b) a new inference law, (c) a
  domain adapter. The project admits (c) only with a measured win and a proof
  story; (b) requires a law, not a metaphor.
- If the honest answer is "the symbolic fold is the right algebra and geometry
  belongs to the constraint domain", say so plainly.
