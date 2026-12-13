Reading the required repository documentation (`README.md`, `tasks.md`, `docs/whitepaper.md`, `docs/philosophy.md`, `docs/testing.md`, `docs/demo.md`, `training/README.md`, `skills.md`) and listing `docs/decisions/` and workspace structure.
Reading `tasks.md` in full, checking recent commits/decisions, and continuing through `docs/whitepaper.md` and `docs/testing.md`.
Inspecting the remainder of `tasks.md` and `docs/testing.md`, plus reading the paired spec table, `Body::key()`, `op_coverage`, `fracture.rs`, and searching for duplicate `overlay`/`proof` or parallel registries.
Checking `docs/brainstorming/2026-12-04-task-order.md`, recent `tasks.md` entries, `synth_body.rs` (key & fold), `rheo-rust/src/census.rs`, and searching for `overlay`/`proof` duplication or `fracture.rs` references in the repo.
Examining the four candidate areas in the codebase: `synth_body.rs` (`Body` and `operation()`), `rheo-rust/src/code_prose.rs` (loop accumulator reader), `overlay.rs`/`proof.rs` and `plugin_host.rs`/`rheo-read/src/plugin.rs` (duplicate operations), and `rheo-read/src/ops.rs` (definitional chains).
Reading `overlay.rs`, `code_prose.rs` around the loop accumulator reader, and `optimize.rs` around the fold law to verify exact gaps and duplication.
Reading the rest of the `for`-loop reader in `code_prose.rs`, the proof helpers in `overlay.rs`, `0163-one-adaptation-fold.md`, and the `Fold`/`Reduce` builder in `synth_body.rs`.
Checking `git status`, `Body::operation()`, and the `Fold` builder in `synth_body.rs` (lines 1920-2040).
Running read-only scans of `tmpagent` and workspace `for` loops to check real accumulator/filter/quantifier loop prevalence before finalizing the decision and plan.
Reading real accumulator loop bodies in `dzoglang2d/crates/dzog-core/src/body.rs` and `tmpagent/app-dogfood/src/stats.rs` to verify concrete fixture shapes.
Writing the decision and implementation plan artifact with the formal measure, corpus boundary, ranked laws, and concrete implementation spec for the first law to ship.
The decision and implementation plan is ready in [next_intelligence_step_plan.md](file:///home/jdunlap/.gemini/antigravity-cli/brain/3a6986fd-bc93-453d-8f9d-ecb921981f0a/next_intelligence_step_plan.md).

Two decisions need your confirmation before implementation:

1. **Key/operation canonicalization vs. emitted IR (Rule 16):** Confirm keeping emitted `Body::Sequence` / `Body::Fold` byte-exact on round-trip (`check` / `round_trip`) while lifting structured single-accumulator loops to canonical `Body::Reduce` inside `Body::key()` and `Body::operation()` in [synth_body.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-reason/src/synth_body.rs).
2. **Soundness boundary for the first slice of Candidate (a):** Confirm restricting this slice to exact single-accumulator integer/count loops (`0`/`0usize`…, `1`/`1usize`…, single optional guard, no `break`/`continue`/side-effects) and explicitly refusing floating-point accumulators (`mean_cohesion`), multi-accumulator loops (`summary`), and non-identity seeds.

Also note a factual finding from inspecting the workspace: [`fracture.rs`](file:///home/jdunlap/github/jadbox/implicate_order/dzoglang2d/crates/dzog-core/src/fracture.rs#L50) is already fixed at `energy >= 1.8` (merged as PR #2 `5e1c763`, reflected in [contract_receipt.rs](file:///home/jdunlap/github/jadbox/implicate_order/rheo-llm/crates/rheo-read/tests/contract_receipt.rs#L86-L89)), which factored directly into the ranking in the plan.

Let me know if you want to approve the plan as written or adjust either boundary before I start editing.

[exit 0]
