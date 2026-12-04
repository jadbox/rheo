The decision analysis and implementation plan is ready in [super_compiler_plan.md](file:///home/jdunlap/.gemini/antigravity-cli/brain/9b940849-13fb-4a24-93e9-4da6860fbeda/super_compiler_plan.md).

Two verified on-disk findings drove the decisions in the plan:
- **`dzog3d`'s basic tests cannot safely gate a behavioral rewrite:** [rheo-metrics/src/lib.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-metrics/src/lib.rs#L158-L178) (`mean_iou`) is a real $O(C \cdot N) \to O(N + C)$ target, but its only test ([lib.rs](file:///home/jdunlap/github/jadbox/implicate_order/dzog3d/crates/rheo-metrics/src/lib.rs#L1629-L1635)) passes a constant stub `(classes as usize, 1.0)`, while `clear_at`, `observed_geometry_active`, and `field_chart_order` have zero direct unit tests.
- **Chasing `dzog3d`'s 544 loops (0.30%) is a trap:** 329 are multi/nested 3D physics/voxel/PDE loops, 111 are stateful mutators, 60 are `run_*`/bin drivers, and 40 come from `docs/archive/` ([census.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/census.rs#L261-L265) does not skip `"archive"`). Even a full sound loop reader caps around ~1.5% with zero rewrites.

Three boundaries need your sign-off before implementation:
1. **Oracle gate (Rule 22):** Refuse any behavioral/algorithmic rewrite as `UnknownWeakOracle` unless 100% of seeded behavioral mutants die — using live suites inside `rheo-llm` ([repair.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-cli/src/repair.rs#L189-L226) `choose_action` / [query/mod.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/src/query/mod.rs#L1233-L1265) `first`) and a read-only shadow copy + differential oracle for `dzog3d::mean_iou` (keeping `../dzog3d` untouched).
2. **First law to ship (`(a)` repaired):** Engine-level IR refinement `refine_body(&Body) -> Option<(Body, Refinement)>` in [refine.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/refine.rs) for `SortThenFirst -> Body::ArgMin` (`O(n log n) -> O(n)`), emitted through both Rust and TypeScript adapters with paired prose/code fixtures — replacing text splicing for that shape before Slice 2 (`TwoPass -> FusedOnePass`) and narrow `Quantify`/`Transform` loop lifting.
3. **Census cleanup:** Exclude `"archive"` in [census.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-rust/src/census.rs#L261-L265) so `dzog3d`'s denominator reflects live crate code only.

Let me know if you want to approve this plan as written or adjust any of those three boundaries.

[exit 0]
