# 0011 — Lazy branch view (R3.2 first slice)

**Status:** Accepted (R3.2 first slice, 2026-11-21).
**Context:** The functional branch snapshot clones the base seeds and rules and
rederives the full closure per branch. A 100-branch counterfactual audit on a
20k-fact base costs **1.84 GiB** and **8.2 s** of branch creation. The benchmark
justified a first slice; it did not yet justify a persistent fact/proof map.

## Design

`BranchView<'a>` borrows an immutable `Knowledge` and stores a `BranchDelta`.
It computes the transitive **affected predicate** set:

- start with every predicate in the delta's assumptions and retractions;
- add the head predicate of every rule with an affected body predicate;
- repeat to a fixpoint.

`answer`, `answer_at`, and `query` check the query predicate:

- **unaffected:** answer from the base, without allocating a branch closure;
- **affected:** materialize the full branch through `Knowledge::branch`, once,
  and reuse it.

`state_hash`, `pointwise_hash`, and `proof_hash` materialize. The borrow means a
mutable retraction cannot run while a view exists; the base is the shared
present by construction.

The affected set is a **conservative over-approximation**. An unaffected
predicate has no rule path from the delta, so the base answer is exact. An
affected predicate never falls back to the base, so a branch cannot silently
lose its assumptions.

## Measured result

Command: `scripts/branch-bench.sh 10000 assume "snapshot view"`.

```text
snapshot 100: overhead 1,924,780 KB; p50 81.7 ms/branch; 100 materialized
view     100: overhead         4 KB; p50 0.179 µs/view; 100/100 fast-path;
              one materialization 20,552 KB / 90.9 ms
last state hash 458f7a2f2149fdd4; last proof hash 3f6c39850640f3bf (both modes)
```

| 100 branches, 20k base facts | Snapshot | View |
|---|---:|---:|
| Live RSS overhead | 1,924,780 KB (1.836 GiB) | **4 KB** |
| Peak RSS | 1.97 GB | 66 MB |
| Branch creation p50 | 81.7 ms | **0.179 µs** |
| Unaffected queries without materialization | — | **100/100** |
| Materialized branches | 100 | 1 |
| One materialization | 81.7 ms | 20,552 KB / 90.9 ms |
| Last state / proof hash | exact | exact |

The 4 KB figure is RSS granularity for 100 views; the logical per-view cost is
the delta, the affected set, and an empty `OnceLock`. Do not report it as a
persistent proof graph.

## Tests

`tests/branch.rs` covers:

- assume and retract views against the snapshot's state, pointwise, and proof
  hashes;
- an unaffected ground query and an unaffected open query without
  materialization;
- an affected query materializes and preserves the tier;
- a retraction masks the base and leaves the base unchanged;
- a two-rule transitive chain marks every downstream predicate affected.

## Boundary

This is **deferred materialization**, not persistent page sharing:

- a held, unqueried view is cheap;
- an affected query still materializes a full 20 MB branch and pays ~90 ms;
- 100 simultaneously held **affected** branches return to the snapshot cost.

R3.2b (base+overlay fact/proof pages) remains conditional on a benchmark that
shows many affected branches live at once. Until then the view is the right
trade: it removes the cost that the audit does not need and keeps the cost it
does need at the point of use.

## Falsifiers

- An unaffected query changes under a branch: the affected closure is wrong.
- An affected query answers from the base without materializing.
- A view's state/pointwise/proof hash differs from the snapshot.
- The base is mutated while a view exists (the borrow should prevent it).
- 100 affected branches held at once cost the snapshot: R3.2b has its consumer.

## Consequences

- R3.2 first slice is met; full page sharing is conditional.
- The counterfactual audit can hold many candidate branches and materialize one
  at a time.
- The next ladder work is R6.2 open-domain induction; the branch view does not
  change the translator or the proof semantics.

- R3.2b follow-up: `0014-affected-branch-benchmark.md`.
