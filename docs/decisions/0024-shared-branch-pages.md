# 0024 — Shared branch pages (R3.2b)

**Status:** Accepted (R3.2b, 2026-11-21).
**Context:** `0014` measured the affected-all pattern: 100 held assumption
branches cost **1,925 GB** and **84 ms** per newly queried branch because the
lazy view materialized a full closure per branch. The trigger for page sharing
was a product path that holds many affected branches at once.

## Design

`BranchView` now separates two branch shapes:

- **Monotone assumptions that introduce new atoms, over positive rules:** a
  shared overlay. The base `Knowledge` keeps the fact and proof pages; the
  branch stores only the facts and proof nodes its assumptions add.
- **Retractions, negative assumptions, stratified negation, assumptions on an
  existing atom, or any derivation that would touch an existing atom:** the
  full snapshot path, unchanged. Those cases can change an existing proof's
  chosen support, so an overlay would not have the same proof hash. Removal and
  absence repair also need tombstones, which this slice does not attempt.

The overlay has three parts:

1. A delta `Complex` holding only new facts and new intervals.
2. `OverlayProofs`: appended proof nodes with virtual ids. Base ids are
   `0..base_len`; overlay ids follow. Premise ids address either space.
3. A fixed-point matcher over `base + delta`: the delta position drives each
   rule join, and other body literals resolve through the base or delta index.

Answers, open queries, and contradictions resolve base and delta together.
State and pointwise hashes merge supports; the proof hash reuses the base
per-node hashes and hashes only appended nodes. The base is borrowed immutably,
so shared pages cannot alias mutable state.

`BranchView::materialize()` still builds the full snapshot on demand. The shared
path answers without it; `render`, `fact_count`, `proof_count`, and
`verify_shared` resolve the composite.

## Evidence

Three runs, `--facts 10000 --branches 100`, release build; medians shown.

| Mode | Live overhead | Peak RSS | Creation p50 | First affected query p50 | Shared |
|---|---:|---:|---:|---:|---:|
| `snapshot-affected` | 1,946,032 KB | 1,992,028 KB | 91.97 ms | 4.567 µs | 0 |
| `view-affected` | **0–16 KB** | **49,464 KB** | **0.149 µs** | **6.316 µs** | **100/100** |

All runs end on state `458f7a2f2149fdd4`, proof `54895b4eb2571b04`,
**20,002** facts, and **20,002** proof nodes. The two modes agree exactly.

- Peak RSS: **1.99 GB → 49.5 MB (40.3×)**.
- Per-branch live overhead: **19,460 KB → below 1 KB** (RSS granularity).
- Creation: **91.97 ms → 0.149 µs**.
- Time to an affected answer per branch: **~91.97 ms → ~6.47 µs (14,200×)**.
- A warm affected lookup is 38% slower (4.567 → 6.316 µs) because it resolves
  the delta first; the 92 ms materialization it removes dominates the pattern.

The first `view-affected` query builds the overlay for that branch. The last
branch adds two facts and two proof nodes: `edge(x99,n0)` and
`two_hop(x99,n1)`.

`tests/branch_shared.rs` checks 60 branches on a 200-fact base: every branch's
state, pointwise, and proof hash equals `Knowledge::branch`; counts match; the
shared certificate verifies and renders; a base proof is reused unchanged;
duplicate assumptions, open queries, contradictions, and the retraction/negation
fallbacks pass. `tests/branch_random.rs` adds 60 generated programs and **1,732**
ground answers; 24 branches took the shared path and 36 fell back. The
proof-upgrade rule is `0025-proof-upgrade-roots.md`.

## Boundary

- Shared only for positive assumptions that introduce new atoms over positive
  rules. If an assumption atom already exists, or a derivation would add support
  to an existing atom, the view materializes the snapshot. The measured
  `view-affected --kind retract` run remains **1,922,928 KB** and **79.2 ms**
  per branch; it is the full snapshot, not a shared overlay.
- `OverlayProofs` stores virtual ids, so a root returned by `BranchView` must be
  rendered through `BranchView::render`, not through a full snapshot's
  `ProofGraph`.
- A shared branch whose derivation would upgrade an existing base root falls
  back to the full snapshot.
- `.rheom` is unaffected: it writes a `Knowledge`, and the CLI branch command
  still uses the full snapshot.

## Falsifiers

- Any branch state, pointwise, or proof hash differing from `Knowledge::branch`.
- A base fact mutated while a shared view exists.
- A shared proof root that fails `verify_shared`.
- A shared answer that ignores base support, a delta interval, or a base
  contradiction.
- A retraction, negative rule, or existing-atom derivation taking the shared
  path.
- A peak RSS or time win below 2× on the affected-all pattern.

## Consequences

- R3.2b is met for the measured affected-all pattern.
- R3.2 remains done; the remaining open item is the parked Dzogchen corpus.
- Full shared removal (retraction overlays) is a future extension, not a gate.
