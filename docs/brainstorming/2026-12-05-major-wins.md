# 2026-12-05 — major wins beyond peephole line rewrites

**Status:** local dialectic; Neon reply pending at
[`2026-12-05-major-wins-neon-reply.md`](./2026-12-05-major-wins-neon-reply.md).

## Question

Which single next capability unlocks the next order of magnitude for Rheo:
(a) generator-level rewrites, (b) a real LGG/duplicate-merge consumer,
(c) another algorithmic synthesis theory/site, or (d) prose entailment/core
coverage?

## Evidence

### Code

Two production algorithmic rewrites landed on the authorized Clifford repo:
`Algebra::signature` (3 filtered count passes -> 1 loop, 9/9 signature tests)
and `spans_all_grades` (per-grade `count_ones` rescan -> one histogram, 50/50
discovery tests, `check` exact).

The external audit then found **29/29 remaining previews are peephole
single-use de-bindings**; 14 have no test that names the function, three grow
after rustfmt. The next surveyed sites are not law-ready:

- `basis/index.rs:152 grade_start_index`: `pub const fn`; an iterator chain
  cannot be `const`, so the `while` sum is canonical.
- `algebra/sign.rs:69 basis_product`: stateful loop (conditional, mutates
  `temp_a`), not a fold.
- `discovery/mod.rs:107 analyze_constraints`: equality key, but both branches
  push computed records under call predicates.
- `symbolic/solver.rs`: counts in separate functions, not an adjacent run.

The Clifford core crate is **97% generated**: 60 generated files / 21.4 MB vs
67 human files / 684 KB. One file, `specialized/conformal/dim3/generated/
traits.rs`, is **202,260 lines, 3,240 impl blocks, 3,605 functions**; the same
operation is emitted **400 times** (`transform`, `sandwich`, `antisandwich`),
`antiwedge` 192, `weight_expand` 180, `weight_contract` 156. The generator
`clifford-codegen/src/codegen/traits.rs` (`generate_ops_for_type`,
`generate_all_product_traits`) is the one higher law behind those projections.
The report skips generated output (a generated file is the generator's shadow),
so this repetition is invisible to the current census.

### Prose

On the authored closed corpus `claim-combined.md`: **265 admitted, 111
entailed, 41.9% core, UDR 0**, status `checked`. On *The Undivided Universe*
the current run is **0 / 2,533**: `entails` has **18 pairs, all `identity`**
(the same claim at two pages), `core.entailed = 0`, `status = unknown`,
`closure.derived = 0`. The recorded **18 / 2,533 (0.7%)** is therefore **not a
deduction**; the natural book's real derived core is **0%**, and the 0.7% was a
duplicate-identity count. The closed corpus states its closure; the natural
book states each fact once. The 40% lossless render is unreachable (candidate
26.7% is kept by rule 29); the span-cut is sound at 8.18% mean over 40 docs.

## Constraints

- One complex, two projections, one ledger; no model in the answer path.
- Adapters own syntax; the engine owns the law; generated code is a projection.
- A candidate claim is visible, not admitted; UDR = 0; a cut cites two spans.
- A major win needs a real corpus, a covering test, and a falsifier.
- A law preserves the contract (`const`/`async`/`unsafe`/visibility), not only
  the lines (rule 319).

## Voices

### Carmack — the builder

The peephole well is dry; stop drilling it. The load-bearing fact is that 97%
of the code is generated, and one generator emits 400 copies of `transform`.
A table or macro at `generate_all_product_traits` can beat ten thousand line
edits, but it is a library-design change: measure the generated line count and
compile time before and after one operation, and gate the library suite. Do
not let Rheo rewrite the shadow; point it at the generator. Falsifier: the
generated code is not actually repetitive (the 400 bodies differ materially),
or the macro changes the public API/const guarantees.

### Hiley — the process physicist

The generated file is the explicate order of the generator's algebra; the
per-type impls are projections, not distinct operations. The whole is the
generator's law, and the 400 `transform` bodies are one relation displayed 400
times. The same mistake appears in prose: the closed corpus states its
closure, so the reader derives 41.9%; the natural book states each fact once,
so the reader derives ~0. The cut is not the problem; the derivation is. The
next law is the **reader that finds the closure in natural prose**, not another
compaction. Falsifier: the 400 bodies have no shared operation (the LGG is a
variable), or a natural text that states its closure still derives 0.

### Data — the grounded android

The evidence is: 3,240 impls / 3,605 fns / 400 repeats; closed 111/265 with
UDR 0; book 0/2,533 in the current run (the recorded 18 is unreproduced). The
peephole class is 29/29. A generator-level rewrite has no covering test yet,
and the generated output is not the contract. The prose 0 is a regression to
verify, not a result to explain away. I abstain from "major win" until one
generated operation is unified with a compile/test gate, and until the book's
entailment count is re-measured on the recorded path. Falsifier: a "win" with
no covering test, or a prose number quoted from a path that no longer produces
it.

## Dialectic

All three agree the peephole class is finished and the 40% ratio is dead.
Carmack and Hiley disagree on the next layer: the generator (code) versus the
natural-prose reader (reasoning). Data refuses both until measured. The
decisive evidence is cheap: (1) LGG two generated `transform` bodies and show
the shared template; (2) re-run the book's recorded entailment path and name
the regression.

## Decision

**Accepted ordered pair, corrected by the C1 source audit** (Neon dialectic,
2026-12-05; decision [0192](../decisions/0192-major-wins.md)):

1. **(c) `analyze_constraints` is refused as a join.** The inner
   `&grades[i..]` is correlated with the outer `i`, `ga == gb` is a diagonal
   selector, and the cost is in `same_grade_satisfies` /
   `cross_grades_cancel`. A multi-arm `JoinBody` is ~410-610 LOC and still
   O(G²); the claimed O(N*M) -> O(N+M) is false. The code-side target is a true
   equi-join (two distinct collections, an equality key) or a per-grade
   memoization pair-fold.
2. **(d) Audit 100 stratified sentences** (50 whitepaper, 50 Undivided) for the
   true `UDR = 0` derivable ceiling. At >= 5%, add `def_eq` term-alias spiders
   and structural clause projection; otherwise record the natural-prose floor.
   **D1 result (2026-12-05): 0/100 (0%; 12 close-misses; modus tollens alone
   1%). Below the trigger. Freeze the natural-book core at 0%; move prose
   entailment to prose↔code/manifest specs (decision 0193).**
3. **Hygiene:** `const_fn` refusal, `--peephole` default off, trait/API seams
   excluded from `duplicate_groups`.

**(a) generator and (b) LGG are deferred losers**, each with a trigger. New
text splicers and default peephole previews are frozen.

Neon used the recorded 0.7% prose figure; the measured truth is **0%** (18
identity pairs, not derivations), which makes the D1 audit more decisive, not
less. The audit is the stop-loss before any prose rule.

## Tasks

- [ ] **(c1)** Record `analyze_constraints` as a named non-join refusal; find a
      true equi-join site or implement the per-grade callee memoization.
      Falsifier: a pair scan is called O(N+M), or a true join is refused for a
      spelling reason.
- [ ] **(c2)** `const_fn` refusal, `--peephole` default off, trait-seam
      exclusion. Falsifier: a const iterator proposal, or 29 peepholes return.
- [ ] **(d1)** 100-sentence audit; if >= 5%, `def_eq` + structural projection;
      else record the natural-prose floor. Falsifier: a stated chain derives 0.

## Falsifier

A "major win" that cannot name a covering test, or a prose core figure quoted
from a path that no longer produces it.
