# 0018 — Stratified negation-as-failure

**Status:** Accepted (R1, 2026-11-21).
**Context:** Strong negation in facts (`!p(...)`) was implemented, but rule
bodies refused `!p(...)`. The parser and reasoner now support stratified
negation-as-failure with explicit validation.

## Syntax and safety

- A rule body may contain `!p(...)`; a rule head must be positive.
- Every negative variable must be bound by a **positive** body literal.
- A rule body needs at least one positive literal.
- Strong negation in facts remains a separate, explicit contradiction
  mechanism.
- `alias` terms still refuse predicates, arities, variables, and negations.

## Stratification

Assign the least predicate strata from the rule graph:

- positive body edge: `stratum(head) >= stratum(body)`;
- negative body edge: `stratum(head) > stratum(body)`.

Relax the edges to a fixpoint. A graph that still grows after `n` passes has a
negative dependency cycle and is refused with the predicates named. A positive
cycle is allowed (all its predicates share a stratum).

## Evaluation

Strata run in increasing order. A stratum's rules read:

- observed seeds and all lower-stratum facts;
- positive facts derived earlier in the same stratum;
- negative literals only against the **completed lower strata**.

A negative literal holds only when its positive atom has no support in the
processed complex. The derived interval is the positive premises' intersection;
absence is global to the complex, not an interval complement. This is sound and
conservative; interval-local NAF is future work. A negative absence does not
raise the tier: the head remains `Inferred` (or `Predicted` from a positive
premise).

Unit rules fire once inside their stratum, so a negative literal never sees an
incomplete lower stratum. Retraction and branches use the same strata; the local
retraction path processes affected rules stratum by stratum.

## Certificate

`.rheom` rules may carry negative body atoms. The proof node stores only the
positive premises. The independent checker:

1. validates stratification;
2. expects `premise_count = positive_body_literal_count`;
3. re-checks each negative literal against the final complex (the atom must be
   absent).

## Evidence

`tests/negation.rs`:

- fail-closed negation and the proof without the blocked premise;
- negative dependency cycles (`p -> !r -> p`, `p -> !p`) rejected;
- unsafe negative variables and bodies without a positive literal rejected;
- lower-stratum ordering (`q` waits for `p`);
- retraction, branch, and `.rheom` round-trip with absence checking.

CLI evidence:

```text
$ rheo-llm tests/gold/naf-cycle.rhl
rheo-llm: negative dependency cycle among: p, r
exit=3
$ rheo-llm examples/strata.rhl
allowed(alice)  [inferred by rule #0 @src("allowed") valid @src("users")..]
  user(alice)  [observed @src("users")]
allowed(bob)  [unknown]
  missing: allowed(bob)
exit=1
```

## Falsifiers

- A negative cycle accepted.
- A negative literal evaluated before its lower stratum is complete.
- A negative variable not bound by a positive literal.
- A `Predicted`/`Observed` upgrade caused by an absence.
- A `.rheom` certificate accepted while the positive atom is present.

## Consequences

- Stratified negation-as-failure is met; the parser no longer refuses it.
- `0027` later requires an explicit `closed predicate/arity.` for every negative
  rule body; absence is no longer inferred by default.
- Negative heads remain refused; aggregates and defaults remain out of scope.
- R3.2b was measured here; `0024` later implements it for monotone assumptions.
- The Dzogchen corpus remains parked.
