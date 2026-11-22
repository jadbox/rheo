# 0093 — Definition sentence boundaries and the predicate slot

**Status:** Accepted (2026-11-22, measured).
**Context:** `0090` added the definition claim but selected it from
`reader::sentences`, which glues a heading to the sentence below it and splits
`println!` at the `!`. The blind Rust gold was 15/20.

## Mechanism

- `definition_sentences`: a heading is its own unit. A heading is 1–12 words,
  starts with a letter, and has no terminal punctuation. Blank lines do not end
  a block, so a paragraph that spans a page gap keeps its context. The splitter
  is local to definitions; `reader::sentences` and the event path are unchanged.
- `protect_bangs`: a `!` after a word and before a lowercase word is a macro
  bang (`println!`), not a sentence end.
- `copula_definition`: punctuation is trimmed from the first predicate word; a
  clause-final participle (`is called,`, `is defined.`) is a relative/passive
  clause, not a naming.
- Predicate nominative: `This enum is Option<T>` scores 4 when the term is the
  copula predicate and is followed by `<`, end, comma, or parenthesis. A long
  example sentence no longer hides the naming.
- Head subject: the term as the sentence's own subject (`Lifetimes are ...`)
  scores 7, not 5. A term inside a gerund (`Annotating lifetimes is ...`) stays 5.
  The appositive path uses the same bonus.
- A singular conditional (`A trait is unsafe when ...`) is demoted 4 only when
  `when`/`if`/`unless` lies in the 10-word predicate window. A plural generic
  (`Hash maps are useful when ...`) and a distant clause (`determining when ...`)
  are not demoted.
- `Use the ...` is prose, not Rust's `use` item; the code-prefix reject exempts
  it.

## Measurement

| gate | before | after |
|---|---|---|
| blind Rust definitions | 15/20 (0.75) | **19/20 (0.95)** |
| held-out 46 | 43/46 (0.93) | **43/46 (0.93)** |
| Dune 30 | 30/30 | 30/30 |
| false answers | 0 | **0** |
| suite | 372 | 372 |

Daily 25/25; agent 33/33 citations, 0 false confirmations.

## Residual

- `What is a trait?`: the gold expects the chapter analogy (`Traits are similar
  to a feature often called interfaces`); the reader picks the attested
  contextual sentence (`This trait is the interface our mock object needs to
  implement ...`) and `Every trait is a dynamically sized type ...`. Both are
  definitions of a sort; the gold prefers the chapter introduction. This is a
  section-selection residual, not a cue miss. It is recorded, not tuned.
- The heading heuristic needs a letter start; a numbered or bracketed heading
  is not split. That is a missed split, not a false one.

## Falsifiers

- A definition sentence still starts with its heading, or a macro `!` still
  splits a sentence.
- A clause-final participle (`is called,`) is accepted as a definition.
- A plural generic conditional (`Hash maps are useful when ...`) is demoted.
- `Use the ...` is rejected as Rust code.
- The blind gold falls, or the held-out 46 falls.

## Losers

- **`reader::sentences` for definitions.** Its global boundaries are right for
  events, wrong for a heading-led definition.
- **A sentence-global conditional penalty.** It demoted a legitimate
  `Hash maps are useful when ...` and a distant `determining when ...`.
- **A hard-coded macro list.** The `!` + lowercase-next rule is punctuation, not
  book vocabulary.
- **A blank-line block break.** It separated `This simple element allows` from
  `canvas element` and lost the HTML5 row.

## Sources

- `rheo-read/src/query/mod.rs` — `definition_sentences`, `protect_bangs`,
  `copula_definition`, `definition_shape`, `definition_candidate`,
  `conditional_within`.
- `docs/decisions/0090-no-replacement-definition.md` — the additive claim.
- `tests/gold/definition-holdout.tsv` — the blind Rust gold.
