# 0033 — Dzogchen continuum and the two stages

**Status:** Accepted (Dzogchen evidence, 2026-11-21).
**Context:** The first Dzogchen slice (`0032`) models the sutra/tantra
distinctions on PDF pages 14–17. The next explicit argument in the same
Introduction is the definition of tantra as continuum and the two stages on
pages 17–19.

## Source

*The Practice of Dzogchen* by Longchen Rabjam, Introduction, PDF pages 17–19
(printed pages 10–14). The OCR text is local and git-ignored; the gold records
short basis phrases and page spans.

The modeled argument:

- tantra means continuum; basis, path, and result are linked in one continuum;
- the basis is Buddha-essence, the path is the union of view and meditation,
  and the result is the bodies and primordial wisdoms;
- tantra is the union of skillful means and wisdom, so its entrance is wide, it
  is without ascetic hardship, and it is swift;
- the two stages are essential to every tantra;
- the lower tantras lack the perfection stage and the union of the two stages.
  That is a refutation of the thesis that they possess the union, not an
  assertion of its negation.

## Engine oracle

`tests/gold/dzogchen-continuum.rhl` — **39 facts + 3 rules + 22 queries**.
Every fact and rule cites `dz:p17`–`dz:p19`. Command:
`cargo test --test dzogchen_continuum -- --nocapture`.

```text
dzogchen continuum: facts=36 rules=3 queries=22 observed=11 inferred=5
  unknown=6 contradictions=0 spans=42/42
```

The oracle checks `holds(s_outer, c_lower_lack_union)` observed while
`holds(s_inner, c_lower_lack_union)` is unknown;
`refuted_claim(a, c_lower_has_union)` and
`refuted_claim(a, c_stages_separate)` are inferred; the corresponding claims are
not asserted; both `asserts(a, c_lower_has_union)` and
`!asserts(a, c_lower_has_union)` are unknown.

## Translator gold

`corpora/lexicon/dzogchen-continuum.lex` maps exact labeled surfaces to the
schema. `tests/gold/dzogchen-continuum-translator.gold` has **44 records**: 39
positive, one per engine fact, and 5 refusals for unknown or undefined surfaces.
Command: `cargo test --test dzogchen_continuum_translator -- --nocapture`.

```text
R6.5 dzogchen continuum translator: records=44 positive=39 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=39/39 refusals_ok=5/5
  false_accepts=0 spans=39/39
R6.5 dzogchen continuum basis: 39/39 resolve on their cited page
R6.5 dzogchen continuum split: dev records=28 exact=27/27 f1=1.0000
  refusals=1/1; heldout records=16 exact=12/12 f1=1.0000 refusals=4/4
  false_accepts=0 spans=12/12
R6.5 dzogchen continuum engine: clauses=39 answers=22/22 unknown=6
```

Every positive clause is admitted `Observed` with `ClauseBasis::Lexicon`; every
refusal carries its page span. When the local OCR is present, all 39 basis
phrases resolve on their cited page. The end-to-end check rebuilds the engine
program from the 39 admitted clauses and recovers all 22 answers.

## Boundary

- The split is by page (`dz:p17`–`dz:p18` dev, `dz:p19` held-out), with the
  lexicon as schema. It is not a withheld-vocabulary holdout; R6.1 remains that
  holdout.
- The gold is a hand-authored reconstruction of one explicit argument, not the
  full chapter. Pages 19–26 and the remaining chapters are the next window.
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

- The continuum/two-stages gate is met: engine 22/22, translator 39/39 exact,
  dev and held-out page F1 1.0000, zero false accepts.
- `tasks.md` moves the next evidence gate to pages 19–26 and the remaining
  chapters.
- The translator remains a separate, measured stage; admission is the same
  candidate -> gate -> `Observed` path as `0030`.
