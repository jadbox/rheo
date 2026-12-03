Second opinion, please. Read these first:
- docs/whitepaper.md
- docs/philosophy.md
- docs/testing.md
- docs/proposal-gratification-v2.md §14.7–14.8 (A3/A4/A5)
- docs/brainstorming/2026-12-03-cost-layer.md

Context: rheo is a deterministic, proof-carrying rewriter over code and prose.
Every move is (law, before_span, after_span, witness); the contract and goal are
frozen; a refusal is first-class; no model in the answer path. A4 made the fold
name an operation from the existing Body/Reduction vocabulary with a finite
result grid. A5 adds a tier-2 algorithm row (one pass, hash membership, min-by,
capacity) with a measured cost_delta; a faster algorithm that changes
overflow/NaN/order/effects refuses. The first measured sites are support_of
(boolean any), Camera.at (argmin), mean_cohesion (mean).

Answer three questions, each with a concrete falsifier:

1. What is the smallest SOUND cost witness for an algorithm rewrite here: a
   measured cost_delta on a named corpus, a complexity class, or a refinement
   proof between two Body/Specs with a cost annotation? Which can be checked
   without re-running the search?
2. How should the goal (performance, ordering, effects, API shape) constrain a
   cost rewrite without overfitting one corpus? Give the smallest gate that
   rejects a plausible "faster" rewrite that is not proved.
3. Is a cost row the right abstraction, or is there a more general object (a
   canonical algorithm vocabulary with a semantics-preserving refinement and a
   measured cost obligation) with one law and no scalar score? What would you
   build first, and what would you refuse?

Be critical. Do not propose a second engine or a scalar score. Prefer the
smallest general rule; name a loser if the current seam is wrong.