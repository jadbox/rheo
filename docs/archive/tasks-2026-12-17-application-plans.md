# Tasks — Rheo

> **Archived 2026-12-17.** Completed checklists: application plans
> (`C2`–`C5`, `G1`–`G4`), holomovement (`H1`–`H10`) and polish (`P1`–`P8`).
> Earlier architectural elegance (`E1`–`E7`) is archived at
> [`docs/archive/tasks-2026-12-17-architecture.md`](./docs/archive/tasks-2026-12-17-architecture.md).
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Tasks

- `[x]` **C2 — Split collect-only surface from role support.** A collectible-only
  surface assembles its own state, pickup, goal, render, loop, fixture and
  contract tests without adversary, schedule, window or sparse templates.
  - Falsifier: `a_collectible_grid_is_assembled_without_role_support` refuses
    any leaked `advance_adversaries`, `release_adversaries`, `mode_window`,
    `lives`, `collect_special`, or unused spatial constants.
- `[x]` **C3 — Demand-driven chase surface and minimal spatial exports.** The
  `chase_surface` composes walled motion, collect/pickup/goal, pursuit,
  placement, contact, render, loop, fixture and contract tests without
  unrequested lives, schedules, modes or window. Advanced role forms are
  selected only by their cues/config; the `collect` core form plans
  collect-only tests; spatial exports only constants emitted code names.
  - Falsifier: default Pac-Man emits 14 templated with no `START_LIVES`,
    `RELEASE_INTERVAL`, `WAVE_INTERVAL`, `WINDOW_TICKS` or `MODE_TRANSITIONS`;
    `a_collectible_grid_is_assembled_without_role_support` and
    `a_collect_only_plan_uses_the_collect_form_without_adversary_cases` refuse
    leaked role templates/cases; `layout_source_used_exports_only_named_constants`
    refuses unused geometry.
  - Measured: fresh Pac-Man `1 derived, 14 templated`, 6 tests, 5/5 cases;
    dungeon two ghosts `adversaries:2`, 7 tests, 6/6 cases; gems 7 tests, 5/5
    cases; coins 10 templated, 4 tests, 3/3 or 4/4 cases; advanced role prose
    retains 26 templated, 12 tests, 9/9 cases. `rheo-reason` lib 830,
    `rheo-code` lib 131, CLI build 10 pass (1 ignored); clippy clean.

- `[x]` **C4 — Fix residual project-scan and changelog issues.** Session snapshot
  scanning now uses the shared skipped-directory policy (including `tests` and
  `tmpagent`); duplicate helpers were collapsed; cross-crate duplicate hoists
  are named refusals, not executable Update rows.
  - Falsifier: `proposal::tests::the_real_changelog_is_zero_delete_update_with_named_refusals`
    and `cargo test -p rheo-cli --bin rheo` pass (178 tests).
- `[x]` **C5 — Rust game user-test battery and generality assessment.** See
  [`docs/experiments/2026-12-17-rust-game-user-testing.md`](./docs/experiments/2026-12-17-rust-game-user-testing.md).
  Also fixed spatial lattice off-by-one, collectible-noun pickup selection and
  surface `fixed_score` dependencies found during testing.
  - Falsifier: the battery's accepted prompts build and pass their plans; the
    recorded plain-wall/zero-learned gaps were closed by G1–G4 below.
- `[x]` **G1 — Unified application plan IR.** Route board/CLI/HTTP/storage
  backends through `ProgramPlan` so learned forms contribute to every app kind.
  - Falsifier: `application_plan::learned_templates_change_non_game_code_and_record_causal_witnesses`
    proves removing the model changes counts/HTTP/board/storage plans and
    templates (and `generate_feature_with_learned` emits the learned source),
    not only comments/citations.
  - Measured: board, lines/word/counts/tasks/neighbour/retry, HTTP and SQLite
    plans share `PlanSurface`; CLI build tests 10 pass (1 ignored).
- `[x]` **G2 — Generic stage/capability demand.** Replace fixed
  `input/logic/render` phases with capability partial orders shared by CLI,
  HTTP, game and workflow forms; test with construction forms from non-game
  books.
  - Falsifier: `application_plan::generic_construction_forms_match_capability_partial_orders`
    matches a parse→validate→persist→respond book form on storage, an
    ingest→resolve→respond form on CLI, and refuses a persist pipeline on a
    board plan.
  - Measured: reason lib learned tests green; legacy game phases still map
    through synonyms.
- `[x]` **G3 — Causal learned-form receipts.** Report which learned
  contributions changed plan/template/layout/code/test digests versus
  commentary; require a causal witness for claimed gains.
  - Falsifier: `application_plan::learned_structure_has_layout_and_test_witnesses`
    checks layout/kinetic/test scopes; the template test checks template
    before≠after digests and `learned_code_receipt` separates causal code
    changes from `operations(...)` commentary; commentary has no witness.
- `[x]` **G4 — Obligation-driven concept selection.** Add typed requirement
  extraction and missing concepts (walled movement without pickups/adversaries,
  path-following agents, projectiles, resource placement) with named refusals
  for unsupported domain nouns.
  - Falsifier: `requirements` tests + `application_plan::walled_movement_without_pickups_builds_and_missing_concepts_refuse_by_name`:
    plain walled movement builds `move_surface`; path/projectile/placement
    requests refuse naming the missing law; `tower defense` refuses as an
    unsupported domain noun.

- `[x]` **H1 — One holomovement ledger for form and domain.** Replace the
  parallel shape/domain/structural/guide stores as independent authorities with
  one canonical event/derivation log. `FormSpec`, `LearnedContext`,
  `DomainModel`, `FormCatalog` and `CompiledModelSnapshot` become verified
  projections of that log; one event carries source span, transformation,
  falsifier and tier, and one digest covers both form and domain views. No
  module writes a second truth or a sync hook.
  - Falsifier: adding a form without an evidence/domain event (or editing a
    domain insight) leaves the unified digest unchanged; two projection views
    disagree on a key; a manual sync path is required to keep forms and domain
    insights aligned.
  - Landed slice: `LearningEvent::Distinction` carries key/form/source/span/
    transformation/falsifier/tier; `CompiledModelSnapshot::{holomovement_digest,
    holon_projections, append_holon_projections, verify_holon_projections}` cover
    form, domain, structural, guide and ledger views with one digest; a snapshot
    with ledger projections reconstructs all layers after model files are
    removed. Tests: `form_model::tests::{unified_holomovement_digest_covers_forms_and_domain_and_rejects_stale_projections,
    ledger_reconstructs_every_layer_and_carries_provenanced_distinction_events}`.


- `[x]` **H2 — Enfold and unfold as one certified round-trip.** Add explicit
  `enfold` (source example / prose passage / observed code → canonical form and
  domain key, with provenance) and `unfold` (key → prose, code, plan, test,
  answer) operations. Enfoldment preserves the whole in each projection;
  unfoldment reconstructs a named surface without losing relation, span or
  counterexample; `unfold` then `enfold` must return the same key and the same
  admitted distinctions.
  - Falsifier: any `unfold` output cannot be `enfold`ed back to the same key /
    source spans / relations; a round-trip drops a distinction that changes a
    plan or answer; or one surface needs a private parser that bypasses the
    shared `Body`/`Spec`/`FormSpec` key.
  - Landed slice: `holomovement::{enfold, unfold_form, unfold_key, unfold_insight,
    EnfoldedForm::from_form/re_enfold}` preserve body, defaults, styles, scope,
    provenance, spans, relations and counterexamples across prose/code/plan/
    test/answer/game/cli/http/storage surfaces; `rheo model unfold <form|key>
    --surface NAME` exposes the round-trip. Tests: `holomovement::tests::{enfold_and_unfold_by_key_preserves_source_spans_body_and_relations,
    unfold_re_enfold_round_trips_every_surface_and_preserves_spans_and_counterexamples}`
    and the CLI unfold loop in `domain_learning.rs`.


- `[x]` **H3 — Active-information graph and participation receipts.** Extend
  causal learned-form receipts into directed activity: demand/requirements →
  active forms and domain laws → templates, operations, derived functions,
  tests and answers. Record latent applicable forms and domain insights that
  did not activate, with their activation conditions or conflict causes. Every
  emitted part cites the active form/domain premise that guided it; every
  cited form either changed the output digest or is marked advisory.
  - Falsifier: an emitted template, derived function, test or answer has no
    active premise; a cited form has no causal edge; a latent applicable form
    is hidden; or deleting one premise leaves the output/test digest unchanged
    while the receipt still claims it was active.
  - Landed slice: `ActiveInformationGraph::{from_plan, verify, remove_premise,
    artifact_digest, digest}` links every artifact to a witnessed premise and
    demotes unmatched active forms to advisory; `ProgramPlan::active_information`
    and `GeneratedProgram::{participation, active_information, mirror_report}`
    attach the receipt and emit active-information citations in generated code.
    Tests: `holomovement::tests::active_information_graph_links_every_artifact_to_a_premise_and_separates_advisory`
    and `application_plan::emitted_program_carries_active_information_graph_and_limited_mirror`.


- `[x]` **H4 — Internal relations: the whole is in the part.** Give every form
  and domain insight its relational field in one graph view: requires,
  conflicts, provides, used-by, paired prose/code exemplars, counterexamples,
  provenance tiers and touched domains. Admission, retrieval, planning and
  answering consult the closure, so an accepted part cannot appear as an
  isolated atom; changing or retracting one node updates its dependents.
  - Falsifier: an admitted form or domain law has no provenance/relation edge;
    a query returning a form/law omits its conflict/requirement closure; or a
    retraction leaves a dependent plan, proof or answer unchanged.
  - Landed slice: `FormGraph` exposes requires/conflicts/provides/used-by/
    provenance/tier per form, `verify`, `closure_fields` and dependent-aware
    `retract`; `FormCatalog::{relation_closure, retract_form, without_ids}` and
    `CompiledModelSnapshot::{form_closure, verify}` consult it, and
    ledger feedback prunes retracted forms/dependents from snapshots and plans.
    Tests: `holomovement::tests::internal_relations_expose_requires_conflicts_used_by_and_retract_dependents`,
    `form_model::tests::form_closure_and_ledger_retraction_update_dependent_plan_and_catalog`,
    and CLI `model unfold` relation closure assertions.


- `[x]` **H5 — Order of orders: similar differences and higher forms.** Give
  forms a canonical structural difference key (slots, effects, capability
  order, obligations) and derive higher-order forms by anti-unifying pairs of
  forms across domains (e.g. game loop, CLI pipeline, HTTP route; state machine
  and kinetic mode machine). A higher form parameterizes lower differences and
  must reconstruct both parents with exact keys and spans.
  - Falsifier: two structurally identical forms from different domains remain
    unrelatable; a derived higher form cannot regenerate both parents with
    their original keys/spans; or it erases a difference that changes a plan,
    contract or answer.
  - Landed slice: `rheo_reason::higher_form::{form_key, anti_unify, HigherForm}`
    with `FormScheme::Higher`; tests reconstruct both parents with equal
    structural keys/provenance and prove erasing a difference changes the key.


- `[x]` **H6 — Two-way subtle levels (super-implicate feedback).** Close the
  loop between levels: higher forms/domain policies constrain and organize
  lower retrieval, templates and plans, while lower verified outcomes (tests,
  contradictions, counterexamples, new source spans) re-enfold and can retract
  or revise the responsible higher form or domain insight through one tiered
  ledger. Add at least one explicit higher-level form-of-forms and prove
  two-way propagation.
  - Falsifier: a failed test or contradiction can only add a comment and cannot
    revise/retract the governing form or domain insight; a lower-level edit
    never changes a higher form's activation; or retracting an entry does not
    remove its dependent answers.
  - Landed slice: `MovementField::{insert_higher, constrained_by, apply_feedback}`
    organizes lower parents/dependents from a higher form-of-forms and revises
    upward on lower outcomes; `ledger::record_movement_feedback` records the
    removal in the one tiered ledger (`LearningEvent::Feedback`), and snapshot
    loading applies ledger feedback retractions to the catalog/context.
    Tests: `holomovement::tests::two_way_feedback_revises_higher_forms_and_dependents`,
    `ledger::tests::feedback_retracts_higher_and_domain_insights_through_one_ledger`,
    and `form_model::tests::form_closure_and_ledger_retraction_update_dependent_plan_and_catalog`.


- `[x]` **H7 — Participatory queries and named latent potentials.** Make the
  query an observer event in the same movement: every plan/answer/receipt
  records the active demand, selected forms, latent eligible forms, rejected
  conflicts and missing requirements; refusals and `Unknown` carry the latent
  forms and the exact evidence that would activate them. Idempotent replay over
  the same ledger must produce the same participation report.
  - Falsifier: an eligible form is silently dropped; a refusal gives no latent
    form/activation condition; replay produces a different participation
    report without a ledger change; or the report cites a form not derivable
    from the ledger.
  - Landed slice: `FormCatalog::{demand_from_prompt, participation_from_prompt}`
    and `FormParticipation` record demand slots/effects/phases, active forms,
    `active_keys`, latent forms with missing slots/effects/phases/requirements/
    conflicts/scope and falsifiers; `ProgramPlan`/`GeneratedProgram` carry the
    receipt; `LearningEvent::Query` (`QueryParticipation`) stores it
    idempotently; `domain_answer.rs` and CLI refusal envelopes carry latent
    activation evidence and `model ledger` exposes queries. Tests:
    `form_spec::tests::participation_records_active_latent_forms_and_activation_reasons`,
    `ledger::tests::query_participation_replays_idempotently_and_keeps_latent_causes`,
    and CLI `domain_learning.rs` forced/refused/replay assertions.


- `[x]` **H8 — Limited mirrors: explicit abstraction scope and revision
  triggers.** Every `FormSpec`, domain law and generated projection declares
  its abstraction/scope, named refusals, and a revision trigger (a witness
  that would falsify it); planning/answering must refuse or downgrade to
  `Unknown` outside that scope rather than generalizing by resemblance. Emit a
  mirror report naming what the projection omits (unread spans, unverified
  premises, surface-specific assumptions).
  - Falsifier: an out-of-scope request is admitted as a known answer; a form
    or domain law has no scope/falsifier; or the mirror report hides an
    omission that a counterexample later shows changed the answer.
  - Landed slice: `FormScope {excludes, falsifier}` is on every `FormSpec`
    (`in_scope` filters `applicable`/participation and records `out_of_scope`);
    `DomainLaw::{scope_label, falsifier}` and `DomainModel::mirror_report` emit
    law scopes, revision triggers and retracted/quarantined omissions; domain
    answers include scope/revision triggers; `MirrorReport` and
    `GeneratedProgram.mirror_report` report omitted latent forms and surface
    assumptions. Tests: `holomovement::tests::mirror_report_declares_scope_falsifier_and_omissions`,
    `domain::tests::domain_mirror_report_declares_law_scope_falsifier_and_retracted_omissions`,
    and `application_plan.rs` unsupported-domain refusal.


- `[x]` **H9 — One domain insight, many unfoldings.** Take one domain insight
  learned from prose/examples and unfold it through several application
  surfaces (CLI pipeline, HTTP route, storage flow, game loop) with one shared
  form/domain key and one provenance chain. A change to the insight must
  re-enfold all surfaces and change their plans/tests without per-surface
  duplication.
  - Falsifier: the same insight needs hand-written per-surface restatements; a
    change to it updates one surface but leaves another stale; or surface
    differences change the domain meaning/key.
  - Landed slice: `holomovement::unfold_insight` projects one enfolded domain
    insight to CLI pipeline, HTTP route, storage flow, game loop, plan and test
    with one key/provenance; `ProgramPlan::refresh_participation_with_catalog`
    and `active_keys` let one learned insight update every surface receipt and
    mirror report without per-surface restatements. Tests:
    `holomovement::tests::{one_domain_insight_unfolds_to_every_surface_and_change_re_enfolds_all,
    one_domain_insight_updates_every_surface_plan_receipt_with_one_key}` and CLI
    `model unfold` over all application surfaces.


- `[x]` **H10 — Holomovement measurement receipt.** Measure the whole movement
  on a mixed corpus (books, prose, code, games, CLI, HTTP, storage): count
  distinct source distinctions enfolded, forms/domain insights activated,
  projected surfaces, re-enfoldments, causal digests, retractions and named
  refusals. Publish denominators and a stable movement digest with no
  provenance-free claim.
  - Falsifier: any movement claim lacks a cited source or projection digest; a
    form/domain insight appears without provenance; or the movement digest
    changes when only volatile paths/timings change.
  - Landed slice: `rheo_host::form_movement::movement_report` measures a mixed
    snapshot (books/domain laws, guide prose, structural observed code, game/
    CLI/HTTP/storage forms) with denominators, sources/distinctions enfolded,
    forms/domain insights activated, projected surfaces, re-enfoldments, causal
    digests, retractions, refusals, domain mirror report and a path-stable
    movement digest; `rheo model movement [--json]` publishes it and refuses
    provenance-free forms. Tests: `holomovement::tests::mixed_corpus_movement_receipt_is_provenanced_and_path_stable`
    and CLI `domain_learning.rs` mixed-corpus report/replay assertions.

## Polish checklist — user testing follow-up (2026-12-17)

- `[x]` **P1 — Ledger refresh is automatic on training write paths.** Training
  must derive and append holon projections/distinctions into the ledger
  automatically; no caller may need a manual sync after `train` to make the
  snapshot ledger-authoritative.
  - Falsifier: a freshly trained model has no `form-catalog`/`form-guide`/
    `structural-model`/`domain-insights` projections or distinction events; a
    second training run leaves stale projections that make `load_snapshot`
    disagree; or removing model files after train cannot reconstruct the
    snapshot from the ledger.
  - Landed slice: `form_model::refresh_holon_projections` refreshes shape/domain
    projections, holon layers and distinction events; called by shape/domain
    training, domain retraction and feedback mutation; snapshots reconstruct
    layers from ledger projections when files are absent. Tests:
    `holomovement.rs` train/second-train/ledger-only reconstruction and
    `form_model::tests::ledger_reconstructs_every_layer_and_carries_provenanced_distinction_events`.


- `[x]` **P2 — Every answer path records query participation.** Bare `ask`,
  `plan`, `build`/`create`, and domain answers must append the same idempotent
  `Query` event when a model ledger is present; replay must not duplicate it.
  - Falsifier: a plan/build/ask answer has participation fields but no `Query`
    event in the ledger; changing the surface changes the event for the same
    prompt without a ledger change; or replay appends a second identical event.
  - Landed slice: `code_prompts::record_program_query` stores the plan/program's
    own participation for `plan`/`build`; `ask` records through
    `observe_options_prompt` on JSON and non-JSON paths; domain answers keep
    their existing observer events. Tests: `holomovement.rs` plan/build query
    records and plan replay idempotence; `domain_learning.rs` answered/refused
    query replay.


- `[x]` **P3 — Refusal envelopes stay concise while carrying full latent
  evidence.** Keep `next` short (summary + actionable step) and put exact
  active/latent forms, activation causes, conflicts and falsifiers in one
  `participation` object without dumping every builtin into `next`.
  - Falsifier: a refusal's `next` lists all latent builtin forms; or the full
    latent evidence is missing from the JSON/ledger; or replay changes the
    refusal report.
  - Landed slice: `refusal_envelope` keeps `next` to actionable/rephrase plus a
    one-line count summary; `emit_envelope` attaches the full `participation`
    object (active/latent causes/conflicts/falsifiers/event id) for refusals and
    `Unknown`; domain-answer refusals use one concise `next` line. Tests:
    `holomovement.rs` refusal assertions and `domain_learning.rs` replay checks.


- `[x]` **P4 — Mirror reports are fully exposed, not summarized away.** Plan
  and build JSON output must expose the complete mirror report (omissions,
  revision triggers, surface assumptions); generated source headers stay short
  but link to the receipt.
  - Falsifier: a mirror omission or revision trigger exists in the receipt but
    is absent from plan/build JSON; or the header hides a contradiction that
    changes the plan.
  - Landed slice: `maybe_program_plan` and `build_into` emit complete
    `mirror_report`, `participation` and `active_information` JSON (`--json`);
    generated headers stay short and cite the receipt digest; build progress
    moves to stderr in JSON mode. Tests: `holomovement.rs` plan/build JSON
    assertions and generated test premise citation.


- `[x]` **P5 — Simple user verbs for enfold and feedback.** Add minimal,
  well-scoped CLI verbs for source attachment (`model enfold <form> ...`) and
  verified lower-level retraction (`model feedback <target> ...`), reusing the
  same reason/host operations and ledger events; keep flags obvious and
  refusals named.
  - Falsifier: either operation is API-only; an enfold verb loses the source
    span/relations/falsifier; a feedback verb accepts an unknown target, drops
    dependents, or does not update snapshot/plan/answer on reload.
  - Landed slice: `rheo model enfold <form|key> --source --span [--kind]
    [--text]` attaches a cited passage, preserves span/relations/scope/falsifier
    and records a `Distinction`; `rheo model feedback <form> --outcome --witness`
    computes dependent closure, appends `Feedback`, refreshes projections, and
    accepts idempotent replay; unknown targets and missing flags refuse by name.
    Tests: `holomovement.rs` enfold/unfold/feedback/refusal/replay assertions.


- `[x]` **P6 — Active-information parity across every assembler and generated
  test.** Every surface assembler (`marks_ts`, lines, tasks, word-count,
  counts, board, neighbour, HTTP, retry, construction, sqlite_kv) carries an
  active-information graph/premise citation and mirror receipt, including the
  generated test artifacts.
  - Falsifier: any assembled program has no active premise/artifact citation
    or mirror receipt; a generated test lacks its premise citation; or a
    surface emits a graph that fails `verify`.
  - Landed slice: every `GeneratedProgram` carries a verified
    `active_information` graph and mirror receipt; `cite_movement` stamps code
    and generated test artifacts with their premise/receipt citation;
    prompt-only surfaces (`marks_ts`, construction) construct a verified prompt
    graph; `rheo model` surfaces retain their own graph. Tests:
    `application_plan::every_surface_assembler_carries_premise_and_mirror_receipts`
    (grid, lines, tasks, words, counts, board, marks_ts, neighbour, http, retry,
    storage, construction) and `holomovement.rs` generated test citation.


- `[x]` **P7 — Denominator names are unambiguous.** Separate declared vs
  active domain/law counts and publish denominator notes in the movement
  report so `domain_insights` cannot be mistaken for declared laws.
  - Falsifier: `domain_insights` is reported without distinguishing declared
    vs active laws; or two snapshots with the same declared laws but different
    active (retracted) laws report identical active denominators.
  - Landed slice: `MovementDenominators` separates `domains_declared`/
    `domains_active` and `laws_declared`/`laws_active`; `domain_insights` is
    explicitly active laws; `denominator_notes` documents each count. Tests:
    `holomovement.rs` active-law denominators before/after `model retract` and
    `domain_learning.rs` movement report assertions.


- `[x]` **P8 — End-to-end and property regression lock.** Add an end-to-end
  CLI test covering P1–P7 plus a property test that every catalog form unfolds
  to every surface and re-enfolds to the same key, spans, relations, scope,
  body and counterexamples.
  - Falsifier: any catalog form fails a surface round-trip; or the end-to-end
    user flow breaks without a named red-before witness.
  - Landed slice: `holomovement::tests::every_catalog_form_unfolds_to_every_surface_and_re_enfolds_exactly`
    covers every catalog form across all nine surfaces (key, spans, relations,
    scope, body, counterexamples); `crates/rheo-cli/tests/holomovement.rs`
    exercises P1–P7 end-to-end through the CLI binary.
