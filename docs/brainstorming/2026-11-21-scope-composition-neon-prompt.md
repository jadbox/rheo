# Neon prompt — scope composition and the next grounded-LLM gate

Context: `rheo-llm` is a Datalog-shaped exact reasoner with a lexicon translator.
The motto is one complex, many projections. The argument model encodes scope as
relations:

```text
scopes(argument, scope).
holds(scope, claim).
```

The projection rule was:

```text
scoped_claim(?a, ?c, ?s) :- asserts(?a, ?c), scopes(?a, ?s).
```

Measured on a namespaced union of seven fixtures (`argument.rhl` plus six
Dzogchen slices, 257 declared facts, 21 raw rules):

- old rule: 394 facts (257 observed, 137 inferred);
- strict rule adding `holds(?s, ?c)`: 332 facts (257 observed, 75 inferred);
- exactly 62 false projections, equal to the per-slice sum of
  `|asserts| * |scopes| - |held pairs|`;
- witness: `scoped_claim(a_outer_inner, c_outer_stages_separate, s_inner)` was
  proven while `holds(s_inner, c_outer_stages_separate)` was unknown.

The old rule also produced one false gold expectation in the argument seed and
one in the continuum slice. Both are corrected; the strict rule is now in all
seven fixtures.

A second measured fact: 41 of 80 asserted claims have no `holds` fact at all.
The leak previously hid this by projecting every asserted claim into every
declared scope.

Relevant files: `docs/whitepaper.md`, `docs/philosophy.md`, `docs/testing.md`,
`docs/decisions/0031-argument-corpus.md`,
`tests/dzogchen_composition.rs`, `tests/gold/dzogchen-outer-inner.rhl`.

Questions:

1. Is `asserts ∧ scopes ∧ holds` the right compositional law for scope, or
   should scope qualify the atom (or be a modal dimension) in this fragment?
   State the failure mode of each choice.
2. Is partial scoping legitimate, or should every asserted claim be required to
   have at least one `holds(scope, claim)` fact? What is the minimal gate?
3. For a grounded LLM whose only authority is the proof, which next step tests
   the thesis more sharply: a deterministic proof-to-text realizer that can
   only speak proven atoms with citations, or model-proposed clause admission
   on a new page with a source-attested gate? Choose one and name the falsifier.
