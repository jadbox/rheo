# 0009 — Held-out translator split (R6.1)

**Status:** Accepted (R6.1, 2026-11-21).
**Context:** The 300-record HTML5 baseline was a closed-lexicon contract: the
book fields and the lexicon share the book's structure, so a 1.0000 score could
not distinguish translation from a lookup table. R6.1 splits elements before the
lexicon is written and measures the held-out half.

## Split

- **Dev:** 58 of 89 non-void element entries, 174 records; supplies **13**
  `(predicate, value)` constants. Element names are schema constants.
- **Held-out:** 31 entries, 113 records; 41 covered fields, 40 complex
  refusals, 12 uncovered fields, 15 paraphrases, 5 undefined terms.
- Withheld constants (held-out-only): `sectioning content`, `heading content`,
  `form-associated element`, `labelable element`, `metadata content`.
- Gold: **287 records**; generator `scripts/build-html5-heldout.py`; split
  manifest `tests/gold/html5-heldout-elements.txt`; file
  `tests/gold/html5-heldout.gold`.

The 300-record `html5-translator.gold` remains the regression contract; R6.1 is
the split that can fail.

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

- Held-out P = R = F1 = **1.0000** on 70 covered atoms; exact **56/56**.
- Refusals **57/57**, no false accepts, no ambiguity.
- Spans **70/70**; **15** paraphrase groups.
- Definition sensitivity: `violates(a,a)` is `Unknown` under `direct` and
  `Inferred` under `transitive`.
- Engine oracle **55/55**; end-to-end **1.0000**.

## Boundary

The relation/constant mapping is still a closed lexicon. This tests new element
entries and held-out vocabulary refusal, not arbitrary English. The 1.0000 is a
held-out contract, not open-domain translation. R6.2 (`0012`, `0013`) adds the
deterministic definitional gate and the local-model proposer under the same
gate.

## Falsifiers

- A held-out score that only uses dev constants.
- A withheld constant mapped by similarity.
- A clause without the record span.
- A definition change that leaves the schema/answer unchanged.
- Engine accuracy measured on translator output instead of gold clauses.

## Consequences

- R6.1 is met and the held-out corpus is the translator regression split.
- R6.2 deterministic gate and model proposer follow in `0012` and `0013`.
- The next evidence corpus after the HTML5 work is the argument corpus
  (`0031`), not a larger closed lexicon.
