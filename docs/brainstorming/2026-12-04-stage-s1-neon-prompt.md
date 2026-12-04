# Neon: what is the next honest stage?

Advisory only. The reply goes to `2026-12-04-stage-s1-neon-reply.md`. Three
questions at the end. Attach: `docs/whitepaper.md`, `docs/philosophy.md`,
`docs/testing.md`, `tasks.md`, and this note.

## Measured state (2026-12-04)

- The symbolic engine is `rheo-reason`: 8 CoreIR primitives, one relational
  `Complex`, a Datalog-shaped fragment, one `.rheom` certificate.
- S0 is closed: `Body::key` lowers to CoreIR; ten leaf `Body` variants collapsed
  into `Body::Leaf(LeafOp, LeafArg)`; the one `Complex` pack proves `supported`
  and `is_a`; `panics`/`pure` propagate; signed clauses with guards; TS/Rust/
  Python AST lenses read accumulator/build/filter-map shapes and `group_by`.
- The dream is unmet: `op_coverage` is **31 operations / 4,577 accepted
  (0.67%)** on this repo; `condense ./` reports **0 checked operations**, 19
  body laws, 16 post-state laws, 13 derived compositions, 1 composition law.
- The five algorithmic text laws (`two_pass_counts`, `fused_sums`,
  `rescan_to_histogram`, `argmin_loop`, `sort_then_first`) have **zero sites**
  on every function the census accepts under `crates/` (`TOTALS {}`), and no
  `map().map()` chain. The sites they once had were hand-rewritten
  (`choose_action`, `review::counts`, `mean_iou`).
- A full `simplify ./crates` preview: **172 proposed, 4,659 unchanged, 1 no
  test, 17 refused, 0 failed**. All proposals are peepholes (single-use
  de-bindings), which rules 66/68 forbid as an essential reduction.
- A rustc differential oracle now exists (`rheo_rust::text_oracle`): it compiles
  a reference body and a candidate body and compares them over a typed grid.
  The count fusion is `Live` over 85 vectors; two mutants die.
- A composition-claim check now reads a guide example sentence that opens with
  the anchor and projects it (`kind_rank` -> `case`/`default`): **1 law of 13**,
  12 named gaps.
- Dogfooding on `dzog3d` is paused at the user's request; the target measured
  222 proposals (217 peephole, 1 count fusion, 4 unsound) and the one fusion was
  refused for lack of a covering test.

## Three questions

1. With zero algorithmic text-law sites on this repo, what is the **smallest
   honest S1 acceptance** that advances the dream without a redundant corpus?
   Name the artifact, the oracle, and the falsifier.
2. Is the guide-composition claim the right product metric for `condense`, or
   should the effort move to the prose core/condensation? What would make
   `condense` a reasoning product rather than a lexical joiner?
3. What single falsifier should the next stage carry so that a green test is
   not another piece of groundwork?
