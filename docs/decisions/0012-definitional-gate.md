# 0012 — Definitional gate (R6.2 first slice)

**Status:** Accepted (R6.2 deterministic slice, 2026-11-21).
**Context:** R6.1 measures a closed lexicon. Twelve held-out records use six
category/context values the dev split never supplies. A model or a similarity
score cannot decide truth here; the source's own definitional text can.

## Rule

1. The exact lexicon is consulted first. A hit is used unchanged.
2. On a miss, a **deterministic proposer** normalizes the surface value:
   lower case, `Where X is expected` → `X_expected`, `or` → `_or_`, every other
   separator → `_`. It never uses a corpus, a similarity score, or a model.
3. The proposal is accepted only if the **definitional gate** attests the same
   `(predicate, constant)` in the source's definitional fields. The gate is a
   generated TSV: predicate, constant, surface, and one element/page of evidence.
4. A rejected proposal refuses with `UnknownConstant`; it never falls back to a
   nearby value.

The first slice covers `category` and `context` only. `content` remains closed:
its fields include structural prose (`one summary element followed by flow
content`) that is not a named constant. Accepting that prose would be a false
claim, not open-domain induction.

## Evidence artifact

`scripts/build-html5-definitional-vocab.py` scans the local HTML5 text and
writes `tests/gold/html5-definitional-vocab.tsv`. It keeps only clean
comma-list categories and `Where ... is expected` contexts; quoted/prose fields
and conditional fragments (`then`, `unless`, `if`, ...) are excluded. The TSV
has **16** values: 12 categories and 4 contexts. It is committed so the test
does not need the book.

## Measured result

Command: `cargo test --test open_translator -- --nocapture`.

```text
R6.2 open: constants=16 unknown_atoms=12 proposed=12 correct=12
           gate_accepts=12 gate_false=0 gate_precision=1.0000 gate_recall=1.0000
R6.2 uncovered: records=12 exact=12/12 precision=1.0000 recall=1.0000 f1=1.0000
R6.2 undefined: refused=5/5 false_accepts=0
R6.2 heldout: positives=68 exact=68/68 refusals=45/45
              false_accepts=0 spans=106/106
```

- The 12 unknown atoms propose the expected constant; the gate accepts all 12.
- The 12 previously uncovered records are now exact: P = R = F1 = 1.0000.
- The 5 undefined sentences still refuse; no false accept.
- The full held-out split has 68 positives (56 R6.1 + 12 R6.2) and 45 refusals
  (40 complex book fields + 5 undefined), all 45 refused.
- Every emitted clause cites the record span.

## Why this is not a similarity fallback

The proposer is a spelling normalization, not a guess: `sectioning content`
becomes `sectioning_content`. The gate is the authority, and it is a set of
pairs attested in the source. `luminous` becomes `luminous`, but the category
vocabulary does not contain it, so the translator refuses. No embedding, edit
distance, or model vote is consulted.

## Boundary

- Only category and context values are proposed; content stays on the closed
  lexicon.
- The gate's vocabulary is the source's clean definitional fields. A value that
  appears only in quoted prose is not evidence.
- The deterministic proposer is a control for the next slice: a local model may
  propose candidates, but the same gate decides. Proposal recall is measured
  separately from gate precision.

## Falsifiers

- A false accept on an undefined term.
- A proposal accepted without a `(predicate, constant)` row in the gate.
- A held-out gain that comes from the dev split, the expected clauses, or the
  full lexicon rather than the definitional text.
- A content value accepted from structural prose rather than a named constant.

## Consequences

- R6.2 deterministic slice is met; the model proposer is measured in `0013-model-proposer.md`.
- The R6.1 closed translator is unchanged; its 300-record and held-out tests
  remain the regression contract.
- R3.2b was conditional here; `0024` later implements it for monotone assumptions.
- R6.2 model follow-up: `0013-model-proposer.md`.
