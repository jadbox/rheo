# Fold-finding: displaying unities versus inventing them

**Status:** brainstorming. The dream is a reasoner that finds the higher-order
unity behind a mass of detail — in code, in a paper — and cuts what the unity
does not need. This note separates what the engine already does, what it could
do next, and the trap in between.

## What already exists

`src/fold.rs` is the implicate/explicate law in miniature: a **fold** is a
canonical rule schema plus the ground instances it produced, and the ground
proof DAG is the unfolded view. `CutView::from_roots` and `cut_by_query` close
a root over its premises, so "what this conclusion actually rests on" is
already a computation, not a metaphor.

`scripts/self-simplify.py --unity` measures how far one law reaches:

```text
experiments/self-improve/cases.rhl: 22 rules, 425 derived, 19.3 each,
  widest retained x56
tests/gold/fizzbuzz.rhl:            19 rules,  72 derived,  3.8 each,
  widest reachable x24
tests/gold/html5-paraphrase.rhl:     3 rules,   2 derived,  0.7 each,
  widest interactive_element x1
33 fixtures: 700 derived atoms from 91 kept rules (7.7 each)
```

A rule with one instance is a fact wearing a rule's clothes. A rule with fifty
is a fold worth naming. That ratio is the cheapest available measure of unity,
and it needs no new theory.

## The two operations

1. **Display a fold.** Given rules, group their ground instances. Done; it is
   the `fold` command, and it is exact because every instance is a proof node.
2. **Invent a fold.** Given two rules, find the schema that covers both.
   Not done. This is where the dream actually lives, and its symbolic name is
   anti-unification: the least general generalization of two rules.

Operation 2 is the one that reduces complexity, because it removes a law
without removing a derivation.

## The trap, measured

Two real rules from `tests/gold/rust-ownership.rhl`:

```text
rejected(?s, aliasing) :- shared_borrow(?s,?b), mutated_through_shared(?s,?b).
rejected(?s, aliasing) :- shared_borrow(?s,?b), mutable_borrow(?s,?b), overlap(?s,?b).
```

Their least general generalization drops everything but `shared_borrow`. Fed a
snippet `s6` with a shared borrow and nothing else:

```text
                     two rules   lgg
rejected(s4, alias)  proven      proven
rejected(s5, alias)  proven      proven
rejected(s6, alias)  unknown     proven   <- invented
```

The invented fold is smaller and wrong. Anti-unification always generalizes;
whether the generalization is *entailed* is a separate question, and only the
closure answers it. So the law for operation 2 is: propose the generalization,
then re-derive and compare. A candidate that derives anything the original did
not is refused. That is `self-simplify.py`'s existing shape — delete, recompute,
compare — with the deletion replaced by a widening.

## Prose

A paper has the same two operations if, and only if, its claims become atoms:

| prose | ledger |
| --- | --- |
| sentence | ground atom with a span |
| argument step | rule |
| stated conclusion | root |
| logical core | support closure of the roots |
| cut candidate | an observed atom in no root's support |
| inconsistency | `φ` and `¬φ` in one interval, or a root with no support |

The inconsistency test is exact once the claims are atoms, and it is the one
thing a prose editor cannot do: two sentences that contradict each other in the
same interval are a contradiction regardless of tone or section.

The blocker is the first line of that table. Without the measured translator —
closed lexicon, span on every clause, refusal on ambiguity — "find the core of
this document" is string matching with a philosophical vocabulary. The core
computation is ready; the reader is not.

## What this is not

The geometric Clifford bridge was built and deleted (R5) after measurement. The
fold here is combinatorial: a substitution and an instance set. Non-commutative
algebra explains nothing about a paper's redundancy that a closure comparison
does not already explain. Reintroducing it needs a measured win, not an
analogy.

## The core is not unique

A closure admits many minimal forms. Deleting one of two overlapping rules, or
the other, preserves the model equally well. So the honest product is *a*
minimal core with its proof, never *the* essence. What is invariant is the
closure; the fold that presents it is chosen, and the choice should be shown,
ranked, and reversible.

## Next measurements

1. Anti-unification over rule pairs in the 33 fixtures: how many proposals
   survive the closure check, and how many rules they remove.
2. Prose core on a document whose claims are already `.rhl` — the whitepaper's
   provenance section — counting sentences outside the support closure of its
   declared conclusions. This one is blocked on translator coverage per
   sentence, not on the engine.

## Measured: anti-unification over the corpus

`scripts/self-unify.py` computes the least general generalization of every
rule pair sharing a head predicate, then asks the engine two questions: does
adding the parent derive anything new, and does replacing both originals with
it leave the model identical?

```text
33 programs, 88 pairs with a shared body atom
78 refused: the parent derives atoms the originals do not
 7 variants: one rule already subsumes the other (canonicalization's job)
 3 compressed on their own fixture
 0 entailed but not replaceable
```

The three compressions do not survive scrutiny:

- `html5-paraphrase.rhl` — a literal-order variant, which compaction already
  merges. No new law.
- `rust-ownership.rhl` and `rust-ownership-boundary.rhl` — the parent
  `rejected(?s, aliasing) :- mutable_borrow(?s,?a,?b), overlap(?s,?c,?d)`
  reproduces the fixture and fails on a snippet with one mutable borrow and one
  overlap, where both originals answer `unknown` and the parent answers
  `proven`. `--selftest` reproduces that refusal.

So the useful yield is **zero** on this corpus, and the reason is structural,
not accidental. Anti-unification only ever weakens a clause: it drops body
atoms and replaces differing constants with variables. In a monotone fragment,
weakening a body adds bindings and weakening a head adds instances, so the
parent's closure is always a superset. Equality requires that nothing was
actually weakened — which means the two rules were variants, the case
canonicalization already collapses.

Anti-unification cannot compress without widening. That is the law.

Two honest limits on that conclusion. The corpus is hand-minimized, which is
the worst possible input for a redundancy finder; a translator-generated ledger
from prose would carry accidental variants and could behave differently, and
that is the measurement worth running next. And the yield being zero says
nothing about the parent's *explanatory* value: naming the shared skeleton of
two rules that do not unify is a refutation a knowledge-base author can act on,
and this corpus produced 78 of them.
