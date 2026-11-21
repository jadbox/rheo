# 0038 — Three inner tantras

**Status:** Accepted (Dzogchen evidence, 2026-11-21).
**Context:** The outer/inner tantra slice (`0034`) covers pages 19–23. The next
coherent section is the three inner tantras on pages 23–26: Mahayoga, Anuyoga,
Atiyoga, their emphases, the two stages, and the nine subdivisions.

## Source

*The Practice of Dzogchen*, Introduction, PDF pages 23–26 (printed 22–25). The
OCR text is local and git-ignored; the gold records short basis phrases and page
spans.

The modeled argument:

- Mahayoga, Anuyoga, and Atiyoga are the three inner tantras;
- Mahayoga is the development stage and emphasizes practice/gradual
  visualization;
- Anuyoga is the perfection stage and emphasizes contemplation/instant
  contemplation;
- Atiyoga is the great perfection and emphasizes view, with no visualization;
- all three train on the two stages; the nine subdivisions are the two stages
  of basis, path, and result;
- the three are not identical, and Atiyoga does not have gradual visualization.

## Engine oracle

`tests/gold/dzogchen-inner.rhl` — **39 facts + 3 rules + 22 queries**. Every
fact and rule cites `dz:p23`–`dz:p26`. Command:
`cargo test --test dzogchen_inner -- --nocapture`.

```text
dzogchen inner: facts=39 rules=3 queries=22 observed=11 inferred=5
  unknown=6 contradictions=0 spans=42/42
```

The oracle checks `holds(s_inner, c_ati_quintessence)` observed while
`holds(s_outer, c_ati_quintessence)` is unknown;
`refuted_claim(a, c_ati_has_gradual_visualization)` and
`refuted_claim(a, c_inner_identical)` are inferred; the corresponding claims are
not asserted; both `asserts` and `!asserts` for the refuted thesis are unknown.

## Translator gold

`corpora/lexicon/dzogchen-inner.lex` maps exact labeled surfaces to the schema.
`tests/gold/dzogchen-inner-translator.gold` has **44 records**: 39 positive and
5 refusals. Command:
`cargo test --test dzogchen_inner_translator -- --nocapture`.

```text
R6.9 dzogchen inner translator: records=44 positive=39 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=39/39 refusals_ok=5/5
  false_accepts=0 spans=39/39
R6.9 dzogchen inner basis: 39/39 resolve on their cited page
R6.9 dzogchen inner split: dev records=39 exact=36/36 f1=1.0000 refusals=3/3;
  heldout records=5 exact=3/3 f1=1.0000 refusals=2/2 false_accepts=0 spans=3/3
R6.9 dzogchen inner engine: clauses=39 answers=22/22 unknown=6
```

Every positive clause is admitted `Observed` with `ClauseBasis::Lexicon`; every
refusal carries its page span. The page split is `dz:p23`–`dz:p25` dev,
`dz:p26` held-out. The end-to-end check rebuilds the engine program from the 39
admitted clauses and recovers all 22 answers.

## Boundary

- The split is by page, with the lexicon as schema; it is not a withheld-
  vocabulary holdout. The checked-in `0037` gate remains the recovery evidence.
- The gold is a hand-authored reconstruction of the three-inner-tantra
  distinction, not the full chapter or the Sources section.
- OCR noise is corrected against the page image before a record enters the gold.
- The full 245-page OCR and the remaining chapters remain the next window.

## Falsifiers

- A contradiction that only disappears by confusing inner and outer scope.
- A claim accepted from undefined vocabulary.
- A clause without a page span.
- An argument edge the engine cannot explain or reproduce.
- A page split reported as a vocabulary holdout.

## Consequences

- The three-inner-tantras gate is met: engine 22/22, translator 39/39 exact,
  dev and held-out page F1 1.0000, zero false accepts.
- Introduction pages 14–26 are now modeled at the argument level; the remaining
  work is the full book OCR and later chapters.
