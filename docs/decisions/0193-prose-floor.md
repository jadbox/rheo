# 0193 — The natural-prose floor and the cross-projection focus

**Status:** accepted (D1 audit, 2026-12-05)
**Scope:** prose entailment after S5.2 and decision 0192

## Evidence

A stratified 100-sentence audit (50 `docs/whitepaper.md`, 50 *The Undivided
Universe*) under the six-rule closed set (definitional chain, property
inheritance, negative inheritance/Cesare, transitive reduction,
sentence-local `therefore`, modus ponens with an asserted antecedent) found:

- **0 / 100 derivable** (0.0%); 12 close-misses, 88 not derivable.
- The strongest close-miss is **modus tollens** (book p244); adding it alone
  gives **1 / 100 = 1%**, still below 5%.
- The other close-misses need unstated physics/math bridges, a cross-sentence
  causal rule, an unasserted or reversed antecedent, or a normative
  conclusion.
- The nearest genuine definitional chain ("the quantum world is subtle" +
  "subtle means finely woven" -> "finely woven") is **never stated as a
  conclusion**.
- The combined 0/100 gives a rule-of-three 95% upper bound near **3%** for
  this rule set (a stratified sample, not a random one).

This matches the identity correction: the recorded **18 / 2,533 (0.7%)** is
**18 `identity` pairs**, not derivations; the natural book's real derived core
is **0%**. The authored closed corpus `claim-combined.md` is **111 / 265 =
41.9%**, UDR 0.

## Decision

1. **Freeze natural-book core coverage at the measured floor.** Do not add
   `def_eq` term-alias spiders or structural clause projection for natural
   expository prose; the D2 trigger (< 5%) is not met. A natural book states
   each fact once, not its closure.
2. **Direct prose entailment at prose ↔ code/manifest specs.** The derivation
   that does fire is the one-order join: a document's definitional/contract
   claims against the code's declarations, manifests, and tests, where the
   closure is stated. The arch/contract laws already prove this shape with
   two citations. The next corpus is a **cross-projection pair** (spec prose +
   code/manifest), not another book chapter.
3. **Keep the closed-corpus derivation gate.** `claim-combined.md` 41.9%,
   UDR 0 is the positive control; a new prose rule must not lower it.
4. **Code side:** a true equi-join site (two distinct collections, an equality
   key) or a math characterization of the cancellation; the **per-grade
   memoization is a measured loser** (rule 324). The generator and LGG remain
   deferred with their triggers.

### Natural argument audit (C7.525)

The forallx Calgary argument excerpt is a **natural argument corpus with
explicit conclusions**, not an expository book. Measured on the 34-sentence
excerpt: **11 derivations** (modus ponens, modus tollens, contraposition,
absorption) and **1 entailment** (a definitional chain and a synonym). Before
the law, **0 of 11** conclusions were marked `stated`: every derivation’s
consequent or the conclusion carried a pronoun (`she is fast` against
`Jane is fast`).

`mark_pronoun_stated` is the reader-side law: a conclusion may use a pronoun
whose antecedent is the condition’s subject. The witness is the reader’s
`PronounRow`: exactly one candidate, and the row’s sentence contains the
clause. The law only marks `stated`; it never rewrites a claim or a cut. The
Jane argument is now `stated` (`modus ponens`, `Jane is smart => she is fast`),
and the excerpt is **11 derivations, 1 stated**.

Named boundaries:

- a **cross-sentence** antecedent (Hilary’s conclusion `she has not won …`
  refers two sentences back; the row has no single candidate) remains
  `stated=false`;
- a tense/negation surface mismatch (`the world ends today` against
  `the world will not end today`) remains `stated=false`;
- the elliptical disjunctions remain a named refusal (C7.338);
- the FOLIO 0/100 result is a different corpus (quantified/disjunctive story
  premises); it is not refuted by this argument corpus.

The blanket phrase “natural-prose derivation is 0 percent” is therefore
narrowed: **natural-book closure is 0**; a natural argument corpus with stated
conclusions derives its forms and now cites one stated conclusion. The
factual-closure corpus remains absent.

Test: `a_pronoun_conclusion_is_stated`; `logic_corpus` **4**, reader lib
**196**, `compact_render` **47**, `signed_claims` **5**.

### Paragraph-scoped antecedent (C7.526)

The first law used a single preceding sentence; the Hilary conclusion refers two
sentences back, and its candidate set included the group noun `White House`
alongside `Hilary`. The pronoun row is now **paragraph-scoped**: the index splits
each page into paragraphs, and a pronoun sees the current sentence plus the two
preceding sentences in the same paragraph on the same page. A person pronoun
(`he`/`she`/`him`/`her`/`his`/`hers`) keeps only `person` or `unknown` entities;
an `it` keeps the non-person entities. The row is still a bounded candidate
list, not a whole-document antecedent; two or more candidates refuse.

Measured on the forallx excerpt: **11 derivations, 2 stated** — Jane
(`modus ponens`) and Hilary (`modus tollens`:

```
If Hilary has won the election, then she is in the White House.
She is not in the White House.
Therefore, she has not won the election.
```

The remaining boundaries are the tense/negation surface (`the world ends today`
against `the world will not end today`) and the elliptical disjunctions. The
FOLIO 0/100 result is unchanged. Test:
`a_pronoun_conclusion_is_stated` asserts both Jane and Hilary.

### Adjective property instantiation (C7.527)

The Syllogism page states `All men are mortal.`, `Socrates is a man.`, and
`Therefore, Socrates is mortal.`. The adjective conclusion was the exact
0 → 1 miss: all three claims were admitted, the excerpt had 0 unparsed, and no
law joined a definition with a property. `entailments_with` now fires
`property-instantiation`: a stated `x is C` and a stated `All C are P` (P a
property) give the stated `x is P`. The edge is a proof/review edge; it is not
in the compact cut class, so the conclusion is retained.

Measured:

- Adjective excerpt (3 sentences): **0 → 1** `property-instantiation` edge;
  `essential` 3; no cut.
- Full Syllogism page (429 sentences): `entails.pairs` **6 → 8** (two
  `property-instantiation` edges); `entails.count` (the cut count) stays **2**;
  `core.entailed` stays **2**; `derivations` 15, `stated` 0; `essential` 119;
  sound.
- Falsifiers: a different subject (`Plato is mortal`) and a different predicate
  (`Socrates is a carrot`) fire 0. The noun form (`Socrates is a mortal`) was
  already covered by `definitional-chain`.
- The collective `All men are numerous` + `Socrates is a man` +
  `Socrates is numerous` reports the edge but never cuts the conclusion. The
  distributive/collective boundary is the named gap; a lexical refusal list is
  not added, because the scout’s pair is a stated text claim and the law does
  not invent one.

`READER_VERSION` is bumped from 27 to 28: the entailment set changes, so the
ledger and knowledge cache keys invalidate. Tests: `kind_of_chain` **9**,
reader lib **196**, `compact_render` **47**, `signed_claims` **5**,
`prose_docs` **1**, `consistency_gold` **1**, `logic_corpus` **4**, reader bin
**4**, serve **37**.

### The distributive cut and the collective guard (C7.528)

A **closed collective-adjective class** (`numerous`, `many`, `few`, `several`,
`various`, `countless`, `myriad`, `manifold`, `numberless`, `innumerable`) is
refused by name: a collective does not distribute over its class. The law
therefore never fires on `All men are numerous` + `Socrates is a man`. A
collective outside the class is a named gap, not a silent over-derivation.
`property-instantiation` is now in the compact cut class.

Measured cut receipt:

| Corpus | Before | After the guard/cut |
|---|---|---|
| Adjective excerpt | 0 edge, 3 essential | **1 edge, 1 cut, 2 essential**, sound |
| Full Syllogism page | 8 pair edges, 2 cuts, 119 essential | **8 pair edges, 4 cuts, 117 essential**, sound |
| Cut sentences | — | `Therefore, Socrates is mortal.`; `Conclusion/Consequent: All Greeks are mortal.` |
| Collective excerpt | edge fired, retained | **0 edge, 0 cut**, conclusion retained |

The different-subject and different-predicate falsifiers remain 0. The cut is
the stated conclusion only; the premises remain; `invariance` is sound and
`UDR` is 0. `READER_VERSION` is **29**. Tests: `kind_of_chain` **9**, reader
lib **196**, `compact_render` **47**, `signed_claims` **5**, `prose_docs` **1**,
`consistency` **27+1**, `logic_corpus` **4**, reader bin **4**, serve **37**.

The 25–50 percent code-operation cut remains blocked on a user-named product
with a redundant feature and a green suite; C7.519 is the refusal record.

## Losers

- **Natural-book 40% lossless render:** dead (candidate 26.7% is kept by
  rule 29; lossless ceiling 8.9%).
- **`def_eq`/clause projection for natural prose:** deferred; trigger is a
  natural corpus with a stated chain that measures >= 5%.
- **Modus tollens alone:** 1/100; not enough to change the floor.
- **`analyze_constraints` as a join:** refused (correlated inner, no key,
  cost in callees).

## Falsifier

A natural text with a stated two-premise chain still derives 0; or a
prose↔code/manifest pair with a stated contract fails the two-citation check;
or a new prose rule lowers the `claim-combined.md` 41.9% gate or emits a cut
with `UDR > 0`.
