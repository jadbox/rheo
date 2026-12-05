# 0192 — Beyond peepholes: generalized Join, then a prose audit

**Status:** accepted (Neon dialectic, 2026-12-05; local evidence)
**Scope:** the next major capability after the peephole line-law class

## Context

The peephole well is dry: 29/29 remaining Clifford previews are single-use
de-bindings, 14 have no naming test, and three grow after rustfmt. Two
production algorithmic rewrites landed (`Algebra::signature` count fusion,
`spans_all_grades` histogram). The remaining surveyed sites are blocked:
`grade_start_index` is a `const fn`, `basis_product` is a stateful loop,
`analyze_constraints` is a join with branch emits the theory does not admit,
and `solver.rs` counts are not adjacent.

The prose measurement was corrected: the recorded **18 / 2,533 (0.7%)** is
**18 `identity` pairs**, not derivations. `core.entailed = 0`,
`closure.derived = 0`; the natural book's real derived core is **0%**. The
authored closed corpus `claim-combined.md` is **111 / 265 = 41.9%**, UDR 0.
The cut is sound; the missing law is the natural-prose derivation reader.

The generator is 97% of Clifford's bytes (202k-line `traits.rs`, 3,240 impls,
400 `transform`/`sandwich` copies), but no sample audit has shown actual
waste; the duplicate report's 22 groups are 22/22 trait/API seams. Both are
unmeasured premises, not wins.

## Decision

Accept a strictly ordered pair:

1. **(c) Generalize S4.2 `Join`.** Extend `JoinBody`/`JoinShape` to guarded
   multi-arm record emits; certify `Push`/multi-arm through the differential
   oracle; land Clifford `discovery/mod.rs:107 analyze_constraints`
   (O(N·M) -> O(N+M)) with the 50-test discovery suite. Add the `const_fn`
   refusal obligation, gate single-use de-bindings behind `--peephole`
   (default off), and exclude trait/API seams from `duplicate_groups`.
2. **(d) Measure the prose ceiling before writing prose rules.** Audit 100
   stratified sentences (50 `docs/whitepaper.md`, 50 *The Undivided Universe*)
   for true `UDR = 0` derivability. Only at **>= 5%** add `def_eq` term-alias
   spiders and structural clause projection in `project_complex.rs`; otherwise
   record the natural-prose floor as a measured ontological boundary.

## Losers

- **(a) Generator-level rewrites: deferred.** No sample audit shows waste in
  the 3,605 generated functions. Trigger: a 20-function sample proves a
  repeatable inefficiency tracing to one generator template.
- **(b) LGG/duplicate consumer: deferred.** Clifford reports 0/522 lifted
  operations and 22/22 trait seams; canonical crates have 0% mergeable
  duplicates. Trigger: a Denominator-B repo with frozen tests and >0% lifted
  operations.
- **New text splicers and default peephole previews: frozen.** A third
  ~300-line `optimize.rs` recognizer is linear busywork; 29/29 untested or
  growing previews bury the real wins.

## Falsifier

`analyze_constraints` cannot be lowered and certified through `cegis::Join`
without a Rust-specific text splicer, a seeded mutant survives, or the
benchmark does not show O(N·M) -> O(N+M); a `pub const fn` receives an
iterator proposal; or the D1 audit finds >= 15% missed sound derivations while
no second external join site exists (which would invert the order to (d) -> (c)).
