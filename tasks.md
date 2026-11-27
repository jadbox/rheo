# Tasks — mission priorities

**Status:** active, 2026-11-27. The 1,048-line prior list is archived at
[`docs/tasks-archive/2026-11-27-tasks-pre-fresh.md`](./tasks-archive/2026-11-27-tasks-pre-fresh.md).
**North star:** generalized intelligence over Rust, code in general, and prose:
write code from a prose specification, explain code in prose, and analyze prose
with code-like reasoning. One effect/contract IR; a fact is a distinction, a
rule is its flux, a proof is the shadow. Refuse when the shadow has no edge.

> One complex, two projections, one order, one ledger. Form, not magnitude.
> Observed never upgrades; inference is labelled; unknown abstains.

## Standing gates

Every accepted move runs `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` and
`cargo clippy --workspace --all-targets`, and commits a green baseline. A gate
that cannot fail is not a gate.

## Measured baseline (do not regress)

| Surface | Current | Note |
| --- | --- | --- |
| Prose consistency | 95/200 REFUTES, 0 false positives | plateau; misses need entity/property/world knowledge |
| Evaluator (workspace asserts) | 16/106 exact, 0 mismatch, 90 refused | 62 setup-dependent arguments |
| Go spec transfer | 8/41 exact, 0 wrong | refusals are descriptive claims |
| Code → prose | 805 exact, 0 wrong, 4,119 refused | syntactic faithfulness |
| Held-out book (`undivided`) | 11/11 exact, 0 wrong | authored rows |
| Struct/`Option` fixtures | 5/5 exact, 0 wrong | declared fixture corpus |
| Round trip (production) | exact 0, restated 48, wrong 0 | recomposition is the metric |
| Static server | `<h1>Hello Cats On The Page</h1>` | declared template |
| Counter server | generated `cargo test` 2/2 | declared stateful template |

## Priority (mission order)

1. [x] **Filter and map mechanisms.** Declared predicate/transform, typed,
       derived, evaluator-proved. Examples:
       `add a function named positives that keeps the xs when x > 0` →
       `xs.iter().copied().filter(|x| *x > 0).collect::<Vec<i64>>()`;
       `add a function named doubled that maps each x in xs to x * 2` →
       `xs.iter().copied().map(|x| x * 2).collect::<Vec<i64>>()`.
       Evaluated: `[-1, 2, 3]` → `[2, 3]`; `[1, 2, 3]` → `[2, 4, 6]`.
2. [ ] **`update` verb.** Prose edits an existing body through the same law:
       `update function sign in src/lib.rs to return 1 when x > 0, otherwise -1`
       → new body, test, guarded LSP mutation. An undeclared algorithm refuses
       (`optimal primes` is outside the law).
3. [ ] **Compiler oracle.** LSP / `cargo check` on derived bodies the evaluator
       cannot run; report exact/refused/wrong, never the answer path. This is
       the semantic oracle for the round trip (currently 36 unchecked).
4. [ ] **One answer path (0140).** Reader first in-process; the profile plan is
       a refinement. Removes subprocess binary skew; reader-owned folds yield on
       `Unknown`; never under `--as-of`/`--through-*`.
5. [ ] **Evaluator setup.** The 62 non-literal arguments (locals built by test
       setup); a bounded `given`/fixture schema, measured with 0 wrong.
6. [ ] **Cross-sentence anaphora.** A pronoun binding with provenance; today
       only a coordinated pronoun inherits its leading subject.
7. [ ] **Code consistency.** `is this function illogical?` = contract vs body
       over the spec/effect IR; a real contradiction found, 0 false positives.
8. [ ] **External prose plateau.** Entity resolution, property semantics, world
       knowledge for the 105 misses; 0 false positives is the constraint.
9. [ ] **Geometric constraints (0141, parked).** Domain adapter only; trigger
       is a real 3D/kinematic corpus or a measured symbolic failure.

## Carried open tasks (from the archive)

The contract/body ladder is unchanged and detailed in the archive:

- [ ] **1b Projection.** The contract is a query; the closure derives or
      refuses. No rule → a named refusal.
- [ ] **1c Contract source.** Test asserts first
      (`assert_eq!(f(literals), literal)`); `# Safety`/`# Panics` already;
      Rust contract attributes when present. No authored notation.
- [ ] **1d Oracle.** `oxiz` binary probe done (0.3.4); run it from an ignored
      test when 1a emits VCs. Never the answer path.
- [ ] **1e Gate.** 40 mutants, 0 false accepts; the 313 toolchain pairs as
      coverage/refusal; book 0; prose gold exact.
- [ ] **2a Callee contracts.** A declared callee contract is inlined or
      summarized; an undeclared call refuses.
- [ ] **2b Effect contracts.** `unsafe` and panic become effects in the same
      sequence as value facts.
- [ ] **3a Declared invariants.** A loop with an invariant is checked by
      induction; a loop without one refuses.
- [ ] **4a Mechanism states.** `opens`/`closes`, `above`/`below` as the
      existing state/interval law; measure the 8 prose pairs.
- [ ] **Claimed-ledger polarity.** `ClaimRow` has no sign, `canonical_claim_key`
      collides positive/negative triples, `.rhem` has no sign column. One
      change, verified by a from-scratch state hash.
- [ ] **Logical improvement request.** `can this file be improved logically?`
      needs one named intent (improvement by a declared rule) or one clean
      refusal; it currently refuses twice.
- [ ] **Path-qualified callee resolution.** The 4 `# Panics` false positives
      (`bitvec windows`/`chunks`) follow a quiet `new`; the rows are the
      falsifier.

## Recently closed, one example each

- [x] Typed return conditional — `sign` → `if x > 0 { 1 } else { -1 }`.
- [x] Binding and tail with a declared signature — `file_stem` →
      `let name = file_name(file); …`.
- [x] Fold → sum — `total` → `xs.iter().copied().sum()`.
- [x] Reductions — `product` → `xs.iter().copied().product()`; `tally` →
      `xs.iter().count()` (`usize`).
- [x] Restatement is not recomposition — 48 copies counted separately.
- [x] Counter page template — `[[total page views]]` → `AtomicUsize`,
      GET/POST, generated `cargo test` 2/2.
- [x] Static server page marker — `hello cats on the page` →
      `<h1>Hello Cats On The Page</h1>`.
- [x] Dynamic page refusal — `dynamic page with a counter` →
      `construction: dynamic needs state or a route; … one static page`.
- [x] Fence by LSP language — a `Code { language: "go" }` artifact → ` ```go `.
- [x] File/function consistency — `does this file have contradictions?`.
- [x] Polar/copula/pronoun folds — `does undo require a clean repository?` →
      no; `is the table the query path?` → yes; `does the reasoner branch on
      entity names?` → no.
