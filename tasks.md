# Tasks — contract/body projection ladder

**Status:** active, 2026-11-27. The prior 907-line list is archived at
[`docs/archive/tasks-2026-11-27.md`](./archive/tasks-2026-11-27.md).
**Design:** [`docs/brainstorming/2026-11-27-contract-body-projection.md`](./brainstorming/2026-11-27-contract-body-projection.md).
**Law:** one complex, one ledger. A contract is an observed claim; a body is an
effect sequence; a proof is the shadow. Refuse when the shadow has no edge.

## Carried baseline (measured, do not regress)

- Prose consistency: **75/200** external REFUTES (0.375), 0 false positives;
  HTML5 book 0 conflicts; 40-pair gold exact.
- Contract gate (`# Safety`/`# Panics`): 335 pairs, 262 satisfied, **0
  violated**, 73 refused. Zero positives makes precision vacuous; the mutation
  set is the missing falsifier.
- Body kind: 10/10 classifiable bodies agree; 317 of 327 stated kinds unknown.
- Signature: 266 matches, 3 mismatches (one true doc/code contradiction), 58
  refusals.
- Value postconditions: **not checked**. The 14-pair prose-gate run (3/14) is a
  wrong-path lesson, not the contract gate.

## Stage 0 — falsifier, corpus, notation

- [x] **0a Mutation harness for the existing gate.** `tests/contract_mutants.rs`
      has 21 mutants (drop `unsafe`, drop the panic site, quiet/panicking/
      ambiguous/unknown callee, recursion, comment/string masking, `unwrap_or`,
      index, both sections). **21/21 exact, 0 false accepts, 0 false rejects.**
      A companion unit test pins `unwrap_or` as not a failing unwrap.
- [x] **0b Value-contract corpus.** `tests/value_contract_scan.rs` scans 160
      Rust files: 12 doc value candidates, 411 `assert_eq!` value candidates,
      **90 with a local free-function callee**. Domains of the 90:
      **51 string-arg, 18 path/method, 21 other, 0 int-args/int-expected.**
      The corpus exists, but **not** for the i32/bool arithmetic slice.
- [x] **0c Contract notation.** Tests are the observed claims (411 vs 12 doc
      candidates); 90 resolve to a local free function. A declared contract
      line is the loser for now. **Re-scope finding:** the first value domain
      must come from the 90 (mapping/string), not integer arithmetic.
- [x] **0d Domain selection.** Body shapes of the 90: **string-transform 38
      (20 functions), other 33, arithmetic 12, literal-map 7**. Under a strict
      v0 string-operation list only **16 pairs / 9 functions** are coverable,
      and two of those compare a returned field or method, not the call's
      value. **The ≥30 gate fails.** Stage 1 is deferred: the value projection
      is blocked on a contract source, not on the prover.

## Stage 1 — straight-line value projection (deferred)

**0d gate failed.** No coverable shape reaches 30 pairs: string 16/9, literal
map 7/3, arithmetic 12/5, other 33/15 (methods and paths). A prover here would
have no external consumer. The unblocking decision is a **contract source**:
either a declared `// contract:` notation over an authored benchmark (labelled
as self-authored evidence) or a real corpus that states value postconditions.
Neither exists yet; the plateau is recorded, not papered over.

- [ ] **1a Effect IR.** Straight-line `i32`/`bool` bodies emit ordered effects
      (assign, guard, call, return) with spans; a body that cannot be delimited
      refuses.
- [ ] **1b Projection law.** `pre ∧ body ⊢ post` by substitution and exact
      arithmetic; calls are opaque unless a contract is declared; loops,
      aliasing, floats, traits, and macros refuse by name.
- [ ] **1c Certificate.** Each step cites an effect span and a rule id; `check`
      verifies without re-scanning the body.
- [ ] **1d Gate.** 40 mutants, **0 false accepts**; 20 real functions from
      `rheo-math`/`plugin-calc`; exactness and refusals reported; HTML5 book 0;
      prose gold exact.

## Stage 2 — effects compose

- [ ] **2a Callee contracts.** A declared callee contract is inlined or
      summarized; an undeclared call refuses.
- [ ] **2b Effect contracts.** `unsafe` and panic become effects in the same
      sequence as value facts, not a parallel check.

## Stage 3 — loops

- [ ] **3a Declared invariants.** A loop with an invariant is checked by
      induction over the effect sequence; a loop without one refuses.

## Stage 4 — prose mechanisms

- [ ] **4a Mechanism states.** `opens`/`closes`, `above`/`below` as the existing
      state/interval law; measure the 8 prose pairs from the 14-pair set.

## Standing gates

Every accepted move runs `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` and
`cargo clippy --workspace --all-targets`, and commits a green baseline. A gate
that cannot fail is not a gate.
