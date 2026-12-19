# 0226 — Order of orders: one distinction grid, one join law, one lattice

**Status:** Accepted (2026-12-18).

## Source

Bohm & Hiley, *The Undivided Universe*:

- **Order** (§15.6): similar differences and different similarities of those
  differences; orders with points of contact form a structure; a hierarchy of
  such orders is an **order of orders**.
- **Holomovement** (§15.3): persistent forms are recurring enfoldments and
  unfoldments of one movement, not permanent entities.
- **Implicate/explicate** (§15.5): an explicate order is a projection; an
  intrinsically implicate order cannot be unfolded into one local explicate
  order at once.
- **Active information** (§3.2): a form of low energy directs a larger
  activity; only its form counts, and it is active only where it can inform
  real work.
- **Super-implicate order** (§15.11): levels of implicate order organize each
  other; the book proposes two-way association and an open-ended hierarchy.
- **Contact matrix** (§15.10): explicate locality is a sparse contact matrix;
  an irreducible order is one that cannot be reduced to local contact.
- **Limited mirrors** (§15.13): every projection abstracts and is partial.

This is an engineering order, not a physical claim. The names are exact
analogies for two obligations: **no forced global answer** (frontier or named
refusal) and **no silent omission** (every uncovered member is named).

## Law

1. **One distinction grid.** Every distinction IR lowers to `DistinctionGrid`:
   a rooted, prefix-closed `path -> (label, contact)` tree. Contact entries are
   points of contact; non-contact entries are structure only. Atoms are
   chain-keyed from the root, so a shared child implies shared ancestors.
   `FormSpec`, `CoreIR` and `Rule` all project to this one global grid.
2. **One join law.** `order::highest` and `order::build_lattice` own the
   n-ary fold, the exact reconstruction check (`unfold(member).key ==
   member.key`), support selection, refusal, and structure. The three IRs are
   thin adapters: join and unfold only. No IR has its own selection order.
3. **Highest is maximal coverage, not maximum generality.** The top of a
   lattice is the empty form, which connects everything and says nothing. A
   connector is valid only when non-vacuous. The highest connector covers the
   maximal number of members with a non-vacuous common core.
4. **Every maximal connecting subset is a contact support.** A set is
   non-vacuous exactly when its members share a contact atom. Hence maximal
   subsets are supports of atoms, computed exactly rather than by subset
   search. A shared atom whose join fails is `Refusal::NotConnected`, and a
   member grid that is unrooted or not prefix-closed is
   `Refusal::MalformedGrid`; neither is a guess.
5. **One connector, or a frontier, or a named refusal.** `Found` returns the
   unique maximal connector. Incomparable maximal connectors return
   `Frontier`, never a forced answer. No shared contact returns
   `NoCommonForm` with distinguishing atoms. A connector that does not cover
   every requested member reports `Enfolded::uncovered`; omission is visible.
6. **An order of orders is structure, not a store.** `OrderLattice` nodes are
   leaves and verified connectors; cover edges are strict containment without
   an intermediate; a node's level is one above its deepest child. One digest
   covers nodes and edges. The lattice is a projection, never a second truth.
7. **Active information selects work, not truth.** A connector is the
   *highest used form* only when substituting it changes the artifact
   projection (`ActiveInformationGraph::counterfactual_connector`). The
   baseline is the plan with the connector organizing its covered parents'
   artifacts; the counterfactual is the same plan without it. Plan consumers
   compare emitted output, answer consumers compare the actual answer envelope
   digest, and test consumers compare the real `TestReport` digest; a changed
   digest is `causal`, with changed artifacts named, and an unchanged digest is
   `advisory`. An order query with no consumer is honestly `not_selected`.
8. **Derived is never observed.** A derived connector carries `Inferred`; if
   any parent is `Hypothetical`, it is `Hypothetical`. It must be re-enfolded
   as a ledger `Distinction` event with parent provenance, transformation,
   scope and falsifier.
9. **Body and scope are distinctions.** `FormBody` lowers to a generative
   `BodySkeleton`: common parts plus difference slots; unfold binds those
   slots to reconstruct each parent body exactly. Scope intersection is the
   union of exclusions and a combined falsifier; an exclusion naming another
   parent is a named `ScopeConflict` and the order refuses it as `Conflict`.
10. **Orders of orders are forms too.** A first-order connector is itself a
    distinction whose grid is its common core; `HigherOrderForm` (levels 2,
    3, …) joins same-level children with explicit differences-of-differences
    (grid atoms present in some children and not others). A higher-order node
    requires its children, so feedback on a parent retracts through the same
    field.

## V2.0 landed slice

- `crates/rheo-reason/src/order.rs`: `DistinctionGrid`, `Distinction`,
  `highest`, `build_lattice`, `OrderLattice`, `Enfolded::uncovered`, named
  refusals, frontier, levels, digest.
- Adapters: `FormSpec` (`higher_form`, n-ary `anti_unify_all`),
  `CoreIR` (general n-ary `generalize_all` and full `bind_term`),
  `Rule` (`RuleLggN` and `generalize_all`). `cluster_arms` and `RuleLgg` now
  delegate to the one n-ary fold.
- `FormCatalog::{order_lattice, connect}`: the global order over the catalog
  and the highest-connector query with `Found` / `Frontier` / `Refused`.
- Exact fixes along the way: a rule metavariable can no longer capture a
  source variable named `g0` (metavariables carry `?`); `HigherForm::unfold`
  restores parent `scope`; `HigherForm` carries the derived tier (`Inferred`,
  or `Hypothetical` if any parent is) and never `Observed`; `FormSpec`
  reconstruction is checked by key and differences are named by placeholders;
  a malformed (unrooted or non-prefix-closed) grid refuses by member/reason.

## Open slices

- **V2.1 — Lattice as one ledger projection (landed).** The `order-lattice`
  holon layer (`order:{digest}`, counters, maximal nodes) participates in the
  unified `rheo-holomovement/v2` digest and verification; a disagreeing
  projection refuses by layer name. Maximal connectors are re-enfolded as
  `Distinction` events from `derived:order-lattice` with `Inferred` or
  `Hypothetical` tier; a missing connector or a promoted tier refuses on
  replay. Removing layer files rebuilds the same order digest from the ledger.
- **V2.2 — Connect query surface (landed).** `rheo model connect <form>...`
  (`--json` or text) and MCP `rheo_connect` share
  `rheo_host::form_order::connect_report`: `Found` / `Frontier` / `Refused`
  with common core, difference table, parent bindings (provenance, scope,
  tier), uncovered members, order digest/height, snapshot digests, and an
  explicit active-information receipt (`not_selected`, `causal: false`) until a
  consumer plan ranks connectors. Form ids and form keys both resolve; an
  unknown target refuses by name.
- **V2.3 — Body-level join and scope intersection (landed).** `BodySkeleton`
  generalizes `FormBody` position-wise (common parts + explicit body
  variables); unfold reconstructs each parent body exactly, not by copying.
  Body content is a contact in the grid, so a shared member/field alone can
  connect two forms. Scope intersection unions exclusions and combines
  falsifiers; a parent exclusion naming another parent is a named
  `ScopeConflict` and the order returns `Refusal::Conflict`.
- **V2.4 — Counterfactual active-information ranking (landed).**
  `ActiveInformationGraph::{enfold_connector, counterfactual_connector}`
  projects a consumer with a connector organizing covered parents' artifacts
  and compares baseline/counterfactual artifact digests; changed artifacts are
  `causal`, unchanged is `advisory`, no consumer is `not_selected`.
  `OrderConsumer::{Plan, Answer, Test}` selects the plan artifact graph or the
  answer/test participation artifact projection; CLI `--plan|--answer|--test`
  and MCP `consumer` report the selected consumer and receipt.
- **V2.5 — Explicit higher-order forms (landed).** `HigherForm` is itself a
  `Distinction` over its common-core grid; recursive `HigherOrderForm` joins
  same-level children at levels 2, 3, … and records grid-atom
  differences-of-differences. `MAX_ORDER_LEVEL` refuses a higher join as
  `FuelExhausted`. `MovementField::insert_second_order` requires child
  connectors, so feedback retracts through the hierarchy.

- **V3.0 — Emitted order contract (landed).** `order_plan::apply_connector`
  emits a replayable `order_contract(program,<connector>)` Horn law as a
  causal `LearnedContribution` when a covered parent is active and the plan
  has a matched core form; `replay_source` and `plan_output_digest` change,
  so the plan consumer ranks by real emitted output rather than artifact
  re-binding. No active parent, out-of-scope, or already-emitted is advisory.
- **V3.1 — Cross-IR order (landed).** `cross_order::CrossMember::{Spec, Core}`
  lowers a prose `Spec`/`Effect` (via `body_from_spec().lower()` plus effect
  atoms) and a Rust `CoreIR` body to one `DistinctionGrid`; `order::highest`
  returns their common `CrossForm`, unfolds both members by key, and refuses
  unrelated pairs as `NoCommonForm`.
- **V2.7 — Bounded higher-order ledger projection (landed).**
  `higher_orders_of_catalog` groups forms by provenance source and joins each
  group's maximal connectors through `maximal_higher_orders`, bounded by
  `MAX_ORDER_LEVEL`. The `higher-orders` holon projection joins
  `order-lattice` in the unified `rheo-holomovement/v3` digest; higher-order
  forms re-enfold as `derived:order-lattice` `Distinction` events and replay
  refuses stale projections, missing keys, or tier promotion. `model movement`
  reports order digest/height, first-order connectors, higher-order count,
  top level, and digest.
- **V3.2 — Natural order questions through `rheo ask` (landed).** `ask`
  recognizes common/connect/related/difference shapes, resolves catalog forms
  from names and aliases without raw form IDs, and answers from the order law
  with common core, differences, parent provenance, uncovered members, or a
  named refusal (`unknown_form` lists candidates). Order questions need no
  source attachment; `--json` emits an `order_answered` or refusal envelope.
  Unresolved non-catalog commonality questions fall through to the library.
- **V3.3 — Order-guided generation (landed).** `order_plan::apply_active_order`
  selects the highest connector over the plan's active forms and applies each
  causal connector through `apply_connector`, emitting replayable
  `order_contract(program,<connector>)` learned laws and changing the output
  digest; advisory connectors do not mutate the plan. The generator and the
  normal request-assembly path apply it and list `order_contract:<connector>`
  in derived output; generated tests replay the contract.
- **V3.4 — Cross-IR prose ↔ code through `rheo ask` (landed).** `ask` parses
  cross-form questions, lowers a Rust body and a prose mechanism sentence to
  `CrossMember::{Spec, Core}`, and returns the common `CrossForm` with
  `file:function` line citation and `order_answered`, or a named refusal
  (`missing_code_body`, `unknown_code_body`, `unknown_function`,
  `unparsed_prose_claim`, `no_common_form`).
- **V3.5 — Real answer envelope and `TestReport` digests (landed).**
  `connect_report_for_consumer` builds the actual `rheo_effect::Envelope` for
  the answer consumer (active form answer projections plus the applied
  connector row) and runs the real `TestPlan` through `TestRunner` for the test
  consumer, comparing `TestReport::stable_digest` including `law_replay`.
  Changed digests are causal; advisory connectors leave them unchanged.

## Falsifiers

- `cargo test -p rheo-reason --lib` (modules `order`, `higher_form`,
  `anti_unify`, `rule_lgg`, `form_spec`): grid prefix closure, chain-keyed
  atoms, one highest connector, frontier on incomparable pairs, named refusal,
  lossy refusal, lattice levels and digest.
- `form_spec::tests::the_catalog_is_one_order_with_a_deterministic_lattice_and_named_connections`:
  the whole catalog projects to one deterministic lattice; `maze` + `collect`
  connect; an unknown name refuses.
- A shared child atom under differing root shapes must not connect
  (`anti_unify::tests::a_shared_child_is_not_a_shared_root_shape`).
- A source variable named like a metavariable must survive
  (`rule_lgg::tests::a_source_variable_named_like_a_metavariable_is_not_rewritten`).
- `form_model::tests::unified_holomovement_digest_covers_forms_and_domain_and_rejects_stale_projections`:
  the `order-lattice` layer participates in the unified digest and a stale
  order projection refuses by layer name; `rheo-cli --test holomovement`
  expects the layer in the trained ledger.
- `form_order::tests::*`: found/frontier/refused reports, uncovered members,
  key-as-target, unknown target, plan counterfactual causal/advisory.
  `rheo-serve --lib`: `connect_tool_returns_the_highest_connector_or_refusal`,
  `tools_list_has_the_engine_tools`. `rheo-cli --test holomovement`:
  `model_connect_reports_found_refusal_and_text`.
- `higher_form::tests::{body_skeleton_generalizes_members_and_reconstructs_exactly,a_shared_body_member_alone_connects_two_forms,scope_intersection_unions_exclusions_and_restores_parent_scope,a_scope_that_excludes_another_parent_is_a_named_conflict,first_order_connectors_enfold_into_a_second_order_form,higher_orders_recursively_join_to_level_three,the_order_level_cap_refuses_with_fuel_exhausted}`;
  `holomovement::tests::{connector_counterfactual_ranks_by_changed_artifacts_not_coverage,second_order_form_requires_child_connectors_and_retracts_with_them}`;
  `form_order::tests::answer_and_test_consumers_rank_connectors_by_real_artifact_digests`.
- `order_plan::tests::{applying_a_highest_connector_emits_a_replayed_order_contract,a_connector_over_inactive_parents_is_advisory}`:
  an applied connector emits `order_contract` and changes the plan output
  digest; an inactive-parent connector is advisory with equal digests.
  `form_order::tests::applying_an_active_connector_changes_assembled_program_source`
  proves the emitted `src/main.rs` changes.
- `cross_order::tests::{a_prose_spec_and_a_rust_body_join_on_one_grid,an_unrelated_body_is_refused_across_irs}`;
  `higher_form::tests::catalog_higher_orders_join_local_provenance_orders`.
- `rheo-cli --test holomovement ask_answers_order_questions_without_form_ids`:
  natural order question, alias resolution, JSON `order_answered` envelope,
  and unknown-name candidate refusal.
- `order_plan::tests::active_order_applies_connectors_to_a_normal_plan`;
  `rheo-code::generator::tests::a_maze_feature_emits_the_active_order_contract`:
  the normal generation path emits and replays the active order contract.
- `rheo-cli --test holomovement ask_answers_cross_ir_questions_with_citations_and_refusals`:
  cross-IR prose/code answer with file:function line citation and named
  refusals for unparsed prose, missing source, unknown function/file.
- `form_order::tests::answer_and_test_consumers_rank_connectors_by_real_artifact_digests`
  and `rheo-cli --test holomovement model_connect_reports_found_refusal_and_text`:
  `--answer` changes the real envelope digest and `--test` changes the real
  `TestReport` digest only when a connector applies.
