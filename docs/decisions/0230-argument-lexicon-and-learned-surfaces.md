# 0230 — Shared argument lexicon and learned laws across surfaces

**Status:** Accepted (2026-12-20).

## Source

Decision 0229 showed that a propositional sentence is sometimes ambiguous
until another sentence attests one of its clauses. Decision 0227's field and
active-information laws make that context and learned law data the same
carrier: a law is admitted only when a real consumer projection changes.

## Law

1. **One `ArgumentLexicon`.** Normalized clauses from all premises plus the
   query form one argument-scoped lexicon (`from_document`, `without`,
   `contains_clause`). It is also a field projection (`lexicon.field()`), so
   its digest and cells travel with the semantic carrier.
2. **Propositional reader.** `evaluate_document` parses each sentence against
   the lexicon minus that sentence; ambiguous disjunction candidates prefer
   unique attested sides, falling back to structural/unique/refusal behavior.
3. **First-order reader.** `Parser::select_either_boundary` uses the same
   lexicon to prefer a uniquely attested top-level `either` split, falling back
   to the first `or` when the lexicon does not decide.
4. **Learned rewrite on prose and code specs.** An admitted `LearnedRewrite`
   cell applies a whole-phrase word-boundary replacement before
   `project_prose` (`project_prose_with_learned`) and before feature-spec
   parsing (`parse_document_with_learned`/`parse_prompt_with_learned`).
   `Field::propose_law` admits only when the real `Spec` key or `FeatureSpec`
   projection changes; unused rules are advisory; `retract_law` restores the
   base refusal/missing status.
5. **One cross-surface fixture.** One field law set crosses question answering
   (glossary disjunction), prose mechanism → `Spec`, and feature document →
   `GeneratedProgram` through `generate_feature`; retraction reverses both.

## Evidence

- `argument::tests::argument_lexicon_normalizes_contains_excludes_and_projects_to_field`
- `first_order::tests::argument_lexicon_selects_attested_top_level_either_boundary`
- `field_views::tests::learned_rewrite_projects_unparsed_prose_to_spec_and_retracts`
- `feature_spec::tests::learned_label_rewrite_changes_feature_spec_and_generation_retracts`
- `rheo-cli --test field_laws` (1 passed)
- JustLogic **1037/1050**, FOLIO **101/204 (0 wrong definite)**, ProofWriter
  **181/199** open / **199/199** closed; clippy clean.

## Falsifiers

- `cargo test -p rheo-reason --lib argument`
- `cargo test -p rheo-reason --lib first_order propositional`
- `cargo test -p rheo-reason --lib field_views`
- `cargo test -p rheo-code --lib feature_spec`
- `cargo test -p rheo-cli --test field_laws`
- JustLogic and FOLIO gates preserve their measured denominators.
