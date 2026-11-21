# 0029 — Hypothesis and prediction are different labels

**Status:** Accepted (provenance gate, 2026-11-21).
**Context:** A branch assumption was labelled `Predicted`, the same label a
forecast about the actual world would use. A counterfactual assumption is not a
forecast; its consequences are hypothetical, not predictions.

## Rule

The provenance labels are:

```text
Tier = Observed | Inferred | Predicted | Hypothesized | Hypothetical
```

- `Observed`: stated in the source, with a span.
- `Inferred`: derived by a rule from observed/inferred premises.
- `Predicted`: a forecast about the actual world.
- `Hypothesized`: a branch assumption.
- `Hypothetical`: a rule consequence under a hypothesis.

The join order is `Hypothesized < Hypothetical < Predicted < Inferred <
Observed`. A fact that is both hypothesized and inferred remains `Inferred`; a
branch does not downgrade base evidence.

`Tier::consequence` derives a rule label: any hypothesis premise yields
`Hypothetical`; otherwise any forecast premise yields `Predicted`; otherwise
`Inferred`.

`.rheom` format **v3** carries the labels. A negative or branch snapshot keeps
its `hypothesized`/`hypothetical` facts; `predicted` remains a valid forecast
label.

## Evidence

`tests/hypothesis.rs`:

```text
branch_assumption_and_consequence_are_labelled ... ok
an_inferred_fact_keeps_its_tier_when_assumed ... ok
hypothesis_labels_round_trip_through_rheom ... ok
forecast_is_a_distinct_label ... ok
```

The R0 gold program `14-assume` now reports:

```text
q(bob)  proven  hypothesized
h(bob)  proven  hypothetical
```

Aggregate: **7 observed, 9 inferred, 0 predicted, 1 hypothesized, 1
hypothetical, 9 unknown, 1 contradiction**.

The branch benchmark expects `two_hop` to be `Hypothetical`. The HTML5 audit
expects `contains(a,a)` `Hypothesized` and `violates(a,a)` `Hypothetical`.

## Boundary

- The five labels are a total-order projection. The detailed role is preserved
  on each support; a fact can carry several supports.
- `Predicted` is reserved but not produced by the current branch path. A future
  forecast rule or temporal projection may use it.
- `.rheom` v3 is a format bump: old v2 branch snapshots are rejected rather than
  silently relabelled as forecasts.
- A branch assumption that is already inferred stays `Inferred`; the assumption
  adds an interval/support, not a downgrade.

## Falsifiers

- A branch assumption labelled `Predicted`.
- A rule consequence under a hypothesis labelled `Inferred` or `Predicted`
  instead of `Hypothetical`.
- A forecast labelled `Hypothetical` or `Hypothesized`.
- An inferred fact downgraded by an assumption.
- `.rheom` losing the hypothesis labels or accepting a v2 branch snapshot.

## Consequences

- The second proposed semantic gate in
  `docs/brainstorming/2026-11-21-logic-llm-review.md` is met.
- Translator admission followed in `0030`. Remaining proposed work: the small
  argument corpus.
