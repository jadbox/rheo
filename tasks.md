# Tasks — Rheo

> **Fresh list, 2026-12-17.** The completed application-plan checklist
> (`C2`–`C5`, `G1`–`G4`) is archived at
> [`docs/archive/tasks-2026-12-17-application-plans.md`](./docs/archive/tasks-2026-12-17-application-plans.md).
>
> **Working thesis — the Holomovement of form and domain.** Following Bohm &
> Hiley, *The Undivided Universe* (§15.3–15.6, §15.11–15.13): the implicate
> order is the movement in which distinctions are enfolded; the explicate order
> is any temporary stable projection (prose, code, plan, test, answer). A form
> is **active information** (§3.2): a small cited organization that directs a
> larger activity of planning, generation, retrieval and verification. Form
> knowledge and domain insight must therefore be two projections of one
> re-enfoldable ledger, not two stores joined by a manual sync hook. Each
> projection is a limited mirror; the whole remains in the movement that
> produces, tests and revises it.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier.

## Tasks

- `[ ]` **H1 — One holomovement ledger for form and domain.** Replace the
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

- `[ ]` **H2 — Enfold and unfold as one certified round-trip.** Add explicit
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

- `[ ]` **H3 — Active-information graph and participation receipts.** Extend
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

- `[ ]` **H4 — Internal relations: the whole is in the part.** Give every form
  and domain insight its relational field in one graph view: requires,
  conflicts, provides, used-by, paired prose/code exemplars, counterexamples,
  provenance tiers and touched domains. Admission, retrieval, planning and
  answering consult the closure, so an accepted part cannot appear as an
  isolated atom; changing or retracting one node updates its dependents.
  - Falsifier: an admitted form or domain law has no provenance/relation edge;
    a query returning a form/law omits its conflict/requirement closure; or a
    retraction leaves a dependent plan, proof or answer unchanged.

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

- `[ ]` **H6 — Two-way subtle levels (super-implicate feedback).** Close the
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

- `[~]` **H7 — Participatory queries and named latent potentials.** Make the
  query an observer event in the same movement: every plan/answer/receipt
  records the active demand, selected forms, latent eligible forms, rejected
  conflicts and missing requirements; refusals and `Unknown` carry the latent
  forms and the exact evidence that would activate them. Idempotent replay over
  the same ledger must produce the same participation report.
  - Falsifier: an eligible form is silently dropped; a refusal gives no latent
    form/activation condition; replay produces a different participation
    report without a ledger change; or the report cites a form not derivable
    from the ledger.
  - Landed slice: `FormCatalog::participation` records demand slots/effects/
    phases, active forms, latent forms with missing slots/effects/phases/
    requirements/conflicts, and `ProgramPlan.participation` is populated by
    `plan_program`/`attach_learned`; test covers latent activation causes.
    Remaining: ledger observer events for query replay and refusal/Unknown
    participation envelopes.

- `[ ]` **H8 — Limited mirrors: explicit abstraction scope and revision
  triggers.** Every `FormSpec`, domain law and generated projection declares
  its abstraction/scope, named refusals, and a revision trigger (a witness
  that would falsify it); planning/answering must refuse or downgrade to
  `Unknown` outside that scope rather than generalizing by resemblance. Emit a
  mirror report naming what the projection omits (unread spans, unverified
  premises, surface-specific assumptions).
  - Falsifier: an out-of-scope request is admitted as a known answer; a form
    or domain law has no scope/falsifier; or the mirror report hides an
    omission that a counterexample later shows changed the answer.

- `[ ]` **H9 — One domain insight, many unfoldings.** Take one domain insight
  learned from prose/examples and unfold it through several application
  surfaces (CLI pipeline, HTTP route, storage flow, game loop) with one shared
  form/domain key and one provenance chain. A change to the insight must
  re-enfold all surfaces and change their plans/tests without per-surface
  duplication.
  - Falsifier: the same insight needs hand-written per-surface restatements; a
    change to it updates one surface but leaves another stale; or surface
    differences change the domain meaning/key.

- `[ ]` **H10 — Holomovement measurement receipt.** Measure the whole movement
  on a mixed corpus (books, prose, code, games, CLI, HTTP, storage): count
  distinct source distinctions enfolded, forms/domain insights activated,
  projected surfaces, re-enfoldments, causal digests, retractions and named
  refusals. Publish denominators and a stable movement digest with no
  provenance-free claim.
  - Falsifier: any movement claim lacks a cited source or projection digest; a
    form/domain insight appears without provenance; or the movement digest
    changes when only volatile paths/timings change.
