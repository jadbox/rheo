# 0232 — V9 one movement, no second stores

**Status:** Accepted (2026-12-20).

## Source

V9 replaces the remaining parallel authorities with one field movement and
checked projections. The philosophy is Bohm & Hiley, *The Undivided
Universe*: the implicate movement is prior to explicate projections; active
information is the form that changes real activity; orders of orders
participate in both directions; the whole context is prior to local parts.

## Laws

1. **Field authority.** `Field` is the sole write authority; `Observe`,
   `Admit`, `Enfold`, and `Retract` carry every distinction. `retract_cascade`
   removes dependents transitively through support premises. Every `FieldProjection`
   round-trips to a canonical view or refuses on missing/conflicting cells.
   `MovementField` is a field projection, and feedback is one field cascade;
   outcome/feedback paths do not synchronize a second projection store.
2. **Prose/code field movement.** `chain::close_with_field` records closure
   facts, proof spans, tiers, and premise links in one field movement;
   `Closure`, `DiscourseGraph`, and `FieldReport` round-trip through it.
   `FeatureSpec`, `Obligations`, `Spec`, `CoreIR`, `Complex`, `ProofGraph`, and
   `AnswerEnvelope` round-trip the same way. Plan/test/CrossLedger views remain
   forward projections pinned by digests and activity receipts, not mutable
   stores.
3. **Whole-context reading.** `rheo_reason::reading` resolves candidate cuts
   from the whole attested field: score `(attested_sides, attested_chars)`,
   normalize order, choose a unique reading key, and retain a named frontier or
   refusal on ties or missing attestation. `ArgumentLexicon::from_field`
   rebuilds the clause context from the field.
4. **Codegen capability order.** Backend capability is a `FormSpec` of typed
   capability effects; obligations lower to a demand form; `check_backend`
   joins them through `order::highest` and refuses every unsatisfied obligation
   by name. `FeatureSpec` and `Obligations` are field views, not second sources.
5. **Orders of orders and one envelope.** `InsightKind::{Strategy, Oracle}`
   participate in two-way feedback: higher/organizing forms constrain lower
   forms and lower verified failure retracts them through the same field.
   `AnswerEnvelope` is one checked projection for reading, propositional, and
   first-order outcomes: status, claim, support, witness, scope/falsifier,
   active forms, missing link, and refusal.

## Evidence

- `field::tests::cascade_retraction_removes_dependents_and_replays`
- `field_views::tests::{spec_round_trips_through_field_and_refuses_after_cascade_retraction,core_round_trips_all_eight_primitives_with_spans_and_law_metadata,complex_round_trips_facts_support_intervals_and_polarity,proof_graph_round_trips_nodes_supports_intervals_and_roots}`
- `holomovement::tests::{movement_field_round_trips_through_one_field_and_feedback_uses_cascade,strategy_and_oracle_forms_constrain_lower_forms_and_retract_with_them}`
- `reading::tests::{attested_whole_context_chooses_one_candidate_and_is_order_invariant,unresolved_or_tied_candidates_are_a_named_frontier_not_a_guess,same_key_candidates_are_one_reading_and_empty_is_refused}`
- `envelope::tests::{answer_envelope_round_trips_through_field_and_refuses_after_retraction,reader_outcomes_and_reading_resolutions_share_one_envelope}`
- `chain::closure_tests::closure_round_trips_through_field_and_premise_retraction_cascades`
- `discourse::tests::discourse_graph_round_trips_through_field_and_refuses_after_retraction`
- `rheo_read::field::tests::document_field_round_trips_through_the_shared_field_and_refuses_retraction`
- `feature_spec::tests::feature_spec_round_trips_through_field_and_refuses_after_retraction`
- `obligations::tests::obligations_round_trip_through_field_and_capability_forms_join_by_order`
- `rheo-cli --test v9_field` (1 passed)
- Gates: `rheo-reason` 987, `rheo-read` 297, `rheo-code` 146, `rheo-host`
  317, `rheo-cli --test mcp` 34; JustLogic **1040/1050**; FOLIO **101/204, 0
  wrong definite**; ProofWriter dev **181/199** open, **199/199** closed, 199
  replayed; clippy `-D warnings` clean.

## Falsifiers

- Retracting a cell leaves a dependent projection or replay disagrees with the
  field; a feedback path needs a manual projection sync.
- A view survives retraction or a reverse view disagrees with its canonical
  key.
- Candidate order, unrelated context, or insertion order changes a reading; a
  tied or unattested frontier is forced.
- A codegen backend drops a declared obligation without a named refusal, or a
  capability join disagrees with its capability form.
- A higher/strategy/oracle form survives lower verified failure, or a reader
  outcome lacks the shared envelope fields.
