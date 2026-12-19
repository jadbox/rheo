# Tasks — Rheo

> **Fresh list, 2026-12-19.** The previous completed list is archived at
> [`docs/archive/tasks-2026-12-19-v3.md`](./docs/archive/tasks-2026-12-19-v3.md).
>
> **V3 summary.** V3 added one order law and active-information receipts
> (order-guided generation with replayable `order_contract`s, cross-IR
> prose↔code questions, natural order questions, bounded higher-order
> projections), multi-book evidence by declared aspect, one outcome loop in
> the learning ledger, compound movement transactions with exact rollback and
> isolated child state, request-fidelity codegen refusals with
> acceptance-backed test plans, and actionable `Unknown` document-gap
> guidance in the OpenAI service. The settled decisions are in
> [`docs/decisions/0226-order-of-orders.md`](./docs/decisions/0226-order-of-orders.md)
> and the design is in [`docs/whitepaper.md`](./docs/whitepaper.md).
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

- `[x]` **V4.0 — Typed conversational state.** Give the OpenAI service and
  MCP explicit, provenance-carrying session state rather than relying only on
  client history or document manifests. State records the effective question,
  turn status/reason, scope attachment digests, cited rows/candidates, and any
  unresolved document gap; follow-up resolution substitutes a new topic into
  the previous question template, retries a pending gap when a new document is
  provided, and returns `clarify` for unresolved references instead of guessing
  a referent. CLI single-invocation use stays stateless. Service integration and
  MCP tests both cover topic substitution, ambiguous-reference clarify, and an
  unknown question retried with a new document. Falsifiers:
  `rheo-host --lib conversation::tests::*`;
  `rheo-serve --test serve a_followup_resolves_against_session_state_and_a_new_document_fills_the_gap`;
  `rheo-cli --test mcp ask_followups_resolve_through_typed_session_state`.
  Evidence: all three commands passed; the service test drives two HTTP turns
  and an attachment retry; the MCP test drives six JSON-RPC calls and checks
  structured `conversation.effective_question` and `clarify`.

- `[x]` **V4.1 — Cited answer composition.** Project reader definitions,
  procedures, contrasts, and passage fallbacks as typed derivations whose every
  claim/step carries a stable span/proof, with named gaps for missing steps or
  unsupported composition; compose a multi-book how-to from a source-attested
  procedure when one candidate document provides it, otherwise keep the cited
  passage fallback with `passages, not a procedure`. Unspanned paraphrase is
  refused. `rheo-read` JSON now carries `composition` (`kind`, `status`,
  `steps[].span{page,quote,proof}`, `gaps`), and multi-book library how-to
  attaches a composed procedure with step rows and page citations when a
  candidate document has explicit steps. Falsifiers:
  `rheo-read --lib query::composition::tests::*`;
  `rheo-cli --test cli how_to_answer_cites_passages_from_multiple_books`,
  `multi_book_how_to_composes_an_attested_procedure`;
  `rheo-serve --lib tests::a_library_how_to_answers_with_cited_aspects_not_a_code_example_refusal`.
  Evidence: 5 composition unit tests passed; all 8 CLI `how_to` tests passed
  including the new composed-procedure test (plain and JSON); manual reader
  JSON showed the typed definition composition with span proof; service how-to
  test passed.

- `[x]` **V4.2 — Obligation-driven codegen and test-plan parity.** Extract
  typed obligations from a `FeatureSpec` (surface, interface/operations,
  storage, interactions, acceptance identifiers) and check the selected backend
  against a declared capability table before generation, refusing any dropped
  obligation by name; require every ready generation to carry an
  acceptance-backed `TestPlan` whose cases cover every declared `Acceptance:`
  row, with no backend silently bypassing the plan. `rheo-code::obligations`
  now owns typed obligations, backend selection, and the capability table;
  every ready generation requires a plan and gains a bounded case for each
  declared acceptance row when the planner only covers core-form rows.
  Falsifiers:
  `rheo-code --lib obligations::tests::*`;
  `rheo-code --lib generator::tests::{every_ready_generation_carries_an_acceptance_test_plan,obligation_mismatch_refuses_before_generation}`;
  `rheo-code --test application_plan *`;
  `rheo-cli --test generate *`.
  Evidence: 3 obligations tests and all 20 generator tests passed; `rheo-code`
  lib 143 passed; `application_plan` 8 passed; CLI `generate` 8 passed with the
  known pre-existing `generate_write_applies_through_the_gate_and_then_reports_no_changes`
  failure unchanged (expected 11 tests vs 7).
