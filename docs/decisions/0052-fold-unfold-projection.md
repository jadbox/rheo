# 0052 — Fold/unfold proof projection

**Status:** Accepted (proof-view evidence, 2026-11-21).
**Context:** A rule schema is already a fold: one pattern with many ground
instances. The engine rendered every instance separately and had no cut view.
Chapter 15 of *The Undivided Universe* (PDF pp. 350–365) supplies the vocabulary:
implicate/enfolded order, explicate/unfolded order, the holomovement, and the
implication parameter. The engineering object is narrower: a **rule schema + a
substitution map + a cut selector**.

## FoldView

`src/fold.rs`:

- groups every `Support::Rule` proof node by canonical rule;
- records the schema, head predicate, instance node ids, substitutions, and
  source spans;
- asserts each rule node belongs to exactly one fold;
- `unfold` is the instance list; the ground proof DAG is unchanged.

## CutView

A cut selects roots by predicate or query and includes the full premise
closure. `CutView::verify` checks:

- every root is in the cut;
- every rule premise is in the cut;
- every cut node is reachable from the roots;
- folds are marked `partial` when only some instances are included.

CLI:

```text
$ rheo-llm fold tests/gold/dzogchen-paths.rhl --predicate scoped_claim
cut roots=13 nodes=40 folds=1
rule 1: scoped_claim(?v0, ?v1, ?v2) :- asserts(?v0, ?v1), holds(?v2, ?v1), scopes(?v0, ?v2)
  instances=13 (partial)
```

## Evidence

```text
fold view: rust folds=8 rule_nodes=21 ground_bytes=4201 folded_bytes=1280 cut_nodes=2
fold view: dzogchen folds=3 rule_nodes=23 cut_nodes=4
fold view: 10k facts folds=1 instances=9999 build_ms=1.811
```

- Rust: **8** rule schemas cover **21** rule nodes; folded render is **1280**
  bytes vs **4201** ground bytes (**3.28×** smaller).
- Dzogchen paths: **3** canonical rules cover **23** rule nodes; a query cut
  keeps 4 nodes.
- 10k chain: one fold, 9,999 instances, fold build **~1.8 ms**.

## Boundary

- Read-only view; no closure, hash, proof, or certificate change.
- Rule nodes only; observed facts are leaves and are not folded.
- Cut selectors: predicate and query root. Scope/interval cuts are deferred to
  a selector layer; the generic `from_roots` path already supports them.
- No model-proposed folds yet. No `.rheom` format change.
- The metaphor ends at the data structure: schema, substitution, cut, coverage.
  No GA, no new ontology.

## Falsifier

`unfold(fold(P))` loses or duplicates a node; a fold cannot name its
substitution set; a cut omits a premise or includes an unreachable node; folded
render is not smaller; fold build is not bounded at 10k.

## Consequences

- The engine can explain “one rule, N instances” without repeating the proof
  tree.
- Model-proposed folds become the next possible step: one schema, many
  instances, gate every instance.
- The parser remains deferred; the fold view does not require it.
