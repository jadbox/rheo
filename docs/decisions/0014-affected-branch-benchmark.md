# 0014 — Affected-branch benchmark (R3.2b)

**Status:** Measured (2026-11-21); superseded by `0024-shared-branch-pages.md` for monotone assumptions.
**Question:** Does the lazy `BranchView` still win when many held branches are
queried on an **affected** fact? If not, is persistent fact/proof page sharing
(R3.2b) justified?

## Setup

`scripts/branch-bench.sh 10000 assume "snapshot snapshot-affected view view-affected"`.
Base: 10,000 edges, 20,000 facts. Branch `i` assumes `edge(x_i, n0)`; the
affected query is `two_hop(x_i, n1)`, which is `Predicted` only in the branch
(now `Hypothetical` after `0029`).
Each mode runs in its own process; RSS is `VmRSS`, peak is `VmHWM`.

- `snapshot`: materialize all branches; check the last.
- `snapshot-affected`: materialize all; query the affected fact on each.
- `view`: hold views; query an unaffected `label(n0)` on each; materialize the
  last for the check.
- `view-affected`: hold views; query the affected fact on each, materializing
  every view.

## Result (100 branches)

| Mode | Live overhead | Creation p50 | Affected query p50 | Materialized |
|---|---:|---:|---:|---:|
| snapshot | 1,924,780 KB | 81.2 ms | — | 100 |
| snapshot-affected | 1,924,824 KB | 97.5 ms | **6.8 µs** | 100 |
| view | **4 KB** | **0.147 µs** | — | 1 |
| view-affected | 1,924,912 KB | 1.012 µs | **84.1 ms** | 100 |

Last state `458f7a2f2149fdd4` and proof hash `3f6c39850640f3bf` are identical in
all four modes. The 10-branch run shows the same shape: view 4 KB, view-affected
195,536 KB, query p50 83.9 ms.

The view-affected memory is the snapshot plus **132 KB (0.007%)**. The lazy
view's saving is a deferral, not sharing: once every branch is queried on an
affected predicate, the full closure is materialized for every branch.

## Decision

**Do not implement persistent fact/proof page sharing now.**

The current counterfactual audit judges one branch at a time: it creates a view,
queries the affected violation, and drops it. The lazy view is correct and
cheap for that path, and the 84 ms materialization is paid once per judged
candidate, not held across an enumeration.

R3.2b is justified if a product path **holds many affected branches
simultaneously**. The baseline to beat is 1.925 GB and ~84 ms per additional
affected branch at 100 branches; a base+overlay fact/proof view would need a
measured ≥2× win on that pattern, with identical state/pointwise/proof hashes
and no mutable aliasing. The trigger is now measured, not hypothetical.

## Falsifiers

- A product path that enumerates and holds many affected branches; then the
  current 1.925 GB / 100 is a real cost and R3.2b has its consumer.
- A page-sharing design that changes a branch hash or aliases mutable state.
- A measured win below 2× on the affected-all pattern.

## Follow-up (2026-11-21)

`0024` implements a base+overlay view for positive assumption branches. On the
same 100-branch pattern the shared view holds **0–4 KB** live, peaks at
**49.6 MB**, creates in **0.122 µs**, and answers the first affected query in
**4.535 µs**, with the same state/pointwise/proof hashes. Retraction stays on
the snapshot path.

## Consequences

- R3.2b was measured and deferred here; `0024` later meets it for monotone
  assumptions.
- The lazy view remains the default for held counterfactuals; the snapshot
  remains the materialization path.
- The next product step is the one-at-a-time counterfactual audit demo, unless
  a many-affected consumer appears.
