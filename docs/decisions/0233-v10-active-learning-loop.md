# 0233 — V10 active learning loop

**Status:** Accepted (2026-12-20).

## Source

V10 closes the learning and coding loop left open by V9. Following Bohm &
Hiley, *The Undivided Universe*: a form is active information only when
verified activity changes future unfolding; a failed expression is not merely
restored but is a distinction in the same implicate movement. The learning
ledger, compiled models, codegen outcomes, and retries therefore share one
field movement.

## Laws

1. **Ledger is a field projection.** `FieldProjection for LearningLedger`
   projects metadata, parent-linked event payloads, and outcome cells; it
   rebuilds exact events, order, parent chain, `ledger_id`, and verification
   from the field, refusing a missing or retracted event.
2. **Causal targets only.** `GeneratedProgram::causal_targets` selects causal
   learned forms from `ActiveInformationGraph` premises and applied
   `order_contract` connectors. Advisory premises and unrelated builtin forms
   are never revision targets. `Generation::revision_targets` unions causal
   forms and connectors.
3. **Failure is feedback.** Failed/restored `generate` and build outcomes attach
   `revision_targets` and record into the model ledger; `Feedback` retracts the
   target and dependents through the shared field movement and the next
   compiled snapshot/context omits them.
4. **Bounded re-enfold retry.** A failed test report records the restored
   outcome, reassembles from the recompiled learned context, and retries only
   when emitted files differ. An unchanged plan stops with a named refusal
   citing the retracted target(s) and missing realization; blind template
   re-emission is removed.

## Evidence

- `rheo_host::field_view::tests::learning_ledger_round_trips_through_one_field_and_refuses_after_event_retraction`
- `rheo_code::assemble::retry_tests::causal_targets_select_causal_learned_forms_and_order_connectors_only`
- `rheo_code::generator::tests::revision_targets_union_causal_forms_and_order_connectors`
- `rheo-cli --test v10_learning` (1 passed)
- `rheo-cli --test outcome_loop` (2 passed)
- `rheo-cli --test build` (13 passed, 1 ignored)
- `rheo-host --lib` 318, `rheo-code --lib` 148, `rheo-cli --test generate` 9,
  `rheo-cli --test mcp` 34
- JustLogic **1040/1050** (4 same generator artifacts), FOLIO **101/204, 0
  wrong definite**, ProofWriter **181/199 open, 199/199 closed, 199 replayed**;
  clippy `-D warnings` clean.

## Falsifiers

- The field projection loses ledger order, parent links, `ledger_id`, or
  verification; retracting an event still yields a ledger.
- A failed outcome retracts an advisory or unrelated builtin form, or a causal
  learned form survives failure.
- A retry re-emits an unchanged program, loops without a bounded refusal, or
  refuses without naming the retracted target/missing realization.
