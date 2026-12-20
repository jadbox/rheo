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

## Evidence

- `propositional` **15 passed**, including:
  - `possessive_apostrophe_does_not_hide_conditional_marker`
  - `comma_conditional_prefers_quoted_consequent_over_condition_lists`
  - `correlative_either_matches_outer_or_across_nested_either`
- Full local JustLogic validation: **1011/1050 correct** (from 866; 944 at
  V7.0), **4 wrong definite** (all four gold-`Uncertain` rows repeat the
  derived conclusion as the question: 138, 1254, 1747, 1326), **14 wrong
  uncertain**, **21 refused** (from 156 after V6, 60 at V7.0). Remaining
  refusals: 17 unparsed nested connective, 2 ambiguous disjunction, 1 empty
  proposition, 1 missing `or` boundary. V7.1 test:
  `nested_quoted_claim_consequent_parses_without_quote_collision`; propositional
  **16 passed**.
- FOLIO unchanged: **101/204 correct, 0 wrong definite, 81 uncertain, 22
  refusals**.

## Falsifiers

- `cargo test -p rheo-reason --lib propositional`
- `cargo run -p rheo-reason --bin rheo-justlogic -- benchmarks/justlogic/dataset/validate_dataset.csv`
- FOLIO validation `0 wrong definite` preserved.
