# The generator as the implicate order

**Status:** brainstorming. The question is whether code and prose compress by
finding the *generative law* behind their parts — "the perfect level of
unity/disunity, tuned by linear programming" — and whether *The Undivided
Universe*, ch. 15, tells us how.

## What the book actually gives us

The chapter's own precision is better than the slogan. Three moves matter.

**The algebra of the implicate order (§15.7).** The whole succession of
droplets is written

```text
P = Σₙ aₙ Tⁿ ρ₀
```

one transformation T, iterated, weighted by coefficients aₙ, over a seed ρ₀.
The decisive sentence: the order "embodies the feature that the differences of
successive elements, i.e. the transformation T, remain similar." Unity is not
the most general rule that covers the parts. Unity is a *generator plus a sum
of its iterates* that reproduces them exactly.

**The implication parameter (§15.5).** Parts sharing an implication parameter
unfold together — one explicate structure carried redundantly — while parts
with different parameters are *intrinsically implicate* and can only unfold one
at a time. This is a precise answer to "what is one and what is many": it is a
fact about the corpus, not a knob. The explicate order is a *contact matrix*
(a graph of who touches whom); the implicate order is the generator that
reproduces it.

**The super implicate order (§15.11).** The order of the orders, and "why
should there not be more" — an arbitrary stack of levels, each organising the
one below. The meta-rule over the rules.

## What we already measured

Two results, both negative in the useful way.

- Anti-unification (least general generalisation) finds the *enclosure*, not
  the generator. Over 33 programs, 88 pairs, **0 valid compressions**: LGG only
  weakens a clause, and a monotone fragment cannot compress by weakening.
- Closure-preserving reduction (`self-simplify`) is sound but only deletes what
  is already redundant. On a hand-minimised corpus there is nothing else.

The book explains the first failure. LGG asks "what encloses both"; the
generator asks "what iterates, summed, reproduce both". `Σ aₙ Tⁿ ρ₀` can be
exact where an enclosure is only a superset.

## The design

Represent a corpus as

```text
corpus = Σₙ aₙ Tⁿ ρ₀  +  residual
```

- **T** — a generative operation: a substitution, an AST edit, a rule schema.
- **aₙ** — non-negative integer multiplicities (how often each iterate occurs).
- **ρ₀** — the seed the transformation is applied to.
- **residual** — atoms that fit no iterate, listed explicitly.

The *perfect level of unity/disunity* is the decomposition that minimises

```text
cost(T) + Σ aₙ + |residual|
```

subject to the closure being identical — every observed atom produced by
exactly the right iterate, nothing invented.

## Where LP fits, and where it does not

The split is clean and already forced by measurement:

1. **Discovering T** is term and grammar algebra — anti-unification, grammar
   inference. Not LP. LP cannot find the fold; it has no notion of "keep the
   shared symbols".
2. **Choosing the counts aₙ and the residual**, once T is given, *is* the
   coefficients of the algebra. It is integer programming (set cover); LP is
   the relaxation, the lower bound, and the tuner. This is the honest content
   of "tuned by linear programming": the objective `Σ aₙ + |residual|` is the
   knob between one cheap schema and a long explicit list.
3. **The certificate** is the closure. The engine re-derives and compares the
   hash; a decomposition that reproduces the model is accepted, one that
   over- or under-generates is refused. LP proposes, the reasoner checks.

## The correction

The perfect level is not chosen by the optimizer; it is *read off the corpus*.
The implication parameter says what unfolds together and what cannot, and no
objective function changes that. The level is also not unique: a closure admits
many minimal decompositions, and only the closure is invariant. So the
optimizer picks among lawful decompositions; it does not legislate what is one.
"Divide and conquer" is the explicate strategy (compress each part separately);
the whole-first strategy is the implicate one (find the shared T). The measured
prediction: the whole-first view pays off on *generated* material — translator
output, macro-expanded code, repetitive prose — and finds nothing on
hand-minimised authored corpora, which is exactly why our first measurement
came back zero.

## Next measurement

Take a translator-generated ledger or a repetitive prose document, enumerate
candidate T's (substitution schemas, n-gram of edits), and solve the ILP for
aₙ. Report description length against the flat form, and the size of the
residual. The one number that decides whether the generator is real is the
residual on *generated* input: near zero would mean the corpus is almost pure
implicate order; large would mean it is mostly explicate and the whole-first
view buys little.

## Measured on a real book

`scripts/prose-repetition.py` ran over *The Precious Treasury of Philosophical
Systems* (Longchen Rabjam, 1.15 M characters, 27.5 k sentences):

```text
exact duplicates   3.0% of characters (the title, repeated)
unique sentences  97.0% of characters
4-grams           92.1% singletons; 24.8% of occurrences repeat (stock phrases)
sentence forms    96% unique (length-signature parallel structures)
```

Real prose is explicate at every surface level the project can touch without
the translator. The repetition that exists is scaffolding — `the precious
treasury of`, `the true nature of`, `the basis of all` — not the content. Even
structural parallelism (the same sentence shape with different words) covers
only 4% of sentences.

The implicate order of a philosophical text is *paraphrase*: "the ground is
pure from the beginning" and "the basis is primordially unstained" are one
claim in different tokens, and no token-level generator sees that. So the
answer to "can the generator compress prose" is measured, not conjectured:
**not at the surface, and the surface is all we have without the translator.**

`rheo-llm numbers` on the same book is the control for the shipped tool: sound
(no false contradiction) but near-silent — 2 claims, ~1260 skipped, 0.08 s.
That is the refusal-based design doing its job: it reads only two sentence
shapes, and a philosophy book contains almost none. Form feeds now mark page
sections, so a cut on a real book names `page N`.

On *The Undivided Universe* the same probe found a real defect instead of a
metric. `numbers` read equation and index OCR as `inches` and `joules` claims,
named equation lines as headings (`§o= [V @) ds`), and reported the ambiguity
as a contradiction (exit 2). Two fixes: a prose gate skips any sentence with
equation delimiters or a digit-heavy token mix, and a heading line is accepted
only when it reads as a title. An unattributed bound is now exit 1, not exit 2.
After the fix the book reports 2 claims, 217 skipped, no contradiction.

The logical-consistency reader, run over chapter 15 (130 sentences), extracts
~10 ground claims with 193 attested claim-instances and finds no explicit
positive/negative contradiction. Its own note is the honest boundary: "a check
of the attested claims, not a proof of global consistency." That is the actual
"compress to the logical core" step — sentences to claims — and it is the
translator's doing, not the generator's.

LP stays where it belongs: the coefficient law for *generated* material
(translator output, macro-expanded code). Prose is authored, so its unity is
meaning-level, and the generator's residual on the surface is ~96%.

## The diamond and the weed

The "pure relationship map" the dream wants already exists inside the
consistency reader: a `Fact` is `(subject, state, polarity, year, sentence)` —
a hypergraph of attributions, and `Claim = (subject, first-adjective, year)`
deduplicates. Three measurements say what it can and cannot do.

**Paraphrase is not collapsed.** On the restatement-heaviest prose (Longchen's
"two levels of truth" section, 53 sentences), the reader emits **86 distinct
claim-triples** — 1.6 claims per sentence. "pure by nature", "pure in its very
essence", and "unstained" stay distinct because the subject differs or only the
first adjective becomes the state. The dedup is syntactic identity, not meaning,
so the map *multiplies* prose rather than shrinking it.

**The weed is narrow.** It catches a subject in a state and its explicit
negation ("not pure"), and event-state transitions with years. It does not
catch morphological negation ("impure") or lexical antonymy ("pure" vs
"defiled"). On real prose, where contradiction is almost always lexical, the
weed is nearly silent — by design, because it refuses to guess.

**Antonymy over-fires, and that is the point.** Wiring WordNet's `!` relation
into the contradiction check is the obvious next step, and it fails the very
first rule: "The door is open. The door is closed." is a state change, not a
contradiction, yet `open`/`closed` are antonyms and would be flagged. WordNet's
`!` pointer conflates complementary antonyms (`alive`/`dead`, which cannot both
hold) with contrary ones (`open`/`closed`, `hot`/`cold`, which can succeed each
other). The missing law is that distinction — essential versus contingent
attribution — and no token-level signal supplies it. So the dream's hard core is
exactly here: to weed illogic from a book, Rheo needs to know which states a
subject can hold at once, and that is ontology, not arithmetic.
