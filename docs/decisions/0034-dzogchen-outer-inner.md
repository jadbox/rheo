# 0034 — Three outer tantras and the outer/inner distinctions

**Status:** Accepted (Dzogchen evidence, 2026-11-21).
**Context:** The first two Dzogchen slices cover the sutra/tantra distinctions
(`0032`) and tantra as continuum with the two stages (`0033`). The next coherent
section is the three outer tantras and the outer/inner contrast on PDF pages
19–23.

## Source

*The Practice of Dzogchen*, Introduction, PDF pages 19–23 (printed 14–23). The
OCR text is local and git-ignored; the gold records short basis phrases and page
spans.

The modeled argument:

- Kriyayoga, Caryayoga, and Yogatantra are the three outer tantras;
- outer tantras view the two truths separately and meditate the two stages
  separately;
- inner tantras view the two truths as union and meditate the two stages in
  union;
- outer emphasis is the vase empowerment, purity, and cleanness;
- inner emphasis is the secret/wisdom/verbal empowerments and equalness;
- the thesis that outer tantras have the union of the two stages, or that inner
  tantras meditate the stages separately, is refuted rather than asserted as a
  negation.

## Engine oracle

`tests/gold/dzogchen-outer-inner.rhl` — **40 facts + 3 rules + 22 queries**.
Every fact and rule cites `dz:p19`–`dz:p22`. Command:
`cargo test --test dzogchen_outer_inner -- --nocapture`.

```text
dzogchen outer/inner: facts=40 rules=3 queries=22 observed=9 inferred=6
  unknown=7 contradictions=0 spans=43/43
```

The oracle checks `holds(s_outer, c_outer_stages_separate)` observed while
`holds(s_inner, c_outer_stages_separate)` is unknown;
`refuted_claim(a, c_outer_has_union)` and
`refuted_claim(a, c_inner_stages_separate)` are inferred; the corresponding
claims are not asserted; both `asserts(a, c_outer_has_union)` and
`!asserts(a, c_outer_has_union)` are unknown.

## Translator gold

`corpora/lexicon/dzogchen-outer-inner.lex` maps exact labeled surfaces to the
schema. `tests/gold/dzogchen-outer-inner-translator.gold` has **45 records**: 40
positive, one per engine fact, and 5 refusals. Command:
`cargo test --test dzogchen_outer_inner_translator -- --nocapture`.

```text
R6.6 dzogchen outer/inner translator: records=45 positive=40 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=40/40 refusals_ok=5/5
  false_accepts=0 spans=40/40
R6.6 dzogchen outer/inner basis: 40/40 resolve on their cited page
R6.6 dzogchen outer/inner split: dev records=10 exact=6/6 f1=1.0000
  refusals=4/4; heldout records=35 exact=34/34 f1=1.0000 refusals=1/1
  false_accepts=0 spans=34/34
R6.6 dzogchen outer/inner engine: clauses=40 answers=22/22 unknown=7
```

Every positive clause is admitted `Observed` with `ClauseBasis::Lexicon`; every
refusal carries its page span. The end-to-end check rebuilds the engine program
from the 40 admitted clauses and recovers all 22 answers.

## Boundary

- The split is by page group (`dz:p19`–`dz:p21` dev, `dz:p22` held-out), with
  the lexicon as schema. It is not a withheld-vocabulary holdout; R6.1 remains
  that holdout.
- The gold is a hand-authored reconstruction of the outer/inner comparison, not
  every detail of the three outer tantras. The remaining Introduction pages
  (23–26) and the full book are the next window.
- OCR noise is corrected against the page image before a record enters the gold.
  The basis check uses the local OCR; a fresh checkout still asserts every page
  span.

## Falsifiers

- A contradiction that only disappears by confusing outer and inner scope.
- A claim accepted from undefined vocabulary.
- A clause without a page span.
- An argument edge the engine cannot explain or reproduce.
- A translator score that measures agreement with the lexicon author's wording
  rather than the text.
- A page split reported as a vocabulary holdout.

## Consequences

- The outer/inner gate is met: engine 22/22, translator 40/40 exact, dev and
  held-out page F1 1.0000, zero false accepts.
- `tasks.md` moves the next evidence gate to Introduction pages 23–26 and the
  remaining chapters.
- The translator remains a separate, measured stage; admission is the same
  candidate -> gate -> `Observed` path as `0030`.
