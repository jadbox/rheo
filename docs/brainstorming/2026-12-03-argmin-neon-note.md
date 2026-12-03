# ArgMin/MinBy: source law or IR + projection — Neon review note (2026-12-03)

## Context

rheo's v2 A5 uses one refinement object `(CanonicalOp, RealizationForm,
ResourceProfile)`. 4.21 landed `Body::key()`, `RealizationForm`, and a derived
`ResourceProfile`; 4.19 landed `sort_then_first` (strict Pareto, n log n → n).

4.23 asks for `Body::MinBy`/`ArgMin` with tie/empty/order policy and a
componentwise certificate. The real sites:

```rust
// Camera.at: times: Vec<f64>, offsets: Vec<i32>; empty -> 0
let mut best = 0usize;
let mut distance = f64::INFINITY;
for (index, sample) in self.times.iter().enumerate() {
    let d = (sample - time).abs();
    if d < distance { distance = d; best = index; }
}
self.offsets[best]

// Follow.at: times: Vec<f64>, xs: Vec<f64>; empty -> None
...
self.xs.get(best).copied()
```

Both are argmin over `times` with key `(sample - time).abs()`; first tie
(strict `<`), f64/NaN never wins (NaN comparisons false), empty guard 0/None.
The projection differs: a parallel `offsets[index]` vs `xs.get(index).copied()`.

A **source line law** `argmin_loop` now rewrites both loops to:

```rust
let best = self.times.iter().enumerate().min_by(|(_, a), (_, b)|
    ((a - time).abs()).partial_cmp(&((b - time).abs()))
        .unwrap_or(std::cmp::Ordering::Greater))
    .map(|(index, _)| index).unwrap_or(0);
self.offsets[best]   // or the rewritten xs.get(...).copied()
```

The certificate is equal-profile (loop vs min_by both one scan), so it is an
A4 normalization (`accepted_normalization`), not a strict A5 refinement. The
`Body::MinBy`/`ArgMin` IR and a TS projection are not added yet.

## Questions (three max)

1. Is the source line law the right first slice, or is the smallest general
   object `Body::ArgMin { transform, project: Option<String>, tie, empty, order }`
   with the projection (`offsets[index]` / `xs.get(index)`) and the key carried
   together? What must the IR carry so Rust, TS, and Python emit one law?
2. How should tie/empty/order be represented so `Camera.at` (first tie, empty
   0, f64) and `Follow.at` (first tie, empty None, f64) are the same law, not
   per-site tables? Is `Tie::First/Last`, `Empty::Default(String)/None`,
   `Order::Ord/Partial` enough? What is the exact NaN/tie obligation
   (`partial_cmp(...).unwrap_or(Greater)` vs `total_cmp` vs a proved total order)?
3. An argmin loop and `min_by` have equal profiles. Is an equal-profile
   normalization admissible under the A5/A4 admission split, or must the
   certificate be a strict Pareto? What is the falsifier for a wrong
   `min_by` (first-tie, NaN, empty) that the grid/test cannot see?

Be critical. No second IR, no per-site table, no scalar score. Prefer the
smallest general rule; name a loser if the current slice is wrong.