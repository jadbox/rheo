# 2026-12-03 — What makes the two artifacts worth reading?

## Question
Which single improvement most raises the value of `undivided.condensed.md` and
`undivided.core.md`: (A) preserve paragraph and heading structure, (B) bind a
kept sentence's antecedent, (C) keep OCR equation law spans in the core, or
(D) a term-graph core?

## Evidence
- Condensation: 331,801 chars (64.0%), 2,434 sentences, navigation dropped.
  The page loop joins every kept sentence into one paragraph, so page 17 is a
  single blob; `grep -c '^#'` finds only the two header lines — the body's
  section headings are gone.
- Dangling starts are common: `These include ...`, `This means ...`,
  `But the conditions ...`, `Nor is ...`. The antecedent was dropped.
- Core: 36 sentences / 5,359 chars (99.4%), `kind=term_basis`,
  `derives_claims=false`. It keeps copular fragments ("Each phenomenon is an
  abstraction", "While the atoms are flying apart the wave function is given by
  (7.20a)") and loses the book's equations, which are its laws.
- The deductive core receipt: 18 entailed / 2,579 admitted (0.7% coverage);
  UDR 0; unparsed frontier 4,026. No 50% proof.
- The 30-claim gold: term-basis 4/10 laws, 3/3 artifacts excluded.

## Constraints
- The lossless witness stays byte-preserving; only the reading render changes.
- A condensation is `lossy` and never `sound`.
- A kept claim keeps its page/line citation.
- No second reader; structure comes from the existing sentence/page ledger.

## Voices

### Carmack
Ship A and B. They are the smallest visible wins: restore the page's paragraph
breaks and headings, and when a kept sentence opens with a deictic, carry its
nearest admitted antecedent. Measure paragraph count, dangling starts, and the
added characters. No new ontology. Falsifier: the render is still one blob, or
a dangling start survives.

### Hiley
C is the real core. In this book the laws are equations; a term basis that
drops `Q = ...` and `v = ∇S/m` is a shadow of the theory, not its generative
set. Keep the equation as a span with a page citation even when the reader
cannot parse it. The equation is a distinction, not a sentence. Falsifier: a
law equation is absent from the core while a copular fragment is present.

### Data
B and C are evidence questions. A sentence without its antecedent is a citation
without a referent; an equation without its span is a law without a witness.
A is presentation, not truth, but a blob is not a reading. D stays refused: the
derivation relation covers 0.7%, so a term graph is a plausible completion, not
a core. Falsifier: a kept sentence cites a `This` with no antecedent, or an
OCR equation is silently dropped.

## Dialectic
All three agree the blob and dangling starts are defects. Carmack prioritizes
structure and antecedents; Hiley prioritizes equation spans; Data accepts both
but refuses the term-graph core. The missing evidence is a measurement of
paragraph/dangling counts and a gold list of the book's law equations.

## Critique
The unexamined assumption is that a sentence is the unit of a reading. The
page, the paragraph, and the equation are also units. A reading render that
joins every sentence on a page has discarded the paragraph, and a core that
keeps only parseable sentences has discarded the equations. The next projection
must preserve those units, not just the claims.

## Decision
Implement **A + B** now (paragraph/heading structure and antecedent binding) as
C7.48; then **C** (equation law spans in the core) as C7.49. Keep D refused
until the derivation relation covers a measured share.

## Tasks
- [ ] Preserve paragraph breaks from the source line gaps; keep heading-like
      unparsed sentences as headings (not claims).
- [ ] When a kept sentence starts with a deictic/contrast cue and its antecedent
      was dropped, carry the nearest preceding admitted sentence; count the
      added characters.
- [ ] Gate: no blob page (paragraphs per page ≥ 2 where the source has them), no
      dangling start without an antecedent, page citations intact.
- [ ] Then keep OCR equation spans (`=` or `(N.N)`) in the core with a page
      citation; gate on the 3 `unparsed_law` gold rows.
- [ ] Leave the term-graph core refused; record it as a loser until `R` covers a
      measured share.

## Falsifier
The render is still a single paragraph per page, a kept sentence opens with
`This`/`It`/`Nor` without an antecedent, or a gold equation law is absent from
the core.

## Sources
`tmpagent/undivided.condensed.md`, `tmpagent/undivided.core.md`,
`crates/rheo-read/tests/gold/undivided-core.tsv`,
`crates/rheo-read/src/ops.rs` (`clean_sentence`, the condensation render),
`docs/brainstorming/2026-12-03-prose-core.md`.
