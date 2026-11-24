# General-purpose reasoning for code generation

**Status:** brainstorming. The aim is one reasoning engine, not a codegen
pipeline per language or domain.

## Reframe

Code generation is **constructive abduction over attested transformations**:

> Given a goal `G` and background knowledge `K` (sources, structure, types,
> constraints, tests), find a derivation `K ∪ A ⊢ G`, where every assumption
> `A` is an attested fragment, a discharged side condition, or a verified
> parameter. The program is the derivation's realizer.

The engine does not know “web server” or “Rust.” It knows goals, pre/post
conditions, fragments, oracles, and proofs.

## The general loop

```text
interpret   request -> goal (artifact, behavior, constraints, examples)
retrieve    structurally similar attested fragments
abduce      missing links: function, import, type, parameter, test
plan        a composition of transformations with pre/post conditions
discharge   side conditions: types (LSP), numbers/resources (LP/SMT),
            finite choices (SAT/MILP), behavior (tests/benchmarks)
verify      assemble and run the hard verifier
refine      a failure is a counterexample: add a constraint, choose another
            proof, or refuse
certify     the derivation, source hashes, oracle results, and verifier hash
retain      the case (goal, proof, failure) for analogy and learning
```

This is **CEGIS** with proofs: propose, verify, use the counterexample, repeat.

## One substrate

Represent every artifact as a typed node in a provenance graph:

- spans and source regions;
- symbols, types, signatures, references;
- transformations with pre/post conditions (`merge`, `bind`, `substitute`,
  `rename`, `introduce-import`, `fill-hole`);
- obligations (type, resource, test, behavior);
- certificates and counterexamples.

A rule is admissible only if a source attests it or an oracle discharges it.
The same graph serves questions, prose rules, form retrieval, and code.

## Oracles, not branches

The engine asks:

- **LSP/compiler**: does this type-check? what references must change?
- **LP/SMT/MILP**: which numbers or finite choices satisfy the budgets?
- **tests/benchmarks**: does the behavior hold within the bound?
- **sources**: which attested fragment realizes this step?
- **WordNet/grammar**: does this prose rule apply?

The engine branches on **proof state and schema**, never on a language name, a
framework name, or an artifact-kind list. New domains arrive as sources and
oracles.

## Analogy and learning

- **Retrieve by structure**, not surface names: a goal’s shape (artifact,
  effect, input/output, constraints) maps to source fragments.
- **Retain cases**: a successful derivation and a failed counterexample are
  both memory. A later goal retrieves the closest case and adapts it.
- **Induce a rule only with a proof obligation** and a held-out gate. A repeated
  derivation may become a reusable lemma; an unproved guess does not.

## Why this is more general than LP + LSP

LP chooses numbers; LSP checks structure. Neither decides *what to build* or
*which attested step comes next*. The proof search does. LP/LSP become two
oracles among several, and the same loop covers code, prose, forms, and
questions.

## First slice

- One goal type: `make a program with behavior B under constraints C`.
- A derivation of 3–5 attested steps (retrieve server, retrieve template,
  substitute content, bind a part, import a dependency).
- Each step carries a source span and a pre/post condition.
- Type-check with LSP; run one test; certificate names every step and result.
- A failing test is fed back as a counterexample that rejects the step, not a
  lower score.

**Falsifier:** a branch on a language or artifact name; a step without a source
or oracle; a model in the answer path; a failure that only lowers a score; a
program without a derivation certificate.
