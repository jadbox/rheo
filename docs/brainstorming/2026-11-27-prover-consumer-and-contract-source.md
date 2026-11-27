# 2026-11-27 — Build a prover, or feed the one we have?

## Question

Should the contract/body capability add a code prover, or a translator that
feeds the existing Datalog closure, and where do contracts come from without
burdening the user?

## Evidence

- The core already **is** a prover for the clauses it is given: a least
  fixpoint, a proof DAG per derivation, and a `check` that verifies a
  certificate without re-running the closure (whitepaper §2, §5). It does not
  invent the clauses that connect a body to a contract. The gap is the
  **translator and the semantic rules**, not the proof engine.
- The contract gate (`# Safety`/`# Panics`) is 335 pairs, 262 satisfied, 0
  violated, 73 refused. The mutation harness is now 21/21 exact, 0 false
  accepts, 0 false rejects.
- The value corpus is 411 `assert_eq!` candidates, 90 with a local free
  function; body shapes: string 38, other 33, arithmetic 12, literal-map 7.
  The strict v0-string slice is 16 pairs / 9 functions. The toolchain adds 313
  local pairs; the permissive v0 subset is 52 on four gimli case-folding
  functions with loops.
- Local Rust contract annotations are absent: the toolchain `rust-src` has
  **one** `#[ensures` and no `#[requires]`. The Rust contracts feature is
  experimental and the std verification campaign lives in a separate fork.
- Solver research (2026-11-27): **OxiZ** is a pure-Rust SMT with CHC/Spacer and
  machine-checkable proofs (DRAT, Alethe, LFSC); **AY** is a proof-carrying
  SMT/CHC workspace with inductive-invariant certificates; **Kani**,
  **Creusot**, **Prusti**, **Verus**, and **Flux** are Rust verifiers with
  contracts; Kani has function/loop contracts and the Rust std campaign
  verified 989 contract-annotated functions. Datalog engines: `cozo-ng`
  (runtime, heavy), `egglog` (equality saturation, not provenance), `datafrog`
  (bare join engine), `Nemo` (archived July 2026).

## Constraints

- One logic, one ledger; the answer path stays Datalog.
- No C/C++ dependency; pure Rust is acceptable for an oracle harness.
- Refusal before guess; every clause a span; certificates check without a
  re-run.
- No burden on the user to learn a new notation.
- The HTML5 book stays at 0 conflicts; the prose gold stays exact.

## Voices

### Carmack

Do not build a prover. Datalog is the prover; the missing 200 lines are a
translator from a body to facts. Take the smallest corpus that already exists —
the test asserts — and emit `assign`, `guard`, `return`, and `call` facts with
spans. Let the closure derive; if a rule is missing, refuse by name.

Use OxiZ as a **differential oracle**, not a dependency of the engine: run it
on the same obligation in a measurement harness and report agreement. That
gives an independent check without a second answer path. The mutation set is
the unit gate; the toolchain's 313 pairs are the coverage measure.

### Hiley

The judgment `body ⊨ contract` is one relation. The contract is the observed
claim; the body is the effect sequence; the proof is the shadow the closure
casts. A separate verifier would be a second ontology, and the sync hook
between them would be the tell.

The oracle is a shadow of a shadow: it measures the proof, it does not become
it. Keep it outside the answer path, and keep the certificate the only thing
the answer cites.

### Data

The "no abstraction without a consumer" rule, read literally, stalls the
capability because the consumer is the goal, not a corpus. Read it as
**"no abstraction without a falsifier and a bounded claim"**: mutants, an
external coverage measure, and an explicit refusal boundary. Then the prover
is admissible without pretending generality.

The contract source must be evidence the user already produced: doc sections,
tests, and (when present) Rust contract attributes. The one `#[ensures]` in
the toolchain is the honest count; do not design for a corpus that is not
there.

## Dialectic

They agree: the Datalog closure is the prover; the work is a translator; the
oracle is a measurement; the user writes no new notation.

They disagree on the rule change. Carmack and Hiley treat the rule as a
governance constraint; Data treats it as a claim about evidence. Resolved by
making the amendment explicit: the rule becomes *consumer **or** falsifier with
a bounded claim*, and the bound is recorded in the same commit.

## Critique

The first brainstorm assumed a value corpus that does not exist at ≥30
coverable pairs. The deeper error was calling the missing layer a "prover".
Datalog already derives and proves; the missing layer is the **code
translator** and the **semantic rules**. That is smaller, fits the
architecture, and is measurable.

The second error was the invented `// contract:` notation. The ecosystem is
standardising Rust contracts (`#[requires]`/`#[ensures]`) and the tests already
state values. A new notation is labor with no corpus.

## Decision

1. **Amend the rule.** An abstraction needs a consumer, **or** a falsifier and
   a bounded claim. This note is the record of the amendment.
2. **Build a translator, not a prover.** The body emits ledger facts; the
   closure proves; `check` verifies.
3. **Contracts come from existing artifacts.** `# Safety`/`# Panics`, test
   asserts, and Rust contract attributes when present. No authored notation.
4. **OxiZ (or AY) is a differential oracle**, never the answer path. Kani and
   the Rust std campaign are corpus and prior art.
5. **Self-improvement.** Rheo audits its own repository: contract coverage,
   value asserts, signature mismatches. The 14-pair prose run is the example of
   a wrong path the self-audit would have caught.

## Tasks

- [ ] **1a Translator.** Straight-line and `match` arms over `i32`/`bool`/
   string literals produce `assign`, `guard`, `return`, `call` facts with
   spans. A body that cannot be delimited refuses.
- [ ] **1b Projection.** The contract is a query; the closure derives or
   refuses. No rule → a named refusal.
- [ ] **1c Contract source.** Test asserts first (`assert_eq!(f(literals),
   literal)`); `# Safety`/`# Panics` already; Rust attributes when present.
- [ ] **1d Oracle.** OxiZ harness on the same obligations; report agreement,
   disagreement, and oracle refusals. Not a dependency of the engine.
- [ ] **1e Gate.** 40 mutants, 0 false accepts; the 313 toolchain pairs as
   coverage/refusal; book 0; prose gold exact.

## Falsifier

The translator cannot produce a proof for any test pair; the oracle disagrees
on a mutant; a body is reported satisfied without a cited step; the book moves.

## Sources

- Whitepaper §2, §4, §5, §8, §9.
- `src/contract.rs`, `tests/contract_mutants.rs`, `tests/value_contract_scan.rs`.
- Perplexity searches, 2026-11-27: OxiZ (`crates.io/crates/oxiz`,
  `docs.rs/crate/oxiz-proof`); AY (`github.com/alabsystems/ay`); Kani
  (arXiv 2607.01504); Rust std verification (arXiv 2606.17374); Creusot/Prusti/
  Verus/Flux; cozo-ng, egglog, datafrog, Nemo (archived 2026-07-13).

## Addendum (2026-11-27): the consumer rule is relaxed

The maintainer has relaxed "no abstraction without a consumer" for work that
serves the Data-like goal. The guard is now: **a falsifier, a bounded claim,
and a named refusal boundary**. Capability may precede a corpus.

The first build under the relaxed rule is the 1a closure/iterator evaluator for
the 14 measured pairs (`sanitize_name`, `compact_quote`, and the other
`chars().map(...)`/`collect()`/`format!` bodies). The claim is bounded: these
pairs and a mutation set, not general Rust. The refusal boundary: anything
outside the declared expression and method set, any opaque call, any macro
other than a single-interpolation `format!`, any loop the IR cannot unroll,
and any float.
