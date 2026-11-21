# 2026-11-21 — Fold/unfold projection: the implicate cut

## Question
Should the next phase add a read-only **fold/unfold proof projection** over the
existing closure, so one rule schema is the implicate fold and a query/scope/
interval is the explicate cut?

## Evidence

*The Undivided Universe*, chapter 15, PDF pp. 350–365:

- implicate/enfolded order vs explicate/unfolded order, pp. 353–355;
- the hologram and the ink-droplet model, pp. 353–359;
- the holomovement: stable forms are recurrent unfoldments, p. 357;
- the implication parameter: degree of enfoldment, p. 360;
- explicate structures have separate parts in external relations; implicate
  structures have the whole enfolded in each part, p. 361;
- order as similar differences and different similarities; order of orders,
  pp. 362–363;
- the algebra of transformations and projection operators, pp. 363–365.

Engineering evidence:

- `Knowledge` already has canonical rules and a ground proof DAG. A rule is
  already a schema with many ground instances.
- The Rust probe has **9 rules** covering **20 snippets**; the Dzogchen corpus
  has **3 canonical rules** over six slices; the 100k benchmark closes in about
  **0.96 s**.
- `tests/gold/rust-ownership.rhl` and `dzogchen-paths.rhl` give small, exact
  folds; `.rheom` already certifies the ground closure.
- The current proof render repeats the same rule schema for every instance.
  There is no folded view and no cut API.

## Constraints

- One complex, one proof DAG, one certificate; no second execution model.
- A fold is a **view**, not new semantics. The ground proof DAG remains the
  authority.
- `unfold(fold(P))` must equal the ground proof DAG (node partition and proof
  hash).
- A cut must name its selector and must not silently drop a needed premise.
- No GA, no training, no new ontology, no certificate format change in the first
  slice.
- Data check: a fold without exact instance coverage is not an explanation.

## Voices

### Carmack

Start with a read-only view over the proof DAG. Group `Support::Rule` nodes by
canonical rule; the schema is already in the engine; the instances are the
ground nodes. That is a small, testable layer.

Measure three things: folded render bytes vs ground render bytes, fold/unfold
time, and whether a cut can answer a query without materializing the whole
closure. If the folded view is larger or slower, delete it. Do not touch
`.rheom` until the view wins.

### Hiley

The fold is the implicate order: the rule is enfolded in each instance. The
ground proof is the explicate cut. The substitution is the relation that must
be preserved; a list of instance ids is not enough.

A cut is lawful only if it preserves the whole relation for the selected
region. If a cut removes a premise that the proof needs, it is not a projection;
it is a truncation. The view must show the schema, the substitution set, and the
boundary.

### Data

I will accept a fold only if every ground rule node belongs to exactly one
instance, every instance unfolds to the same proof node, and the schema cites
its source span. A fold that summarizes without exact coverage is a story.

For a cut, I need the selector, the included roots, and the excluded roots. If
the excluded set is unknown, the answer is not verified.

## Dialectic

They agree on a read-only view first and an exact unfold gate. They agree the
ground proof remains the authority.

They disagree on what counts as the whole. Carmack treats the rule schema plus
instances as the whole; Hiley insists the substitution relation and the cut
boundary are part of it. Data resolves this with a concrete proof obligation:
schema + instance map + selector + coverage.

The evidence that settles it: on Rust and Dzogchen, `unfold(fold(P))` has the
same proof hash, every rule node is covered once, and the folded render is
smaller. If not, stop.

## Critique

“Implicate order” is a metaphor here. The engineering object is a **proof schema
plus a substitution map plus a cut selector**. Do not add a new ontology or a
geometric algebra to justify it.

The second assumption is that folding is compression. It may be an explanation
win even if the bytes are similar. Measure both, but do not confuse them.

## Decision

**Accept a read-only FoldView over the existing proof DAG.** No new engine
semantics, no certificate format change, no model proposal yet.

```text
rule schema (implicate fold)
    -- substitution instances -->
ground proof DAG (explicate)
    -- query / scope / interval / branch cut -->
selected proof (explicate cut)
```

## Tasks

- [ ] Define `Fold` and `Cut` types over `Knowledge`:
      rule schema, instance node ids, substitutions, spans, head predicate.
- [ ] Group every `Support::Rule` node by canonical rule; assert each belongs to
      exactly one fold.
- [ ] `unfold(fold)` returns the ground nodes; `unfold_all` reconstructs the
      proof DAG; proof hash and node set equal.
- [ ] Cut by predicate, scope, interval, and query root; verify every included
      proof and no missing premise.
- [ ] Render folded vs ground proofs; measure bytes and fold/unfold time.
- [ ] Run on Rust ownership, Dzogchen paths, and the 100k benchmark.
- [ ] If the gate passes, add `rheo-llm fold` and a folded explanation.
- [ ] Only then consider a folded `.rheom` section or model-proposed folds.

## Falsifier

Folded render is larger or slower than the ground render on the measured corpus;
`unfold(fold(P))` loses or duplicates a node; a cut needs the full closure; a
fold cannot name its substitution set; or the explanation is only “rule 3.”

## Sources

- *The Undivided Universe*, Bohm and Hiley, chapter 15, PDF pp. 350–365.
- `src/proof.rs`, `src/reason.rs`, `src/complex.rs`.
- Rust ownership and Dzogchen fixtures; 100k benchmark in `tasks.md`.
- Data profile: Perplexity search, 2026-11-21 (fictional character; review voice).
