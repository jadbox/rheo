Second opinion, please. Read:
- docs/whitepaper.md
- docs/philosophy.md
- docs/proposal-gratification-v2.md §14.7–14.8 (A4/A5)
- docs/brainstorming/2026-12-03-argmin-neon-note.md
- crates/rheo-reason/src/refine.rs, crates/rheo-reason/src/optimize.rs (argmin_loop)

Context: the argmin sites Camera.at/Follow.at are fixed by a source line law
that rewrites the loop to `min_by`; the profile is equal (one scan vs one scan),
so it is an A4 normalization. The requested IR `Body::MinBy`/`ArgMin` is not
added; the projection differs (parallel `offsets[index]` vs `xs.get(index).copied()`),
and the key is f64 `(sample - time).abs()` with first tie and NaN never winning.

Answer three questions, each with a concrete falsifier:
1. Is the source law the right first slice, or is the smallest general object
   `Body::ArgMin { transform, project, tie, empty, order }`? What must the IR
   carry so Rust/TS/Python emit one law, and what is the smallest TS test?
2. How should tie/empty/order be represented so Camera.at and Follow.at are the
   same law, not per-site? Is `Tie::First/Last`, `Empty::Default/String`,
   `Order::Ord/Partial` enough? What is the exact NaN/tie obligation?
3. An argmin loop and min_by have equal profiles. Is an equal-profile
   normalization admissible under the A5/A4 split, or must it be strict Pareto?
   What is the falsifier for a wrong min_by that a finite grid cannot see?

Be critical. No second IR, no scalar score, no per-site table. Prefer the
smallest general rule; name a loser if the current slice is wrong.