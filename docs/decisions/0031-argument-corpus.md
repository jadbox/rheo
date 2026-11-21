# 0031 — Small argument corpus

**Status:** Accepted (argument evidence, 2026-11-21).
**Context:** The HTML5 corpus tests a technical lexicon but not scope, omission,
or refutation. Translator admission (`0030`) gives those distinctions an explicit
candidate path; the next evidence gate is one small argument, measured before the
full Dzogchen OCR window.

## Corpus

`tests/gold/argument.rhl` is a hand-authored engine oracle over one explicit
argument in five synthetic sections (`arg:s1`–`arg:s5`):

- **claim:** `asserts(argument, claim)`;
- **reason:** `supports`, `entails`, `grounds`, `paths`;
- **scope:** `scopes(argument, scope)` and `holds(scope, claim)`;
- **omission:** no `empty(room)` fact, and no negative fact either;
- **refutation:** `refutes(argument, thesis)` plus
  `thesis_claim(thesis, claim)` derives `refuted_claim`.

The schema uses sorts `claim`, `argument`, `thesis`, `scope`, `ground`, `path`,
`fruit`, and `room`. Scope qualifies the claim: `scopes(argument, scope)` is
coverage, `holds(scope, claim)` is truth, and the projection joins both. A
provisional and a definitive claim cannot collide as a contradiction. Prasaṅga
is an explicit refutation edge; it never asserts `!claim`.

The fixture has **32 facts + 3 rules + 21 queries**. Every fact and rule cites a
section span. `tests/argument.rs` checks every answer/tier, 8 observed, 5
inferred, 8 unknown, no contradictions, and 35/35 spans. It also checks that
retracting one `refutes` edge removes only the dependent `refuted_claim`.

## Translator gold

`corpora/lexicon/argument.lex` maps exact labeled surfaces to the schema.
`tests/gold/argument-translator.gold` has **37 records**: 32 positive, one per
engine fact, and 5 refusals for unknown or undefined surfaces.

Command: `cargo test --test argument_translator -- --nocapture`.

```text
R6.3 argument translator: records=37 positive=32 refusals=5 precision=1.0000
  recall=1.0000 f1=1.0000 exact=32/32 refusals_ok=5/5 false_accepts=0
  spans=32/32
R6.3 argument split: dev records=22 exact=19/19 f1=1.0000 refusals=3/3;
  heldout records=15 exact=13/13 f1=1.0000 refusals=2/2 false_accepts=0
  spans=13/13
R6.3 argument engine: clauses=32 answers=21/21 unknown=8
```

Every positive clause is admitted `Observed` with `ClauseBasis::Lexicon`; every
refusal carries its record span. The end-to-end check rebuilds the engine program
from the 32 translated clauses and recovers all 21 answers.

## Boundary

- The split is by **section** (`s1`–`s3` dev, `s4`–`s5` held-out), with the
  lexicon as schema. It is not a withheld-vocabulary holdout; R6.1 remains that
  holdout.
- The argument is hand-authored and synthetic. It tests the five record kinds
  and the admission path, not open-domain English or a book's doctrine.
- `tests/gold/argument.rhl` is the engine oracle; the translator is measured on
  the same clauses, not on its own output.
- The full Dzogchen OCR window remains parked and is the next evidence gate.

## Falsifiers

- A contradiction that only disappears by confusing provisional and definitive
  scope.
- A claim accepted from undefined vocabulary.
- A clause without a section span.
- An argument edge the engine cannot explain or reproduce.
- A translator score that measures agreement with the lexicon author's wording
  rather than the text.
- A section split reported as a vocabulary holdout.

## Consequences

- The small argument gate is met: engine 21/21, translator 32/32 exact, dev and
  held-out section F1 1.0000, zero false accepts.
- The Dzogchen Introduction followed in `0032`; the remaining chapters are the
  next evidence window.
- The translator remains a separate, measured stage; admission is the same
  candidate -> gate -> `Observed` path as `0030`.
