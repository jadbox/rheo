# 0088 — Definition selector attempt (falsified)

**Status:** Falsified and reverted (2026-11-22).
**Context:** P1.1 proposed a definition claim/appositive selector to replace the
word-count passage ranker. This note records the first attempt and why it was
not kept.

## Attempt

`definition_claim` / `definition_candidate` scanned every page and sentence for
the term, scored the sentence for definition shape (term as subject, copula,
apposition, defining verb, chapter intro; penalties for code, TOC, headers,
conditionals, short fragments), and returned a `Definition` verdict with the
chosen sentence and a span. P1.4 search terms were included: the full term, the
head of a possessive (`X's Y` -> `Y`), and the head of a relative
(`X that ...` -> `X`).

## Result

```text
held-out 46: 31/46 -> 29/46
false answers: 0
```

The selector often found the **right page** but the **wrong sentence**:

| question | previous | selector |
|---|---|---|
| canvas element | p117 code | p196 rendering contexts |
| audio element | p60 fallback | p107 “Solution Add the audio element” |
| datalist element | p89 code block | p89 code block |
| video element | p125 “Use the video element…” | p125 “Similar in nature…” (both valid) |
| Geolocation API | p173 | p171 chapter intro (better) |
| Web Workers | p236 heading | p236 “Problem…” (lost a pass) |
| Web Sockets | p242 heading | p243 “requires…” (lost a pass) |
| canvas context | p194 | p194 (still wrong) |

It lost `video` and `Web Workers`/`Web Sockets` exact matches even where the
page was better, because the gold judges one quote. It did not fix canvas,
audio, datalist, or the possessive context.

## What it showed

- The **single-quote gold** is too strict for descriptive definitions. A
  chapter intro and a later definition on the same page are both valid; the gold
  accepts one. The metric needs a **claim** (copula/apposition) or a page plus a
  defining sentence, not the first mention.
- The **chapter-intro bonus** overweights a chapter page even when the sentence
  is a recipe or a problem statement. A chapter bonus must require a defining
  cue; otherwise it promotes “Solution Add the audio element”.
- A **scorer** is not a claim. The selector can rank a non-definition highly.
  The next attempt should extract a **claim** only: subject head, copula or
  apposition, predicate, span. No sentence that lacks a cue.
- P1.4 search terms work for possessives/relatives (the head is right), but the
  possessive context (`canvas element's context`) still needs a source sentence
  with both the possessor and the head; the appcache context was the wrong one.
- The blind third-document gold was skipped in this attempt. That is the
  overfitting risk the next-task note warned about.

## Decision

**Revert the selector.** Keep the word-count passage fallback for now. Do **not**
tune the 46-prompt gold to the selector. The next task is still P1.1a:

1. A blind third-document definition gold (HTML5 Pocket Reference or Rust book),
   authored before a new selector; judge a **claim** (copula/apposition/defining
   verb) with a span, or a page plus a defining sentence.
2. A claim extractor that accepts only a copula/apposition/defining verb; the
   chapter intro is not enough without a cue.
3. Re-measure on the blind gold and the 46; a drop is a failure.

## Update — hyphen normalization kept

The selector was reverted, but the passage matcher now folds hyphenated
compounds and line-break hyphenation:

- `self-light` / `self light`;
- `heat-assimilated` / `heat assimilated`;
- `accom- plishment` / `accomplishment`.

Held-out: **31/46 → 34/46 (0.74), 0 false answers.** The gains are `subtle
self-light`, `heat-assimilated energy`, and `spontaneous accomplishment` (the
gold quote is the space form). The selector itself remains out. The remaining
12 misses are 4 identity/query-slot, 2 possessive/relative definitions, and 6
definition/evidence selections.

## Falsifier

- A new selector does not raise the blind definition gold, or it lowers the
  46-prompt exact.
- A definition row still cites a code block, a TOC/header, or a non-definition
  sentence.
- The selector is tuned only on the Cookbook.

## Losers

- **The scorer as implemented.** It moves evidence but does not improve the
  gate.
- **The chapter-intro bonus without a cue.** It promotes recipes and problem
  statements.
- **The single-quote definition gold for descriptive definitions.** It cannot
  distinguish a valid definition from a valid later sentence.
- **The word-count ranker.** It is still the fallback, not a definition rule.

## Sources

- `rheo-read/src/query/mod.rs` — the reverted `definition_claim` attempt.
- `tests/gold/prompt-holdout.tsv` — 31/46 baseline.
- `docs/brainstorming/2026-11-22-next-task.md` — the P1.1 decision.
- `docs/decisions/0086-heldout-generalization.md` — the residual classes.
