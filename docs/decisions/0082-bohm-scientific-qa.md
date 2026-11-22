# 0082 — The Undivided Universe: scientific and philosophical QA

**Status:** Accepted (2026-11-22).
**Context:** a fiction/technical QA pass already existed (`0078`). This pass
asks scientific and philosophical questions of Bohm and Hiley’s *The Undivided
Universe* (670 pages, OCR text).

## Ledger

`A` exact answer with rows, `U` unknown with a reason. A passage is an
occurrence, not a definition.

| question | result |
|---|---|
| what is the implicate order? | A — p364 prose |
| what is the holomovement? | A — 4 passages |
| what is the wave function? | A — p98 prose |
| what is the quantum potential? | A — p41–44 prose |
| what is the measurement problem? | U — phrase is in the index only; prose says “measurement process” |
| what is the EPR paradox? | A — 67 mentions, first 12 shown |
| what is the pilot wave? | A — 2 passages |
| what is the many-worlds interpretation? | A — 6 passages |
| what is decoherence? | A — 1 passage |
| what is the causal interpretation? | A — 5 passages |
| what is the uncertainty principle? | A — 5 passages |
| what is the Schrodinger cat paradox? | A — 3 passages |
| what does it say about Bell's theorem? | A — p156 section locator |
| what does Bohm say about causality? | A — p248 prose |
| what does it say about nonlocality? | A — prose from p144; 5 index lines omitted |
| who is Bohr? | U — did you mean Bohr Atomic Physics |
| who is Everett? | A — 93 mentions, first 12 shown |
| who is DeWitt? | A — 40 mentions, first 12 shown |
| how many represent events? | A — 8 cited rows |
| what is the nature of reality? | A — 3 passages |
| what is the role of the observer? | U — exact phrase not attested |
| what is the ontological interpretation? | A — 5 passages |

No wrong answer was found. The three unknowns are phrase-level abstentions.

## Fixes

**Contents and index are not passages.** `what is the implicate order?` returned
the table of contents on p8; `what is the wave function?` returned the contents
on p4. The passage selector now skips a sentence containing `Contents` or three
or more numeric tokens, and prefers the longest prose per page. A section
heading is still a locator (`Bell's theorem` → p156); it is not prose, but it is
the right page.

**Mentions, not a dump.** `who is Everett?` listed 93 mentions. The entity view
filters index lines and shows the first 12; the total stays visible
(`93 mentions (showing 12)`). `what does it say about nonlocality?` starts at
p144 prose instead of the p5 contents page.

**A term is not a foreign document.** `what is the Schrodinger cat paradox?` and
`what does it say about Bell's theorem?` refused a capitalised term as a foreign
entity. `what is` and `what does … say about` questions are term questions; they
go to the definition/passage path, not the entity refusal.

**“What does Bohm say about X?”** is now an `About` question: the term after
`say about` is the passage query. On a single document the author’s name adds no
scope.

**Apostrophes fold.** `Bell’s` (curly) and `Bell's` (ASCII) are the same needle.

**Roles.** The deterministic NP/clause parser from `0081` is the current role
binder: Dune patient binding **0.08 → 0.85**, exact **0.06 → 0.83**.

## Residual

- The OCR spells `Schrödinger` as `Schriodinger` in places and `Schrodinger` in
  others; the ASCII term now finds the passages that use it, but a spelling
  suggestion for OCR variants is not implemented.
- `measurement problem` and `role of the observer` are index/heading phrases,
  not prose; the exact-phrase engine abstains.
- Entity answers are mentions, not definitions; the note says so.

## Gate

356 strict tests; daily 25/25; agent 31/31 citations, 0 false confirmations.

## Falsifier

A contents/index line returned as a passage; a prose term refused; a wrong
definition; a mention view that still dumps hundreds of rows.
