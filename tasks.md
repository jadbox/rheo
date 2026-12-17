# Tasks — Rheo

> **Fresh list, 2026-12-17.** Completed checklists are archived at
> [`docs/archive/tasks-2026-12-17-application-plans.md`](./docs/archive/tasks-2026-12-17-application-plans.md):
> application plans (`C2`–`C5`, `G1`–`G4`), holomovement (`H1`–`H10`) and
> polish (`P1`–`P8`).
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

- `[x]` **L1 — Generic document block-form learner.** One domain-neutral block
  grammar over `doc_outline` now recognizes headings, definitions, claims,
  proofs, procedures and ordered steps, constraints, examples, code listings,
  references, tables, lists, notes, and prose paragraphs. `shape-extractor/v11`
  emits text-free `document_form` shapes from ordered section skeletons with
  typed block slots, order constraints, generic vocabulary tokens (as surface
  bindings), and exact source spans; equal skeletons merge across sources and
  structural cores generalize away surrounding prose.
  - Falsifier: `form_blocks::{same_skeleton_merges_across_sources_and_different_order_stays_distinct,block_forms_capture_order_without_source_prose}`,
    `model::{document_forms_train_merge_verify_and_stay_text_free,held_out_document_skeleton_projects_known_against_the_trained_model}`;
    `model verify` rejects unknown block roles, missing slots and non-text-free
    fields.
- `[x]` **L2 — Document-form projection into the shared catalog.** Learned
  `document_form` shapes compile to `LearnedForm`/`FormSpec` as
  `FormScheme::Document` with typed `SlotKind` block slots, block-order phases,
  vocabulary effects, falsifier, and `library:` provenance. `write_document`
  resolves a requested shape to the supported learned `doc_<shape>` form
  (`procedure` → `doc_procedure`) and plans, renders, and parses back through
  the existing `form_document` gate; unknown shapes still refuse by name.
  - Measured: `form_model::tests::document_forms_compile_into_supported_document_specs`
    (`doc_procedure_constraint`, 2 sources, `Procedure`/`Constraint` slots,
    `procedure -> constraint` order, render/parse-back);
    `form_writing::tests::learned_document_shape_resolves_to_a_doc_form_and_writes`
    (`shape=doc_procedure`, `parse_ok=true`).
- `[x]` **L3 — Causal codegen consumer for document forms.** Supported
  `document_form`s match a codegen plan only through generic component tokens;
  each match derives `learned_contract(program,<form>)` over actual
  `has_component` plan facts, attaches the causal `test` witness, and feeds the
  generated `learned_law_replay` source/test plan. Unmatched and single-source
  forms abstain from causal codegen support.
  - Falsifier: `learned::tests::supported_document_forms_derive_replayable_plan_contracts`
    verifies replay rule/derived fact, `test` witness before≠after, no
    contribution for unmatched tokens or single-source forms;
    `test_planner::tests::supported_document_forms_add_replayable_contracts_to_the_test_plan`
    verifies the test plan carries the rule, expected fact, and component facts.
- `[x]` **L4 — Global-library measurement and held-out check.** Retrained with
  `shape-extractor/v11` over 29 library sources: **163 `document_form` shapes**
  (33 multi-source, 273 source-skeleton observations, 143 = 52.4% repeated
  across at least one other source), **409 total shapes** (was 245), 625
  relations, 29/29 sources contributing, 0 refused, 0 source prose leaked.
  Block roles observed: paragraph 88, procedure 87, list 69, code 57, note 54,
  example 47, definition 39, claim 36, table 36, proof 23, constraint 23,
  reference 6. Canonical single-block forms are 10/11 multi-source (64/65
  observations = 98.5% cross-source covered); supported top forms include
  `doc_procedure` (10 sources), `doc_code` (7), `doc_constraint` (5),
  `doc_table` (4). Domain boundary unchanged: 13 domains, 61 candidates, 1319
  terms, 273 fingerprints; expectations only refreshed their
  `origin_model_id` for the new shape model id. `model verify` passes and the
  model contains no source text.
  - Falsifier: `rheo model verify --model-dir models`; held-out skeleton test
    above; leak check over the model JSON. No domain admission gate changed.
- `[x]` **L5 — Gate and receipts.** Targeted tests, full `rheo-reason` lib
  (847), `rheo-code` lib (132), CLI `train` (10), CLI `domain_learning` (10),
  and clippy across `rheo-core`/`rheo-reason`/`rheo-code`/`rheo-host`/`rheo-cli`
  pass. `rheo-cli/src/library.rs` ignores structural `document_form` schemes
  when computing discourse question-form ratios so library candidate reordering
  is unchanged. Live reload: `rheo serve` restarted
  (`http://127.0.0.1:8787 health=ok`) and 4 OpenCode MCP connections reconnected
  on the new binary.
  - Falsifier: clippy `-D warnings`; `rheo-cli --test train`; model verify;
    live service/MCP reload.
- `[x]` **L6 — Repair the Bun plan-battery baseline.** A listing's scope now
  includes the short prose intro after its nearest section heading, so a
  section titled `HTTP Server` that introduces `web applications` scopes its
  `server.js` listing for `make a web server program in Bun`. The window is
  capped at 8 prose lines and stops at headings/labels, preserving unrelated
  refusals.
  - Falsifier:
    `plugin-bash::tests::section_intro_prose_scopes_multi_word_artifacts`
    plans `server.js` with `Bun.serve`; existing unrelated-listing refusal
    still passes; `rheo-host --lib program_creation_prompts_plan_from_their_books`
    passes.
- `[x]` **U1 — General-purpose local environment answers.** OS/kernel/arch,
  working directory, hostname, user, home, shell, CPU, RAM, local date/time are
  answered from observed host state in OpenAI chat, CLI `ask`, and MCP `ask`,
  with place-scoped or generic definition questions left to normal routing.
  - Measured: OpenAI chat replies in ~0.02s warm (first request warms snapshot);
    MCP `ask` returns `operating system: CachyOS ...`; tests in
    `rheo-host::environment::tests` and `rheo-serve` pragmatic route.
- `[x]` **U2 — OpenAI service reply polish.** Code-generation requests no
  longer misroute through document writing; unknown library answers no longer
  carry a misleading `source: global library` prefix; snapshot digest is cached
  by model-file metadata (0.02s warm vs ~2.8s cold).
  - Falsifier: `rheo-cli::writing::tests::code_generation_prompts_are_not_prose_shapes`,
    serve pragmatic test (`write a hello world program in Rust` has no
    `missing shape`), and `chat_json_receipts_report_the_verified_model_snapshot`
    still detects edited model files.
- `[x]` **U3 — Library latency, title/context ranking, and reader budget.**
  Warm 29-document whole-library scope: `what is Rust?` 10.9s -> 3.4–4.5s,
  `what is a closure in Rust?` unknown -> ~1.0s (Rust book p357 definition),
  `what is the capital of France?` 12.9s -> ~2s (honest unknown). Causes fixed:
  scope WordNet now uses the cached ask lexicon; yes/no `FactBundle` builds
  lazily for yes/no shapes only; folded sentence pages build in parallel and
  keep page order; definition candidates prefilter pages before sentence
  segmentation; frame projection dedups by set and filters parsed sentences
  and skips impossible document parses; scope workers use dynamic scheduling;
  possessive `Rust's` definitions score as subject. Title ranking prefers a
  source whose title matches the whole question term (plural and version-digit
  aliases), and a trailing context qualifier (`in Rust`) scopes to
  title-matching sources while other members remain coverage `no_witness` with
  a named reason; a single document must attest the context. `rheo serve`
  bounds reader children at 30s by default (`RHEO_READER_TIMEOUT_SECS`),
  kills/reaps on expiry, returns a named refusal, and releases the reader lock;
  `run_bounded` covers reader/profile/layout/compact/pack invocations.
  Decision: `docs/decisions/0225-reader-context-and-budget.md`.
  - Falsifiers: `rheo-read --test scope` 17 passed (title homonym, context
    coverage, partial-title rejection); `rheo-read --lib context` passed
    (context fallback and possessive definition); `rheo-serve --test serve
    a_hung_reader_is_killed_at_its_budget_and_the_next_turn_recovers` passed;
    `rheo-serve --lib` 52 passed; `rheo-cli --bin rheo` 179 passed; clippy
    `-D warnings` clean for `rheo-read`/`rheo-serve`/`rheo-cli`.
  - Coverage (warm live OpenAI service, 12 general library questions): 10/12
    expected source or honest refusal (6/6 Rust questions, HTML, poem, liver,
    capital-of-France unknown); mean 2.91s, median 2.42s, p95 5.31s (first
    request after restart also warms the verified model snapshot). Remaining
    weak cases: `prime number` picks a homonym passage and `operating system`
    returns a broad mention passage (U4).
  - Pre-existing HEAD reds: `rheo-read` tests `contract_surface`,
    `frozen_holdout`, `frozen_cross_domain` (same frozen speculative-sentence
    assertion), `prompts_holdout`, `prompts_judgment`; CLI
    `docs::a_two_document_question_loads_one_scope`. Stashing this change and
    rerunning on HEAD reproduced `contract_surface`, `frozen_holdout`,
    `prompts_holdout`, `prompts_judgment`, and the CLI docs failure; serve
    integration `the_service_reports_the_prose_cut_ledger` is near the 5s
    test timeout (passes alone in 5.9s).
- `[ ]` **U4 — General prose definition precision (open).** `what is a prime
  number?` cites a `prime example` passage from the mushroom book, and `what is
  an operating system?` returns a broad library mention set; `what is the
  liver?` gets the right dictionary but renders dictionary headword pages as
  definitions. Next: require compound head fallback to keep its category in
  the cited sentence, improve dictionary/heading extraction, and measure a
  larger human-labelled general set.
