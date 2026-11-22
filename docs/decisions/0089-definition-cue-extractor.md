# 0089 — Blind definition gold and the cue-only extractor

**Status:** Blind gold accepted; extractor falsified and reverted (2026-11-22).
**Context:** `0088` reverted the first definition scorer. The next step was a
blind third-document gold before a new extractor. This note records the gold,
the baseline, and the second attempt.

## Blind gold

`tests/gold/definition-holdout.tsv` — 20 `what is X` prompts on *The Rust
Programming Language* (`~/.cache/rheo-llm/rust_book-1c2767a92afd763a.txt`), a
third document, authored from the source before the reader ran. Each row has a
page and a defining fragment.

```text
rows=20 exact=7 (0.35) target=0.90 false_answers=0
```

The baseline is poor: the reader often answers a mention or a compiler-error
passage (`reference` p26, `closure` p219, `lifetime` p104, `Option` p493)
instead of the definition. This is the definition-path gap in its clearest
form.

## Cue-only extractor

A second extractor accepted only a cue-bearing sentence: term as subject +
copula/apposition/defining verb, a heading naming the term, singular agreement,
or a predicate nominative. It was added as a candidate and replaced
`Unknown`/`Known` answers when found.

```text
Rust blind: 7/20 -> 9/20 (0.45)
held-out 46: 34/46 -> 32/46 (0.70)
```

It gained two Rust definitions but lost two held-out answers (`Buddha Mind`,
`Web Sockets`) because the 46-prompt gold often expects a mention/passage, and
the candidate replaced it. It was **reverted**; the 46 is back to 34/46 and the
blind baseline is 7/20. The additive claim supersedes this attempt: blind 16/20,
held-out 36/46 (`0090`).

## What it showed

- The cue-only shape is better than the scorer but still far from 0.90. The
  Rust definitions need plural (`closures are`), appositive (`A struct, or
  structure, is`), and preposition (`the stack` vs `to the stack`) handling; the
  extractor had only part of that.
- **Replacing** `Known`/`Passages` is the regression. The 46 gold's `what is`
  rows often prefer the mention/passage; a definition claim must be **added**,
  not substituted, or the answer shape must change deliberately.
- Some blind-gold rows are strict or off by a page: `struct` has a better first
  sentence, `crate` has a canonical `What Is a Crate?` definition at p159, and
  the stack/heap definition straddles p83–p84. The gold should be source-checked
  before the next extractor.

## Decision

**Keep the blind gold as the definition target. Do not integrate a definition
candidate that replaces the existing rows.** Next:

1. Source-check the blind gold rows (first definition, canonical page).
2. Add a definition candidate **without replacing** `Known`/`Passages`: the
   answer carries the claim and the existing evidence, or a separate definition
   view.
3. Handle plural, appositive, and preposition shapes; no chapter bonus, no
   score.
4. Gate: blind exact rises and the 46 does not fall; a false answer fails.

## Falsifier

- The next extractor lowers the 46 or does not raise the blind gold.
- A definition row cites a code block, TOC/header, or a non-definition.
- The candidate replaces a better mention/passage for the 46.

## Losers

- **The cue-only extractor as integrated.** It improved the blind gold but
  lowered the 46.
- **Replacing `Known`/`Passages` with a definition candidate.** The 46 answer
  shape is evidence-first.
- **The chapter bonus and the score.** A claim is a shape, not a ranking.
- **The strict single-quote gold rows** that prefer a later sentence over the
  canonical first definition.

## Sources

- `tests/gold/definition-holdout.tsv`, `rheo-read/tests/definition_holdout.rs`
  — the blind gold and baseline.
- `tests/gold/prompt-holdout.tsv` — the 46-prompt held-out gold.
- `docs/decisions/0088-definition-selector-attempt.md` — the first selector.
- `docs/brainstorming/2026-11-22-next-task.md` — the P1.1 decision.
