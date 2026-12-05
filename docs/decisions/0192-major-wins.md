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

Accept a strictly ordered pair, **corrected by the C1 source audit**:

1. **(c) Generalized S4.2 `Join` — REFUSED for `analyze_constraints`.** The
   site is a **triangular pair dispatch**, not an equi-join: the inner
   `&grades[i..]` is correlated with the outer `i` (`independent_inner =
   false`), `ga == gb` selects the diagonal rather than joining two distinct
   collections, and the real cost is in `same_grade_satisfies` /
   `cross_grades_cancel` (full blade products), not the loops. A multi-arm
   extension is ~410-610 LOC and still an O(G²) pair scan; the claimed
   O(N·M) -> O(N+M) would be false. The correct outcome is a **named refusal**.
   The code-side next target is a **true equi-join** (distinct collections,
   equality key) or a **math characterization** of the cancellation; the
   per-grade memoization is a measured loser (rule 324).
2. **(d) Measure the prose ceiling before writing prose rules.** Audit 100
   stratified sentences (50 `docs/whitepaper.md`, 50 *The Undivided Universe*)
   for true `UDR = 0` derivability. Only at **>= 5%** add `def_eq` term-alias
   spiders and structural clause projection in `project_complex.rs`; otherwise
   record the natural-prose floor as a measured ontological boundary.
   **D1 result (2026-12-05): 0/100 derivable (0%; 12 close-misses; modus
   tollens alone 1%). Below the trigger; the natural-book core is frozen at
   0% and prose entailment moves to prose↔code/manifest specs (decision
   0193).**
3. **Hygiene (independent of C1):** add the `const_fn` refusal, gate
   single-use de-bindings behind `--peephole` (default off), and exclude
   trait/API seams from `duplicate_groups`.

## Losers

- **(c) `analyze_constraints` as a join: refused.** The inner is correlated,
  there is no equality key, and the cost is in the callees. A multi-arm
  `JoinBody` would still be O(G²). Trigger: a true equi-join site with two
  distinct collections and an equality key.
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

The decision is overturned if: a true equi-join site is found and the theory
refuses it for a spelling reason rather than a missing law; or the D1 audit
finds >= 5% sound derivable claims but the `def_eq`/clause reader cannot reach
them without ad-hoc English heuristics outside `Complex`; or a `pub const fn`
receives an iterator proposal; or a prose cut emits `UDR > 0` or a missing
two-span citation.
