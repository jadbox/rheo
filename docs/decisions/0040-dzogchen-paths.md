# 0040 — Dzogpa Chenpo and the five paths

**Status:** Accepted (Dzogchen evidence, 2026-11-21).
**Context:** The Mengagde trainings gate covered PDF pages 45–46. The next
argument in the same chapter is the attainment of the paths and stages, PDF
pages 50–51 (printed 77–78).

## Source

*The Practice of Dzogchen*, Three Divisions of Atiyoga, PDF pages 50–51. OCR is
local and git-ignored under `/mnt/storage/opencode/rheo-llm/dzogchen/`; the gold
records short basis phrases and page spans.

The modeled argument:

- Dzogpa Chenpo attains and perfects the paths and stages as the result of
  meditative training;
- the five paths — accumulation, application, seeing, meditation, no more
  training — are completed in the instant realization of intrinsic awareness;
- Dzogpa Chenpo does not despise virtuous activities; those who say it does
  slander the doctrine;
- all canonical and commentarial texts teach the paths and stages;
- direct realization frees attachment and anger; the six perfections arise
  naturally; the effortless state is the path of no more training.

## Engine oracle

`tests/gold/dzogchen-paths.rhl` — **39 facts + 3 rules + 22 queries**. Every
fact and rule cites `dz:p50`–`dz:p51`. Command:
`cargo test --test dzogchen_paths -- --nocapture`.

```text
dzogchen paths: facts=39 rules=3 queries=22 observed=11 inferred=5
  unknown=6 contradictions=0 spans=42/42
```

The oracle checks `holds(s_dzogchen, c_five_paths)` observed while
`holds(s_outer, c_five_paths)` is unknown;
`refuted_claim(a, c_despises_virtue)` and `refuted_claim(a, c_not_pure)` are
inferred; the corresponding claims are not asserted; both `asserts` and
`!asserts` for the refuted thesis are unknown.

## Translator gold

`corpora/lexicon/dzogchen-paths.lex` maps exact labeled surfaces to the schema.
`tests/gold/dzogchen-paths-translator.gold` has **44 records**: 39 positive and
5 refusals. Command:
`cargo test --test dzogchen_paths_translator -- --nocapture`.

```text
R6.11 dzogchen paths translator: records=44 positive=39 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=39/39 refusals_ok=5/5
  false_accepts=0 spans=39/39
R6.11 dzogchen paths basis: 39/39 resolve on their cited page
R6.11 dzogchen paths split: dev records=34 exact=31/31 f1=1.0000
  refusals=3/3; heldout records=10 exact=8/8 f1=1.0000 refusals=2/2
  false_accepts=0 spans=8/8
R6.11 dzogchen paths engine: clauses=39 answers=22/22 unknown=6
```

Every positive clause is admitted `Observed` with `ClauseBasis::Lexicon`; every
refusal carries its page span. The split is `dz:p50` dev, `dz:p51` held-out. The
end-to-end check rebuilds the engine program from the 39 admitted clauses and
recovers all 22 answers.

## Boundary

- The split is by page, with the lexicon as schema; it is not a withheld-
  vocabulary holdout. The `0037` gate remains the recovery evidence.
- The gold is a hand-authored reconstruction of one section, not the full
  Atiyoga chapter.
- OCR noise is corrected against the page image before a record enters the gold;
  the printed page numbers differ by 27 from PDF pages.
- The remaining chapters and the full 245-page OCR are the next window.

## Falsifiers

- A contradiction that only disappears by confusing the sutric and Dzogpa
  Chenpo paths.
- A claim accepted from undefined vocabulary.
- A clause without a page span.
- An argument edge the engine cannot explain or reproduce.
- A page split reported as a vocabulary holdout.

## Consequences

- The paths gate is met: engine 22/22, translator 39/39 exact, page split
  F1 1.0000, zero false accepts.
- The corpus now covers Introduction pages 14–26 and Atiyoga pages 45–51.
