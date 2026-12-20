# 0234 — Phase 10.10 realization lattice

**Status:** Accepted (2026-12-20).

## Source

V10 made failed outcomes retract causal forms, but the generator still chose a
backend with an imperative `match backend` and kept `ProgramPlan`/`TestPlan`
outside the field. Under *The Undivided Universe*, alternatives are one order
prior to the selected expression; retraction must open onto the remaining
forms. Phase 10.10 turns backend choice into a capability-form lattice and
makes plan/test choice a checked field projection.

## Laws

1. **Realization forms, thin adapters.** Every backend is a
   `RealizationSpec` with a capability `FormSpec` and an unfold adapter.
   `generator.rs` has no `match backend`; `select_realization` requires an
   active realization form, checks the obligation demand/backend capability
   join through `order::highest`, and chooses the preferred form only when it
   is admissible.
2. **Field realization movement.** `realization_field` projects each active
   realization as a main cell whose capability cells name it as premise.
   `retract_realization` cascades the main cell and capability cells.
   `generate_feature_with_field(feature, learned, blocked, field)` selects the
   next active admissible realization, or refuses by name listing every
   retracted/exhausted realization.
3. **Test plan projection.** `FieldProjection for TestPlan` round-trips the
   typed plan through one field cell using the canonical plan JSON/readback;
   retracting the plan cell refuses the view.

## Evidence

- `rheo_code::realization::tests::capability_forms_select_preferred_and_retract_to_an_alternative`
- `rheo_code::realization::tests::exhausted_realizations_refuse_by_name_and_keep_the_projection_consistent`
- `rheo_code::test_plan::tests::test_plan_round_trips_through_field_and_refuses_after_retraction`
- `rheo-cli --test v1010_realization` (2 passed: lattice retract/rejoin and
  real `rheo generate` CLI)
- `rheo-code --lib` 151, `rheo-cli --test generate` 9, `build` 13 (1 ignored),
  `generate` 9, `v10_learning` 1, `v9_field` 1; clippy `-D warnings` clean.

## Falsifiers

- A generator branch selects a backend outside the realization form/order law.
- Retracting a realization leaves capability cells, selects the retracted form,
  or fails to name exhaustion with the retracted identities.
- A TestPlan loses fidelity or survives retraction of its field cell.
