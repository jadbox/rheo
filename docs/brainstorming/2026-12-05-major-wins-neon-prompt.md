# 2026-12-05 — major wins beyond peephole line rewrites

Use the `docs/brainstorming.md` method (Carmack / Hiley / Data). One decision,
not a review. Attach nothing else; the evidence is below.

## Question

Which single next capability unlocks the next order of magnitude for Rheo:
(a) generator-level rewrites of generated code, (b) a real LGG/duplicate-merge
consumer, (c) another algorithmic synthesis theory/site, or (d) prose
entailment/core coverage? Choose one (or a strictly ordered pair), name the
first concrete measurement, the loser, and the falsifier.

## Evidence (measured 2026-12-05)

**Code.** Two production algorithmic rewrites landed:
1. Clifford `clifford-codegen::Algebra::signature`: 3 filtered count passes
   over `self.metrics` -> 1 loop; covering tests 9/9, `rheo check` exact.
2. Clifford `discovery::products::spans_all_grades`: a per-grade
   `count_ones` rescan -> one `BTreeMap` histogram; 5/4 lines, 50/50
   discovery tests, `check` exact, re-scan canonical.

The external Clifford audit then found **29/29 remaining previews are
peephole single-use de-bindings**; 14 have no test that names the function,
three grow after rustfmt. The next surveyed sites are not law-ready:
- `basis/index.rs:152 grade_start_index` is a `pub const fn`; an iterator
  chain cannot be `const`, so the `while` sum is already canonical.
- `algebra/sign.rs:69 basis_product` is a stateful loop (conditional, mutates
  `temp_a`), not a fold.
- `discovery/mod.rs:107 analyze_constraints` has an equality key but both
  branches push computed records under call predicates, not `acc += 1`/`push`.
- `symbolic/solver.rs` counts are in separate functions, not an adjacent run.

A scan of the Clifford core crate is now 59 files / 13 s (was >600 s) after one
`skipped_dir` predicate and one `CrateContext` per crate. Report: **522 accepted
bodies, 0 operations, 22 duplicate groups, 24 redundant**; the groups are
trait/API seams (`as_inner`/`as_ref`, `norm`/`norm_squared`, cross-dim
`distance`), not redundant operations. The generated tree (202k-line
`traits.rs`, 3,605 fns) is skipped because it is the output of the generator.

**Prose.** On the authored closed corpus `crates/rheo-read/tests/gold/
claim-combined.md`: **265 admitted, 111 entailed, 41.9% core, UDR 0**. On the
natural book *The Undivided Universe*: **18 / ~2,533 = 0.7%**. The closed
corpus states its closure; the natural book states each fact once. A
40% lossless render is not reachable (candidate 26.7% is kept by rule 29);
the span-cut is sound at 8.18% mean over 40 docs, 3.56% on the whitepaper.

## Constraints

- One complex, two projections, one ledger; no model in the answer path.
- Adapters own syntax; the engine owns the law; generated code is a projection.
- A candidate claim is visible, not admitted; UDR = 0; a cut cites two spans.
- A major win must name a real corpus, a covering test, and a falsifier.

## Voices

### Carmack
Position. Cost. Falsifier.

### Hiley
Position. Whole/relation. Falsifier.

### Data
Position. Evidence, proof, abstention, confabulation. Falsifier.

## Dialectic

Where they agree. Where they disagree. What evidence would settle it.

## Decision

Accept | defer | falsify | measure.

## Tasks

- [ ] ...

## Falsifier

The observation that would overturn the decision.
