# Branch view: one present, many counterfactuals

**Date:** 2026-11-21
**Status:** Accepted as the R3.2 first slice.
**Decision:** Keep the lazy `BranchView`; do not build full persistent page
sharing until an affected-query benchmark asks for it. Move the next work to
R6.2 open-domain induction.

## Context

The reasoner is exact through R7. R4.2 holds 10k facts in 47.7–48.1 MB; R2 lifts
132 ground guards for a **9.11×** join-node reduction; R6.1 is P=R=F1=1.0000 on
the held-out translator split. The remaining order-layer question was whether the
functional branch snapshot is good enough.

The benchmark (`scripts/branch-bench.sh`, 10k edges, 20k base facts) now says:

| 100 branches, assume `edge(x_i, n0)` | Snapshot | BranchView |
|---|---:|---:|
| live RSS overhead over base | **1,924,780 KB (1.836 GiB)** | **4 KB** |
| peak RSS | 1.97 GB | 66 MB |
| per held branch | 19,248 KB | 4 KB / 100 |
| branch creation p50 | 81.7 ms | **0.179 µs** |
| unaffected fast-path queries | — | **100/100** |
| materialized branches | 100 | 1 |
| one materialization | 81.7 ms | **20,552 KB, 90.9 ms** |
| last state hash | `458f7a2f2149fdd4` | same |
| last proof hash | `3f6c39850640f3bf` | same |

`BranchView` borrows the base immutably, stores the delta, and computes the
transitive affected-predicate closure. An unaffected query answers from the
base; an affected query materializes the full branch through the same
`Knowledge::branch` path. The hashes match the snapshot exactly, so the view is
a deferral, not a different semantics.

## The decision

Which comes next: full persistent page/proof sharing (R3.2b), or R6.2
open-domain induction?

## The conversation

**Carmack.** You measured the problem and the smallest fix. A held branch costs
19 MB; the view costs bytes. The remaining 20 MB and 90 ms are paid only when a
branch is queried on an affected fact. Do not replace `BTreeMap` with a
persistent map for a consumer that does not exist. The plan should move to the
translator, which is the larger product risk. Keep R3.2b behind a query-pattern
gate.

**Hiley.** The view is honest about the whole: one immutable base, many deltas,
a query that unfolds only what the delta can reach. But on an affected query it
still unfolds a second complex. The motto says one complex, not one complex plus
a copy. Is the remaining copy load-bearing, or is it the explicate form of a
distinction that was already enfolded?

**Carmack.** It is load-bearing when the consumer holds many affected branches
at once. The audit holds one candidate at a time today. If a future benchmark
holds 100 branches and queries each `violates(...)`, the view costs the same as
the snapshot and we will have learned that before writing a persistent map. That
is the cheap order: measure the access pattern, then pay for sharing.

**Hiley.** Then the next layer is not order but evidence. The branch view has
made the order honest: alternatives now share the present by construction, not
by convention. The translator is where the engine still meets the world through
a closed hand-authored lexicon. R6.2 is the larger whole.

## Critique

Both positions are right, and the disagreement is about the next measurement,
not the design. Three things were missing from the first framing:

1. **The affected-set closure is a semantic boundary.** It must be tested as a
   gate, not treated as an optimization. An unaffected predicate cannot depend on
   the delta; an affected query must never silently answer from the base. The
   tests now cover assume and retract, ground and open queries, tier preservation,
   and a two-rule transitive chain (`q -> h -> g`).
2. **Materialization is not sharing.** The view saves memory while branches are
   held, not while they are used. The decision record must say so; otherwise the
   4 KB number will be misread as a persistent proof graph.
3. **The shared present is now type-enforced.** `BranchView<'a>` borrows the
   base, so a mutable retraction cannot run while a branch exists. This is the
   philosophy's "fair alternatives share the sampled present" as a compile-time
   rule, which is stronger than a convention.

The remaining falsifier is concrete: hold N branches, query an affected fact on
each, and keep them alive. If that costs the snapshot, R3.2b has its consumer.

## What changes

1. **R3.2 first slice accepted.** `BranchView` is the default way to hold many
   counterfactual branches; the functional snapshot remains the materialization
   path and the hash reference.
2. **R3.2b is conditional.** Trigger: a benchmark that queries affected facts on
   many simultaneously held branches. Gate: branch state/pointwise/proof hashes
   equal a rebuild, base unchanged, no mutable aliasing.
3. **Next is R6.2 open-domain induction.** The gate must cite definitional
   evidence from the source, not string similarity. A proposer may be
   deterministic or a local model; the lexicon/schema/span gate decides.
4. **The audit demo can hold many candidates.** It materializes only the branch
   it is currently judging. The benchmark gives the demo a measured memory story.
5. **The Dzogchen corpus stays parked.** It is a future held-out doctrinal test,
   not a training source and not the next ladder item.
6. **The whitepaper states the branch law:** one base complex, a branch is a
   delta, a query is a projection, and materialization is an explicate unfolding
   of the same law.

## The falsifier

- An unaffected query that changes under a branch: the affected closure is
  wrong.
- 100 affected queries held simultaneously cost the snapshot: R3.2b is needed.
  (This trigger fired and `0024` met it for positive assumptions.)
- R6.2 cannot cover definitionally supported held-out records without false
  accepts: the closed lexicon is the honest scope.

## Executive overview

The order layer's first slice is a measured win: 100 held branches drop from
**1.84 GiB to 4 KB** at identical state and proof hashes, with creation falling
from **81.7 ms to 0.18 µs**. The cost moves to the moment a branch is used
(**20.5 MB, 90.9 ms**), which is the right place for it while the audit judges
one candidate at a time.

That result does not justify a persistent fact/proof map yet. It justifies a
new gate for the case where many affected branches are live, and it clears the
way to the real remaining risk: the translator's closed lexicon. The next work
is R6.2, with a proposal/gate split and definitional evidence as the only
authority for a new constant.

## Follow-up (same day)

The falsifier was run: 100 branches, affected query on each. `view-affected`
cost **1,924,912 KB** vs the snapshot's **1,924,780 KB** (+0.007%), and the
query p50 is **84.1 ms** vs **6.8 µs**. The lazy view converges to the snapshot
when every branch is used; persistent page sharing was measured and deferred here and is met in `0024`
until a product path holds many affected branches. See
[`../decisions/0014-affected-branch-benchmark.md`](../decisions/0014-affected-branch-benchmark.md).
