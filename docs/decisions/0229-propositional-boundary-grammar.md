# 0229 — Propositional structural boundary grammar

**Status:** Accepted (2026-12-20).

## Source

Natural-language propositional arguments: boundaries are carried by grammar
(quotes, apostrophes, correlative frames, claim frames), not by a bag of `or`
and comma positions. This is a language reader law, not a benchmark rule; no
vocabulary or gold label enters the parser.

## Law

1. **Apostrophe before quote.** A single quote after an alphanumeric character
   is an apostrophe/possessive (`dinosaurs' diet`, `it's`), never an opening
   quote. Inside a quote, a contraction does not close it. This keeps commas
   and conditionals after possessives visible to boundary scans.
2. **Comma-framed conditional cue.** In `whenever it is true that <X>, <Y>` and
   `so long as <X>, <Y>`, if exactly one valid cut has a consequent opening
   with a quote, truth/claim frame, or demonstrative claim phrase, select it
   before considering ambiguous comma splits; otherwise retain the existing
   unique-valid/refusal law.
3. **Correlative either.** `either <A> or <B>` pairs the outer `either` with the
   first top-level `or` not consumed by a nested `either ... or`; if that cut
   parses, use it, else fall back to the existing unique/refusal search.
   Ambiguity without a structural cue remains a named refusal.
4. **No silent collapse.** Candidate formulas still must be unique or
   structurally selected; failures remain named errors.
5. **Nested quoted claim.** For a quoted claim with a truth/falsity suffix,
   strip the suffix first, require the remaining span to open and close with the
   same quote, and recurse on the interior. This handles nested same-quote
   claims such as `'if ..., then the statement '...' can be considered false'
   is true` without closing at the inner quote.
6. **Content `then`, internal periods.** When no leftover `if` remains, admit
   `then` only after a be/aux/modal/conjunction so prose such as `can then
   enter` or `dried and then sold` is content, while malformed conditional
   fragments still refuse. Sentence splitting ignores a `.` followed by
   lowercase text or `, . : ;`, and trailing punctuation/space is stripped
   repeatedly (`cleaned`), keeping `a. cost`, `. ,`, and `. . .` inside one
   sentence.
7. **Whole-argument glossary.** `evaluate_document` parses each sentence
   against the other premises and the query (never itself). An ambiguous
   disjunction picks the unique candidate whose left/right raw clause sides
   are attested as substrings in that glossary; ties or zero hits fall back to
   the structural/unique/refusal law. This is the propositional analogue of
   the first-order local-lexicon prepass.

## Evidence

- `propositional` **15 passed**, including:
  - `possessive_apostrophe_does_not_hide_conditional_marker`
  - `comma_conditional_prefers_quoted_consequent_over_condition_lists`
  - `correlative_either_matches_outer_or_across_nested_either`
- Full local JustLogic validation: **1037/1050 correct** (from 866; 944 V7.0,
  1011 V7.1, 1023 V7.2), **4 wrong definite** (all four gold-`Uncertain` rows
  repeat the derived conclusion as the question: 138, 1254, 1747, 1326), **2
  wrong uncertain**, **7 refused** (from 156 after V6). Remaining refusals: 6
  unparsed nested connective, 1 ambiguous disjunction. V7.1–V7.3 tests include
  `nested_quoted_claim_consequent_parses_without_quote_collision`,
  `content_adverb_then_is_not_a_conditional_leftover`,
  `sentence_boundaries_keep_internal_periods_before_lowercase_or_punctuation`,
  `whole_argument_glossary_resolves_ambiguous_disjunction`; propositional
  **19 passed**.
- FOLIO unchanged: **101/204 correct, 0 wrong definite, 81 uncertain, 22
  refusals**.

## Falsifiers

- `cargo test -p rheo-reason --lib propositional`
- `cargo run -p rheo-reason --bin rheo-justlogic -- benchmarks/justlogic/dataset/validate_dataset.csv`
- FOLIO validation `0 wrong definite` preserved.
