# Logic LLM review: the proof ledger and its Cartesian residues

**Date:** 2026-11-21
**Status:** Advisory review; naming accepted; explicit closure (0027), canonical roots (0028), hypothesis labels (0029), and translator admission (0030) implemented.
**Naming:** The engine crate is `rheo-reason`; `rheo-llm` is the interface.
**Question:** Is the engine becoming an elegant logic LLM, or a fast Datalog
engine with a philosophy wrapper?

## Context

- The engine has **183 tests** (66 unit + 117 integration), R0–R7 gates met.
- R3.2b shared assumption pages: 100 affected branches on 20k facts cost
  **0–16 KB** live and **49.3 MB** peak instead of **1.946 GB / 1.99 GB**;
  creation **90.41 ms → 0.109 µs**, first affected query **5.632 µs**.
- The shared path is now narrow: positive assumptions that introduce **new
  atoms**. Existing-atom assumptions fall back to the full snapshot. In the
  randomized differential gate, **24/60** generated branches shared and
  **36/60** fell back; **1,732** ground answers matched.
- The randomized gate found two real proof-DAG defects: a non-topological
  premise after a tier upgrade, and root corruption after node removal. The
  current fix keeps alternate roots and normalizes rule tiers.
- The translator is a closed lexicon with a definitional gate: P = R = F1 =
  1.0000 on held-out records; the frozen Qwen3VL proposer adds **0** coverage.
- The reasoner is explicitly **not** a neural language model. It is an exact
  reasoner plus a separately measured translator.
- The whitepaper claims three tiers (`Observed`, `Inferred`, `Predicted`) and a
  richer `Origin`; `Origin` is not implemented in this crate.
- Branch assumptions are labelled `Predicted`. NAF treats a missing lower-stratum
  atom as false. There is no explicit closed-world declaration.
- The asserted "certificate roots are chosen in canonical order" is stronger
  than the code: roots are chosen by upgrade/insertion order. The randomized
  tests skip certificate-root equality when an atom has several valid supports.

## Topics

1. Is the fact table a Cartesian entity registry, or the explicate ledger of one
   complex?
2. Does NAF conflate absence of evidence with evidence of absence?
3. Is a total three-tier order enough for observed, remembered, inferred,
   hypothesized, predicted, and unsupported?
4. Should the proof ledger choose a root by insertion history, or by a canonical
   support relation?
5. Is the translator a separate Cartesian stage, or an observation-to-hypothesis
   admission process over the same ledger?
6. Which evidence comes next: the Dzogchen corpus, or a smaller argument and
   abduction corpus that tests the missing semantics first?

## The conversation

### 1. The table

**Carmack.** We have a `BTreeMap` of ground atoms and a proof graph. That is a
registry. The philosophy says no entity registry before dynamics. Are we just
renaming a database?

**Hiley.** A registry of *distinctions* is not a registry of *objects*. The fact
table is the explicate order: what has been distinguished at this resolution.
The implicate order is the rule/term/proof complex that generates it. The
question is whether the table is the only addressable reality. Today it is: a
query reads facts, rules are the only flux, and a branch is a second table.
That is a discrete explicate projection, not a field. It is honest if we say so.

**Carmack.** Then the claim "one complex" is doing less than it sounds. A rule
closure is a monotone operator; a proof DAG is its shadow. That is a clean
engine. But the moment we add a translator, a branch cache, and a proof-root
history, we have three representations of the same distinction. That is where
the bugs came from.

**Hiley.** Agreed. The fix is not to add a field. It is to make the one ledger
carry all the relations: supports, not a chosen root; roles, not a single max
tier; closure, not silent absence.

### 2. Absence

**Carmack.** `allowed(?x) :- user(?x), !blocked(?x)` with no `blocked` fact
returns `allowed(alice)` as `Inferred`. On a web page, that is a closed-world
assumption. Is it load-bearing or a bug?

**Hiley.** It is a bug if the text is open. "Not mentioned" is not "denied."
The engine already has strong negative facts (`!blocked(bob)`). NAF should not
borrow the same sign for a different epistemic act. Absence is a statement about
the model's evidence, not about the world.

**Carmack.** We can restrict NAF to predicates explicitly declared closed. That
is a parser and schema change, not a reasoner rewrite. Existing examples declare
`closed blocked/1` and keep their results. Undeclared absence becomes `Unknown`
or a refusal. One new keyword buys a lot of honesty.

**Hiley.** That is the right scale. A closure declaration is a boundary
condition on the explicate projection. It does not require a new logic.

### 3. Tiers

**Carmack.** We have three tiers. The philosophy names five roles. Do we need
five?

**Hiley.** Not as a total order. `Observed`, `Remembered`, `Inferred`,
`Hypothesized`, `Predicted`, `Unsupported` are different **roles**, not rungs on
one ladder. A fact can be observed and inferred at once. A branch assumption is
hypothesized, not predicted: a prediction is about the actual future; a
counterfactual assumption is an intervention. The current max-join erases that.

**Carmack.** A full bilattice is a research project. We can add one distinction
now: branch assumptions become `Hypothesized`/`Hypothetical`, and `Predicted`
is reserved for a forecast in the actual world. Keep the total order as a
projection for query ranking, but preserve the detailed role on the support.
That is one label and one mapping table, testable without changing closure.

**Hiley.** Yes. Do not build five lattices before a corpus needs them. But stop
calling an assumption a prediction. The vocabulary is the design.

### 4. Roots

**Carmack.** The random test exposed the real issue: when an atom has two
supports, the answer root depends on insertion order. We patched topology with
alternate roots. That is a history, not a canonical choice. Is that acceptable?

**Hiley.** The proof is a relation, not a chosen shadow. Keep the support set;
choose the displayed root by a canonical rule: highest tier, then lowest
structural node hash. Then two rebuild orders produce the same answer root. The
alternate roots become what they should have been: supports, not accidental
history.

**Carmack.** That is a clean gate: reverse the clause order; state and proof
hashes stay equal, and the answer root stays equal. Cost: store or compute a
node hash once. No new logic, no new semantics.

### 5. Translator

**Carmack.** The translator is a separate pipeline: lexicon, model proposal,
definitional gate, then clauses. Is that a Cartesian split?

**Hiley.** It is a provenance boundary, not a split, as long as the candidate is
represented as a hypothesis. Today the candidate lives outside the ledger and
enters only after the gate. That is safe but opaque. Make the candidate a
`Hypothesized` clause with its span and basis; the gate is a proof obligation;
acceptance adds an `Observed` clause. Same ledger, explicit admission.

**Carmack.** That also gives the next evidence a shape: measure proposal recall
and gate precision on a harder split, not another closed lexicon. The frozen
model currently adds zero coverage; until it beats the deterministic control on
a real split, it is interface work, not a reasoner capability.

### 6. Next evidence

**Carmack.** The Dzogchen corpus is expensive and parked. The engine has no
scope, no refutation, and no explicit hypothesis role. Running a 245-page OCR
through it now would force ad-hoc predicates. Build a 30–50 record argument and
abduction corpus first: a claim, a reason, a scope, an omission, a refutation.
Then the Dzogchen chapter is a hard test, not a rescue.

**Hiley.** Agreed. The corpus should test the distinctions we just named:
absence versus denial, hypothesis versus prediction, support versus chosen root.
A corpus that only tests more technical vocabulary repeats the HTML5 success
without touching the logic LLM's hard problem.

## Critique

**Where Carmack is right.** The engine is already a good discrete reasoner. The
next move should be the smallest semantic gate that removes a false claim, not a
field rewrite. Explicit closure and canonical roots are both small, testable,
and general. The branch-sharing work is done enough; chasing retraction overlays
without a many-retract consumer is optimization theatre.

**Where Carmack is too narrow.** "One keyword" understates the test surface.
Explicit closure touches parser, schema validation, NAF evaluation, retraction,
branches, `.rheom`, and every example that relies on absence. That is a gate, not
an afternoon. It is still the right gate.

**Where Hiley is right.** The proof is a relation; the chosen root is a
projection. A canonical support-set ledger is more elegant than alternate-root
history, and it would have prevented the random-test bug. Roles are not a total
order; at least hypothesis and prediction must separate.

**Where Hiley is too abstract.** A full five-role bilattice or a Clifford field
rewrite is not justified by the current corpus. The reasoner's discrete closure
is the correct explicate layer for a logic LLM. Do not replace it with a field
because the philosophy uses the word "implicate."

**What both missed.** The translator's *refusal* is a first-class result. The
engine should make refusal and unknown as inspectable as proof. A logic LLM that
cannot show why it refused is only half a ledger.

## What changes

1. **Explicit closure (implemented 2026-11-21).** `closed predicate/arity.` is
   required for every negative rule body; strong negative facts and queries are
   exempt. `.rheom` v3 carries the closure set and rejects a negative rule
   without it. Gate: an open predicate with a missing fact cannot produce a
   negative-derived `Inferred` answer. Met in `0027`.
2. **Hypothesis is not prediction (implemented 2026-11-21).** Branch
   assumptions are `Hypothesized`; rule consequences under them are
   `Hypothetical`; `Predicted` is reserved for an actual forecast. Gate: branch
   hashes unchanged; labels change; a branch assertion is never called a
   prediction. Met in `0029`.
3. **Canonical root selection (implemented 2026-11-21).** Every distinct rule
   support is kept; the answer root is chosen by highest tier, then lowest
   structural node hash. Gate: reverse rule order; state, pointwise, proof, and
   root signature equal. Met in `0028`.
4. **Translator admission (implemented 2026-11-21).** Represent a candidate
   clause as `Hypothesized` with its span and basis; the definitional gate is its
   proof obligation. Accepted clauses enter as `Observed`; rejected candidates
   leave no fact. Met in `0030`.
5. **Evidence order.** A 30–50 record argument/abduction corpus (claim, reason,
   scope, omission, refutation) precedes the full Dzogchen OCR. The Dzogchen
   chapter is the hard test once scope and hypothesis have a semantics.
6. **Stop.** No retraction overlay, no five-tier bilattice, no Clifford field
   rewrite until a consumer and a failing test justify each.

## Falsifier

A two-fact program:

```prolog
user(alice).
blocked(bob).
rule allowed(?x) :- user(?x), !blocked(?x).
```

With `blocked` not declared closed, `allowed(alice)` must be a refusal. **Met**
in `0027`: the rule is refused at the rule line unless `closed blocked/1.` is
declared.

For canonical roots: two rules support the same atom at the same interval.
Reverse the rule order. The proof hash and the structural root signature must
stay equal. **Met** in `0028`.

## Executive overview and insights

The engine is not a Cartesian object registry; its fact table is the explicate
ledger of one closure, and that is the right discrete layer for a logic LLM. The
Cartesian residues were elsewhere: absence was treated as denial and a proof
root followed insertion history. Both are now explicit schema/canonical-root
decisions. Hypothesis and prediction are separate labels.

Explicit closure, canonical roots, the hypothesis/prediction split, translator
admission, the **small argument corpus**, and the **Dzogchen Introduction**
corpus are met. The argument corpus adds scope, omission, and prasanga
refutation; the Introduction applies the same model to a real doctrinal text,
first to the sutra/tantra distinctions and then to tantra as continuum and the
two stages. The engine and translator are measured separately. The next evidence
gate is Introduction pages 23–26, the remaining chapters, and the full 245-page
OCR. Branch page sharing is already a
measured win on its narrow pattern; it should not expand until a real
many-branch consumer appears.
