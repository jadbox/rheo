# 0009 — R6.1 held-out translator split

**Status:** Accepted (R6.1, 2026-11-21).
**Context:** The R6 300-record score was circular: the same hand authored the
gold and the lexicon. R6.1 needs an evaluation split that can fail.

## Split

- **Dev:** 58 of the 89 non-void HTML5 element entries, 174 records.
- **Held-out:** 31 entries, 113 records.
- **Constant vocabulary:** the dev split supplies 13 `(predicate, value)` pairs.
  Element names remain schema constants; a held-out element is not an unknown
  subject.
- **Withheld by the split:** category values that appear only in held-out
  elements — `sectioning content`, `heading content`, `form-associated element`,
  `labelable element`, and `metadata content`. Twelve held-out book records use
  these values and must refuse.
- **Gold:** 287 records total — 127 dev positives, 47 dev refusals, 41 held-out
  covered fields, 40 held-out complex refusals, 12 held-out uncovered fields,
  15 held-out paraphrases, and 5 held-out undefined terms.

The generator is `scripts/build-html5-heldout.py`; the split manifest is
`tests/gold/html5-heldout-elements.txt`; the gold is
`tests/gold/html5-heldout.gold`. The full `corpora/lexicon/html5.lex` is filtered
to the dev `(predicate, value)` set at test time, so held-out vocabulary is
genuinely absent from the translator lexicon.

## Measured result

Command: `cargo test --test heldout_translator -- --nocapture`.

```text
R6.1 heldout: records=287 dev=174 heldout=113 covered=56 positive_atoms=70
precision=1.0000 recall=1.0000 f1=1.0000 exact=56/56
refusals: expected=57 correct=57 precision=1.0000 recall=1.0000
spurious=0 false_accepts=0 ambiguous=0 span=70/70 (1.0000)
R6.1 paraphrase invariance: 55 atoms, 15 groups with paraphrases
R6.1 definition sensitivity: direct=Unknown, transitive=Inferred
R6.1 engine oracle: 55/55 covered clauses observed;
interactive_element(details)=Inferred; unknown=Unknown;
accuracy=1.0000; end_to_end=1.0000
```

- Translator on covered held-out records: **P = R = F1 = 1.0000**, exact
  **56/56**.
- Refusals: **57/57** expected refusals; no spurious refusals or false accepts.
- Spans: **70/70** emitted clauses cite the record span.
- Paraphrase invariance: **15 groups**, all reach the expected atom.
- Definition sensitivity: the same `contained in` surface maps to `contains`
  or `descendant_contains`; `violates(details, details)` is `Unknown` under
  direct and `Inferred` under transitive.
- Engine oracle: **55/55** unique covered clauses observed; the derived
  `interactive_element(details)` is `Inferred`; imaginary category `Unknown`.
- End-to-end exact rate: **1.0000**.

## Why this is not open-domain translation

The relation/constant mapping is still a closed lexicon; the split tests new
elements and refuses held-out vocabulary, not arbitrary English. The dev
lexicon is filtered from a lexicon authored over the book, and the gold's
definitions still come from the book. The next evidence layer is **R6.2
open-domain lexicon induction/model translation**, measured against this held-out
split and the 300-record regression.

## Falsifiers

- A held-out score only on records whose constants were in dev.
- A withheld constant silently mapped by similarity.
- A clause without the record span.
- A definition change that leaves the schema/answer unchanged.
- An engine oracle that uses translator output instead of gold clauses.

## Consequences

- R6.1 is met; the held-out split and refusal metrics are now the translator
  gate.
- R6.2 open-domain induction remains open.
- R2 unit propagation and R3.2 persistent branches remain conditional on their
  measured triggers.
