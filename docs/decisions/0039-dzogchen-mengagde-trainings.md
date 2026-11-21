# 0039 — Mengagde trainings: Thregchod and Thodgal

**Status:** Accepted (Dzogchen evidence, 2026-11-21).
**Context:** The Introduction argument slices end on PDF page 26. The next
coherent chapter is the Three Divisions of Atiyoga; the first explicit argument
is the two Mengagde trainings on PDF pages 45–46 (printed 67–68).

## Source

*The Practice of Dzogchen*, Three Divisions of Atiyoga, PDF pages 45–46. OCR is
local and git-ignored under `/mnt/storage/opencode/rheo-llm/dzogchen/`; the gold
records short basis phrases and page spans.

The modeled argument:

- Mengagde has two trainings, Thregchod and Thodgal;
- Thregchod trains on naked intrinsic awareness without relying on
  appearances, and liberates without effort;
- Thodgal relies on appearances of clarity and liberates with effort;
- Thregchod is the essence of Dzogpa Chenpo training; Thodgal is related to the
  Innermost Secret Division;
- all Dzogpa Chenpo meditations are included in the two, whose root is naked
  realization of intrinsic awareness;
- Thodgal is not the essence, and the two trainings are not unrelated.

## Engine oracle

`tests/gold/dzogchen-mengagde.rhl` — **33 facts + 3 rules + 22 queries**. Every
fact and rule cites `dz:p45`–`dz:p46`. Command:
`cargo test --test dzogchen_mengagde -- --nocapture`.

```text
dzogchen mengagde: facts=33 rules=3 queries=22 observed=11 inferred=5
  unknown=6 contradictions=0 spans=36/36
```

The oracle checks `holds(s_mengagde, c_thregchod_essence)` observed while
`holds(s_outer, c_two_trainings)` is unknown;
`refuted_claim(a, c_thodgal_essence)` and
`refuted_claim(a, c_trainings_unrelated)` are inferred; the corresponding claims
are not asserted; both `asserts` and `!asserts` for the refuted thesis are
unknown.

## Translator gold

`corpora/lexicon/dzogchen-mengagde.lex` maps exact labeled surfaces to the
schema. `tests/gold/dzogchen-mengagde-translator.gold` has **38 records**: 33
positive and 5 refusals. Command:
`cargo test --test dzogchen_mengagde_translator -- --nocapture`.

```text
R6.10 dzogchen mengagde translator: records=38 positive=33 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=33/33 refusals_ok=5/5
  false_accepts=0 spans=33/33
R6.10 dzogchen mengagde basis: 33/33 resolve on their cited page
R6.10 dzogchen mengagde split: dev records=26 exact=22/22 f1=1.0000
  refusals=4/4; heldout records=12 exact=11/11 f1=1.0000 refusals=1/1
  false_accepts=0 spans=11/11
R6.10 dzogchen mengagde engine: clauses=33 answers=22/22 unknown=6
```

Every positive clause is admitted `Observed` with `ClauseBasis::Lexicon`; every
refusal carries its page span. The split is `dz:p45` dev, `dz:p46` held-out. The
end-to-end check rebuilds the engine program from the 33 admitted clauses and
recovers all 22 answers.

## Boundary

- The split is by page, with the lexicon as schema; it is not a withheld-
  vocabulary holdout. The `0037` gate remains the recovery evidence.
- The gold is a hand-authored reconstruction of one section, not the full
  Atiyoga chapter.
- OCR noise is corrected against the page image before a record enters the gold.
- The remaining chapters and the full 245-page OCR are the next window.

## Falsifiers

- A contradiction that only disappears by confusing Mengagde and outer scope.
- A claim accepted from undefined vocabulary.
- A clause without a page span.
- An argument edge the engine cannot explain or reproduce.
- A page split reported as a vocabulary holdout.

## Consequences

- The Mengagde training gate is met: engine 22/22, translator 33/33 exact,
  page split F1 1.0000, zero false accepts.
- The corpus now covers Introduction pages 14–26 and the Mengagde training
  section of Atiyoga, pages 45–46.
