# Cost layer for algorithmic concision — Neon review note (2026-12-03)

## Context

rheo is a deterministic, proof-carrying rewriter. Every move is
`(law, before_span, after_span, witness)`; the contract is frozen; a refusal is
first-class; no model in the answer path. v2 A4 made the fold name an
**operation** from the existing `Body`/`Reduction` vocabulary (`sum`, `any`,
`argmin`, `mean`, `collect`, …) with a finite witness grid (empty, singleton,
boundary, duplicate, mutant) and `ops(fold) == ops(body)`.

v2 A5 adds a tier-2 **algorithm** row: one pass, hash membership, min-by,
capacity. It requires a result grid, the contract, the goal, and a measured
`cost_delta`. A faster algorithm that changes overflow/NaN/order/effects
refuses. `cost_delta` is a metric; `law_count`/bytes are reports.

Measured real candidates: `support_of` (boolean `any`), `Camera.at`/`Follow.at`
(argmin), `mean_cohesion` (mean), `fracture.rs:50` (doc/body guard). The first
law is the boolean accumulator (tasks 4.17).

## The hard claim

"The cost layer is the hardest claim." A line law is its own witness; an
operation law has a finite result grid. An **algorithm** claim needs a cost
model, and a model can be overfit to one corpus, mis-state a complexity class,
or silently ignore constants and effects. The project forbids a scalar score
and a second execution model.

## Questions (three max)

1. What is the **smallest sound cost witness** for an algorithm rewrite in this
   setting: a measured `cost_delta` on a named corpus, a complexity class, or a
   refinement proof between two `Body`/`Spec`s with a cost annotation? Which
   one can be checked without re-running the search, and what is its falsifier?
2. How should the **goal** constrain a cost rewrite (performance, ordering,
   effects, API shape) without overfitting the model to one corpus? Give the
   smallest gate that would reject a plausible "faster" rewrite that is not
   proved.
3. Is a **cost row** the right abstraction, or is there a more general object
   (a canonical algorithm vocabulary with a semantics-preserving refinement and
   a measured cost obligation) that keeps one law and no scalar score? What
   would you build first, and what would you refuse?