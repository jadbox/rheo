# 0005 — Translator contract and the HTML5 gold set

**Status:** Accepted (R6 baseline, 2026-11-20).
**Context:** The reasoner is English-blind. A `.rhl` predicate has meaning only
through its definition, facts/rules, and span. The translator is a separate,
measured stage; it must not be trained into the engine or hidden inside an
end-to-end score.

## Decision

1. **The translator is exact and lexicon-driven.** `translate(schema, lexicon,
   subject, text, span)` returns `Clauses`, `Ambiguous`, or `Refusal`. Surface
   text maps to a predicate only through an explicit relation, constant, frame,
   or definition entry. There is no stemming, string similarity, embedding, or
   model fallback.
2. **Lookup is all-or-nothing.** A labeled field with one unmapped value
   refuses; it never drops the qualifier. A paraphrase frame must match its
   literals exactly, and the captured subject must be a declared element.
3. **Every clause carries a span.** The validator rejects missing spans,
   undeclared predicates, arity mismatches, non-identifier constants, and
   unknown subjects.
4. **Definitions are records.** The same surface may map to different
   predicates under different definition ids. The HTML5 `contains` surface maps
   to `contains` under `direct` and `descendant_contains` under `transitive`.
5. **The gold is committed; the book text is not.** The gold records the
   verbatim basis and page span. When the local source is present, the test also
   verifies the basis against the page; in a fresh checkout the gold is the
   source manifest.

## Gold set

`tests/gold/html5-translator.gold` — **300 records** from the 89 non-void
entries of the HTML5 Pocket Reference, plus hand-authored gates:

| Kind | Records | What it is |
|---|---:|---|
| Book field | 267 | `Categories:`, `Permitted contexts:`, `Permitted content:` |
| Paraphrase | 20 | Same clause, different surface, same span/basis |
| Subject/value holdout | 3 | Frames applied to a `div` combination absent from the paraphrase list |
| Undefined | 10 | Plausible terms with no lexicon entry; must refuse |

Of the book fields, **180 translate to clauses** and **87 refuse** because the
book's value has an unrepresented qualifier (a parenthetical, a quoted compound,
a conjunction, a condition, or a second sentence). A refusal is a result, not
a dropped clause.

Totals: **203 positive records, 308 expected atoms, 97 refusal records**.
Regenerate with `scripts/build-html5-gold.py` from the local
`corpora/text/html5-pocket-reference.txt`.

**Scope.** The 267 book records are the three content-model fields
(`Categories:`, `Permitted contexts:`, `Permitted content:`), not every prose
sentence in the book. The general containment sentence is tested as a
definition-level mapping (`contains` vs. `descendant_contains`), not as a
ground-clause record. A sentence-to-rule gold is R6.1.

## Measured result

Command: `cargo test --test translator -- --nocapture`.

```text
R6 translator: records=300 positive=203 atoms=308 precision=1.0000 recall=1.0000 f1=1.0000 exact_positive=203/203 refusals: expected=97 correct=97 spurious=0 ambiguous=0 rate=0.3233 span=308/308 (1.0000) engine_oracle=285/285 end_to_end=1.0000
engine oracle: 285/285 clauses observed; interactive_element(a)=Inferred; unknown holdout=Unknown; accuracy=1.0000
```

- Translator: **P = R = F1 = 1.0000** on the closed lexicon; all 203 positive
  records match exactly; all 97 refusal records refuse; all 308 clauses carry
  the record span. All **300/300** basis quotes resolve on the cited page when
  the local source is present.
- Engine oracle: **285/285 unique clauses** are `Observed`; the derived
  `interactive_element(a)` is `Inferred`; an imaginary category is `Unknown`.
- End-to-end exact rate: **1.0000** (translator exact 1.0 × engine oracle 1.0).
- Definition sensitivity: the same surface yields `contains` under `direct`
  and `descendant_contains` under `transitive`; the same query `violates(a,a)`
  is `Unknown` under `direct` and `Inferred` under `transitive`.

**Uncertainty: low for the measured gates; high for open-domain
generalization.** The book records and the lexicon share the book's field
structure. The 20 paraphrases and 3 holdouts test frame invariance, not free
paraphrase. A 1.0 is a baseline on a closed schema, not evidence that arbitrary
English maps to `.rhl`.

## Falsifiers

A future translator is rejected if any of these hold:

- a clause is emitted without a span;
- an undefined or ambiguous term maps to a predicate;
- a changed definition leaves the schema/answer unchanged;
- a paraphrase with the same definition changes the predicate;
- a qualifier is silently dropped to make a clause fit;
- a string-similarity, stemming, or embedding fallback enters the translator.

## Consequences

- R6 baseline is landed; R7 (`.rheom`, `check`, `--json`, benchmark harness) is
  next.
- The translator module is separate from the reasoner. The reasoner suite does
  not depend on the lexicon.
- `training/` WordNet/OEWN/VerbNet are candidate-sense resources for a later
  translator, not training data for the reasoner.
- The `<a>` oracle fixture now cites **p. 15** for the content-model sentence;
  the earlier p. 14 citation was the page footer, not the statement.
- R6.2 (2026-11-21): the deterministic definitional gate covers 12 previously
  uncovered held-out records and refuses all 5 undefined terms; see
  `0012-definitional-gate.md`.
