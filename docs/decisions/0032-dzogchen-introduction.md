# 0032 — Dzogchen Introduction corpus

**Status:** Accepted (Dzogchen evidence, 2026-11-21).
**Context:** The argument corpus (`0031`) tests scope, omission, and refutation
on a synthetic argument. The next evidence gate is a real doctrinal text. The
Introduction OCR probe (PDF pages 14–26, printed 4–16) is legible; the first
slice uses the explicit sutra/tantra argument on pages 14–17.

## Source

*The Practice of Dzogchen* by Longchen Rabjam, Introduction, PDF pages 14–17
(printed pages 4–10). The OCR text is local and git-ignored under
`/mnt/storage/opencode/rheo-llm/dzogchen/`; the committed gold records short
basis phrases and page spans.

The modeled argument:

- sutra and tantra share the goal, but tantra is superior in four respects:
  view free from ignorance, meditation with many skillful means, activity with
  no hardship, and people of sharp intellect;
- in tantra, cause and result are indivisible;
- tantra is not a transformation into something else like iron into gold; it is
  purification/perfecting of the stained into its own true state;
- emptiness is shared, while the view of appearances differs. Scope is an
  argument, not a global mode.

## Engine oracle

`tests/gold/dzogchen-introduction.rhl` — **39 facts + 3 rules + 21 queries**.
Every fact and rule cites `dz:p14`–`dz:p17`. Command:
`cargo test --test dzogchen_introduction -- --nocapture`.

```text
dzogchen introduction: facts=39 rules=3 queries=21 observed=10 inferred=6
  unknown=5 contradictions=0 spans=42/42
```

The oracle checks the full argument, including `holds(s_absolute,
c_emptiness_same)` observed while `holds(s_absolute,
c_appearance_difference)` is unknown; `refuted_claim(a, c_goal_differs)` and
`refuted_claim(a, c_transformation_into_other)` are inferred; the corresponding
claims are not asserted; both `asserts(a, c_goal_differs)` and
`!asserts(a, c_goal_differs)` are unknown.

## Translator gold

`corpora/lexicon/dzogchen.lex` maps exact labeled surfaces to the schema.
`tests/gold/dzogchen-introduction-translator.gold` has **44 records**: 39
positive, one per engine fact, and 5 refusals for unknown or undefined surfaces.
Command: `cargo test --test dzogchen_translator -- --nocapture`.

```text
R6.4 dzogchen translator: records=44 positive=39 refusals=5 precision=1.0000
  recall=1.0000 f1=1.0000 exact=39/39 refusals_ok=5/5 false_accepts=0
  spans=39/39
R6.4 dzogchen basis: 39/39 resolve on their cited page
R6.4 dzogchen split: dev records=27 exact=25/25 f1=1.0000 refusals=2/2;
  heldout records=17 exact=14/14 f1=1.0000 refusals=3/3 false_accepts=0
  spans=14/14
R6.4 dzogchen engine: clauses=39 answers=21/21 unknown=5
```

Every positive clause is admitted `Observed` with `ClauseBasis::Lexicon`; every
refusal carries its page span. The end-to-end check rebuilds the engine program
from the 37 admitted clauses and recovers all 21 answers.

## Boundary

- The split is by page (`dz:p14`–`dz:p15` dev, `dz:p16`–`dz:p17` held-out), with
  the lexicon as schema. It is not a withheld-vocabulary holdout; R6.1 remains
  that holdout.
- The gold is a hand-authored reconstruction of one explicit argument, not a
  full chapter or a full-book OCR. OCR noise is corrected against the page image
  before a record enters the gold.
- The translator is measured on gold clauses, not on its own output. The engine
  is measured separately.
- The full 245-page OCR and the remaining chapters are the next window.

## Falsifiers

- A contradiction that only disappears by confusing provisional and definitive
  scope.
- A claim accepted from undefined vocabulary.
- A clause without a page span.
- An argument edge the engine cannot explain or reproduce.
- A translator score that measures agreement with the lexicon author's wording
  rather than the text.
- A page split reported as a vocabulary holdout.
- A record whose basis does not resolve on the cited page.

## Consequences

- The Dzogchen Introduction gate is met: engine 21/21, translator 39/39 exact,
  dev and held-out page F1 1.0000, zero false accepts.
- The continuum/two-stages slice followed in `0033`; the next evidence gate is
  Introduction pages 19–26 and the remaining chapters.
- The translator remains a separate, measured stage; admission is the same
  candidate -> gate -> `Observed` path as `0030`.
