# Tasks — Rheo

> **Fresh list, 2026-12-20.** The previous completed list is archived at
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
> **V4–V8 summary.** V4–V8 landed typed conversational state, cited
> composition, obligation-driven codegen, witness-gated changes, field-native
> views and order/active-information projections, the shared
> `ArgumentLexicon`, learned rewrites across prose and codegen, and
> cross-surface fixtures (decisions 0226–0231).
>
> **V9 summary — One movement, no second stores.** Following Bohm & Hiley,
> *The Undivided Universe* (§3.2 active information; §15.3–15.13 implicate and
> explicate order, orders of orders, participation): the implicate movement is
> prior to every explicate form (prose, code, plan, test, answer). Rheo already
> has the vocabulary; V9 removes the remaining parallel authorities. One
> `Field` movement is the sole write authority and every semantic IR is a
> checked, round-tripping projection. One order of orders joins forms, laws,
> obligations, strategies, and oracles. Readers propose whole-context
> candidate cuts resolved by field consistency, not local greedy choice.
> Active information is the only causal criterion. Every act—answer, review,
> generate, fix, compact, test—is one
> observe→enfold→join→unfold→verify→revise movement. Form knowledge and domain
> insight are projections of that movement, not stores joined by a sync hook.
> Each projection is a limited mirror; the whole remains in the movement that
> produces, tests and revises it.
>
> **V10 summary — The active learning loop.** A failed test, oracle, or
> generation is not merely restored; it is an event in the same field movement.
> The learning ledger and compiled models are round-tripping field projections,
> and causal learned forms/connectors from the active-information graph are the
> revision targets. Feedback retracts a target and its dependents, recompiles
> the context, and changes the next plan or refuses by name. A bounded retry
> never re-emits an unchanged plan; an unrelated or advisory form survives.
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
- `[x]` **V4.3 — Insight read/grep, actionable write tips, and MCP adoption.**
  A subagent audit of `rheo mcp serve` found `rheo-help` was 76 KB, the catalog
  lacked `read`/`grep`, write `follow_up` hid actionable hints behind
  `unparsed_claim` noise, and write responses had no explicit accepted/impact
  summary. Added `rheo-host::insight` with `read_report`/`grep_report` and
  renderers: `read` returns requested content plus kind/language, span, outline,
  function contract/coverage/duplicate/risk insights, content/function hashes,
  and concrete next calls; `grep` groups matches by enclosing function or
  Markdown section with per-file insights, regex/ignore-case/context/limits,
  and next reads. Exposed as `rheo read`/`rheo grep`, MCP tools `read`/`grep`
  on `rheo mcp serve`, and `rheo_read`/`rheo_grep` on service `/mcp`.
  `rheo-help` now returns a compact operating guide by default with
  `full:true` for README; initialize instructions lead with read/grep and the
  preview→write→verify loop. `write_report` adds `accepted`, `impact`, and
  `tips` (`accepted`, `impact`, `consideration`, `next`) to structured reports
  and text content for applied/preview/refused writes; MCP exposes `accepted`,
  `impact`, and `tips` top-level; follow-up hints rank rewrite/finding/link
  hints before unparsed claims and compact repeated claim noise. Falsifiers:
  `rheo-host --lib insight::tests::*`;
  `rheo-host --lib write_report::tests::*`;
  `rheo-cli --test tool_command read_and_grep_return_content_with_structural_insight`;
  `rheo-cli --test mcp mcp_help_read_grep_and_write_tips_guide_the_agent`;
  `rheo-cli --test mcp` (34 passed);
  `rheo-serve --test serve openai_chat_and_mcp_tools_and_resources`;
  `rheo-serve --lib` (55 passed); clippy `-D warnings` clean for touched crates.
- `[x]` **V4.4 — Fast grep with ripgrep candidate discovery.**
  `grep_report` now finds candidate files with `rg --files-with-matches --null`
  first when ripgrep is available (or `RHEO_RG_BIN` override), skips build,
  vendor, hidden, and generated trees via explicit globs, reads only matched
  files, and computes code contracts/sections only for those files. A bounded
  walker with the same skip list and report shape is the portable fallback
  (`RHEO_RG=0` forces it); reports carry an `engine` field. Falsifiers:
  `rheo-host --lib insight::tests::grep_uses_ripgrep_when_available_and_keeps_the_same_search_scope`;
  `rheo-cli --test tool_command read_and_grep_return_content_with_structural_insight`;
  `rheo-cli --test mcp mcp_help_read_grep_and_write_tips_guide_the_agent`;
  `rheo-serve --test serve openai_chat_and_mcp_tools_and_resources`.
  Measured in this workspace: repo-wide `rheo grep "fn main" --limit 1`
  returns in 0.23 s on the ripgrep path (0.01 s `rg -l`; candidate files only),
  down from the full walker/explainer path; the forced walker (`RHEO_RG=0`)
  returns the same bounded report shape.

- `[x]` **V4.5 — MCP adoption footer tips.** Core `rheo mcp serve` tool text
  responses append one contextual footer tip naming the next missing surface
  (`read`/`grep` → `change`/`inspect_media`, `edit`/`optimize`/`move` →
  `read`/`grep` and `inspect_media`, `inspect_media` → `read`/`grep` and
  `change`, evidence tools → all three). `rheo-help`, `generate_code` JSON
  payloads, and idempotent repeats omit the tip. Falsifiers:
  `rheo-cli --bin rheo mcp::tests::core_mcp_commands_append_one_contextual_tip`;
  `rheo-cli --test mcp mcp_help_read_grep_and_write_tips_guide_the_agent`;
  `rheo-cli --test mcp` (34 passed); clippy `-D warnings` clean.

- `[x]` **V4.6 — Feedback: incremental edits, dirty snapshots, oracle
  resolution, WGSL review check, faster large-file reviews.** (dzog agent
  workflow feedback)
  - `edit`/`change` accept exact `old_string`/`new_string` (aliases
    `old`/`new`, `replace_all`); missing/ambiguous matches refuse; resulting
    content runs the existing gate.
  - Dirty-tree writes accept explicit `snapshot_files` (relative paths) and
    overlay them into the detached gate worktree; receipts/output label
    `tree.state = dirty-snapshot` with `clean: false`; without the list the
    clean-tree refusal names the way out. Patch writes can overlay extra dirty
    files not in the patch.
  - Oracle resolution is explicit: `worktree_spec` sets the gate worktree cwd,
    previews/writes/refusals carry `oracle: {command, command_template, source,
    root, cwd, staging, env}`, and `UnknownWeakOracle` prints test/cwd/staging
    and returns the witness.
  - WGSL adds `Verb::Check` as a static review (non-round-trip scope, explained
    functions as `reviewed`, compile-time/binding notes, rewrite still
    refused); `review` check no longer fails on WGSL.
  - Large-file review: Rust `audit` is one-pass slices (no per-function source
    rescans), `check_rust` uses one-pass slices and bounded parallel workers,
    inline read checks skip >128 KiB files (scoped reads call `check_file_lines`
    on their range), `audit` skips the emit probe >128 KiB, model shape
    projection skips >128 KiB files and caps text/rows at 12 with an omitted
    count. Measured `crates/rheo-serve/src/lib.rs` (423 KiB): `rheo read` 0.72 s
    (was 39 s), `audit` 0.68 s (was 29 s), `check` 0.27 s (was 32 s); MCP
    `review check` text 584 chars (was 12,279). Falsifiers:
    `rheo-cli --bin rheo operations::tests::incremental_edit_materializes_unique_old_new_and_forwards_snapshot_files`;
    `rheo-cli --test content_gate a_dirty_tree_applies_with_explicit_snapshot_files_and_refuses_without_them`;
    `rheo-cli --test content_gate a_test_that_passes_on_the_reverted_production_refuses`;
    `rheo-cli --test wgsl check_reviews_a_wgsl_file_without_claiming_a_round_trip`;
    `rheo-cli --test wgsl audit_reviews_a_large_wgsl_file`;
    `rheo-host --lib` (314 passed); `rheo-code --lib` (143 passed);
    `rheo-cli --test mcp` (34 passed); `content_gate` (26 passed); clippy
    `-D warnings` clean for touched crates.
  - Deferred: workspace/change-stack session bundling docs + generated gate
    data + code in one named stack beyond one patch/snapshot transaction.

- `[x]` **V4.7 — Propositional reasoning growth checkpoint (manual benchmark).**
  Added pure `rheo_reason::propositional`: recursive natural-language assertion,
  negation, conditional and explicit-disjunction frames over opaque inner
  propositions; exact SAT entailment/refutation over the query's connected
  component with named errors outside the fragment. `rheo ask` answers
  embedded "true, false, or uncertain: <statement>" questions with
  TRUE/FALSE/UNCERTAIN, premise spans, and named refusal on out-of-fragment
  input. Local untracked `benchmarks/` holds primary JustLogic and secondary
  FOLIO projects plus `select_question.py`, `results.jsonl`, `score.py`.
  Measured at checkpoint (validation, one-question selection): **22/26 passed
  (84.6%)** — depth 1 20/20, depth 2 1/1, depth 3 1/1, depth 4–7 0/4 with
  each failure a named `ambiguous conditional boundary` refusal on nested
  frames. No benchmark vocabulary in core; no outside knowledge used.
  Falsifiers: `rheo-reason --lib propositional::tests::*` (10 passed);
  `rheo-cli` `cargo check`; clippy clean for touched crates. Next: resolve
  unique nested boundaries generally and retest fresh/depth questions.

- `[x]` **V4.8 — Nested propositional boundaries, MCP help content, grep
  README.** Quote/bracket-aware candidate scanning plus unique-parse boundary
  selection now resolves nested conditionals and `either ... or ...` frames;
  atoms reject leftover logical/claim-frame fragments. Re-tested the four
  depth 4–7 failures (now correct) and six fresh validation rows (depth 2–7;
  all correct after narrowing over-broad atom rejection). Local running sample:
  JustLogic 32/32 exact answers (depth 1 20/20, depths 2–7 2/2 each); FOLIO
  row 0 matched Uncertain only at opaque-atom level (quantifiers still outside
  the fragment). Falsifiers: `rheo-reason --lib propositional::tests::*`
  (12 passed); depth 4–7 and fresh artifacts; MCP/service help tests. Fixed
  `rheo-help {full:true}` returning only metadata in `structuredContent`: both
  stdio MCP and service `/mcp` now include `text`, `full`, `chars`, `status`,
  `operation`, and `is_error` in `structuredContent` as well as content text.
  Added an explicit MCP `grep` JSON example and service `rheo_grep` parity note
  to README. Falsifiers:
  `rheo-cli --test mcp mcp_help_read_grep_and_write_tips_guide_the_agent`;
  `rheo-serve --test serve openai_chat_and_mcp_tools_and_resources`;
  clippy `-D warnings` clean for touched crates.

- `[x]` **V4.9 — Bounded first-order truth answers for FOLIO and polish.**
  Added pure `rheo_reason::first_order`: a bounded monadic first-order fragment
  over controlled English. The whole argument is the unit; predicates and
  terms are a local lexicon built from the argument with morphological variants
  only (no ontology, benchmark lookup, FOLIO annotations, embeddings, or LLM in
  the answer path). Every sentence keeps its source line.
  - **Reader.** Typed formulas over unary predicates, constants, bound
    variables, `not`/`and`/`or`/`implies`/`forall`/`exists`; quantifiers
    (`all/every/each/any/no/some/a/an`, `everyone/someone/nothing`,
    `there is/are`), relative clauses, noun+PP decomposition, coordination,
    negation, leading/postposed/`only if`/`if and only if` conditionals with
    pronoun consequents, and ground/definite facts. Alternative readings
    (inclusive/exclusive `either … or …`, generic/existential `a/an`,
    wide/narrow negation over `and`/`or`) are evaluated separately; agreement
    returns the answer, disagreement refuses `first_order_ambiguous_reading`.
    Unsupported forms refuse by name; no quantified sentence falls through to
    an opaque atom. Binary/transitive relations, passive roles, and lexical
    synonyms are deferred.
  - **Decider.** Bounded semantic tableau with NNF flattening and literal
    pruning: `True`/`False` require an unsatisfiability proof; `Uncertain`
    carries two open models with term counts; premise inconsistency, bounds,
    and ambiguous readings map to named refusal kinds. Verdicts cite premise
    spans and proof/model warrants.
  - **Wiring and polish.** `rheo ask` truth-value queries route quantified
    arguments to the first-order layer while propositional meta-frames keep
    exact SAT. JSON/text answers carry `answer`, `basis`, `proof_kind`,
    `steps`, `branches`, `readings`, `model_terms`, and spans; refusals use
    `first_order_*` reason codes. Documented the fragment and refusal boundary
    in README and whitepaper; sentence splitting now preserves
    abbreviations such as `No.` and `U.S.`.
  - **Evidence.** `rheo-reason --lib first_order::tests::*` (14 passed);
    `rheo-reason --lib propositional::tests::*` (12 passed);
    `rheo-cli --test ask truth_query_first_order_entails_models_and_refuses_with_spans`
    (passed). Manual sequential FOLIO validation rows 1–10 via
    `select_question.py` (gold read after engine run): **3/10 passed**; row 0
    retest genuinely passes first-order (model-pair `UNCERTAIN`, no opaque
    atoms). Local scoreboard: JustLogic 32/32 (100.0%), FOLIO 4/11 (36.4%);
    full FOLIO validation end-to-end CLI diagnostic: **60/204 correct
    (29.4%)**, 88 `UNCERTAIN` label mismatches (0 wrong definite `TRUE`/
    `FALSE`), 56 named refusals. JustLogic regression stayed 32/32 and all
    1050 validate rows routed propositional. Clippy `-D warnings` clean for
    touched crates. Deferred: binary relations, passive/role mapping,
    synonyms/ellipsis, and world-knowledge/existential-import choices.

- `[x]` **V4.10 — Binary relations and voice projection.** Extend the bounded
  first-order fragment from monadic predicates to local arity-2 relations
  without fixed ontology, synonym tables, or world knowledge.
  - **Reader.** Transitive active verb phrases produce `Relation(subject,
    object)` atoms for definite/proper objects and fresh bound object variables
    with local class guards for indefinite/plural objects; quantifier objects
    bind through the existing quantifier forms. Passive `be V-en by Agent`
    canonicalizes to the active relation with agent/patient roles and keeps
    source-line provenance. Bare-singular passive agents produce
    constant-vs-class `Hypothetical` readings; disagreement refuses as
    `first_order_ambiguous_reading`. Double-object (arity above two) and
    unsupported clause forms refuse by name. Irregular verb lemmas use a
    general morphology table only; possessives remain local flat noun phrases
    in this slice (explicit possessive relations deferred).
  - **Decider.** Keep the bounded tableau fast path. When it returns an open or
    unverified model, fall back to a bounded finite-model search and a grounded
    CNF unsatisfiability proof with guarded Skolem witnesses; finite models are
    exact over the tested domain, grounded refutations are sound over a subset
    of entailed instances, and exhausted bounds remain named `Unknown`.
  - **Evidence.** `rheo-reason --lib first_order::tests::*` **20 passed**:
    active/passive share one atom and plural agent class, object existentials
    bind in rules, class-guard role chain + universal object, fresh variable
    capture avoidance, double-object arity refusal, passive bare-singular role
    ambiguity, plus all V4.9 tests. `propositional::tests::*` 12 passed;
    `rheo-cli --test ask truth_query_first_order_entails_models_and_refuses_with_spans`
    passed. FOLIO validation end-to-end CLI: **63/204 correct (30.9%)**, 85
    `UNCERTAIN` label mismatches (**0 wrong definite `TRUE`/`FALSE`**), 56
    named refusals; up from V4.9's 60/204 (rows 10, 33, 37, 43, 55, 177 now
    answer correctly, including active/passive row 37 and comma-postmodifier
    row 33). JustLogic stays 32/32; all 1050 validate rows match a
    propositional frame and route to SAT. Clippy `-D warnings` clean for
    touched crates; MCP and service restarted.

- `[x]` **V4.11 — Attested nominals, coordination, and bounded generics.**
  Follow the whole-argument order: a prepass gathers each argument's local
  lexical distinctions before composition, so nominal readings do not depend
  on sentence order. Add compositional prenominal suffix decomposition only
  from distinctions attested in the same argument; guard possessive phrases
  from silent intersective folding; parse coordinated ground subjects as
  separate constants; decompose bare noun+PP predicates with modifier negation
  (`with no teeth`); allow progressive/perfect auxiliary relation phrases;
  parse sentence-level coordination, truth wrappers, and `at least one`.
  Indefinite generics carry the bounded generic reading (universal with
  existential import) while retaining the specific/existential alternative
  when no universal adverb forces the generic; universal adverbs (`never`,
  `always`, etc.) select the generic reading.
  - **Evidence.** `rheo-reason --lib first_order::tests::*` **23 passed**
    (new: compositional/coordinated nominals + possessive guard, generic
    import/adverbs, coordination/truth wrappers/at-least-one);
    `propositional::tests::*` 12 passed; CLI test passed; JustLogic 32/32.
    FOLIO validation CLI: **71/204 correct (34.8%)**, 80 `UNCERTAIN` label
    mismatches (**0 wrong definite `TRUE`/`FALSE`**), 53 named refusals; up
    from V4.10's 63/204 (+8: rows 54, 132, 137, 163, 189–192).

- `[x]` **V4.12 — Participial postmodifiers, title constants, and adverb/aux
  order.** Parse reduced participial postmodifiers on subject and nominal
  phrases (`students instructed by professor David`, `a student working in the
  lab`, `a novel written in 2003`) into head class + modifier formula, with the
  head number taken from the attested nominal prefix; treat titled names
  (`professor David`, etc.) as definite constants for passive agents; skip
  internal auxiliaries in infinitives (`to have`) and reorder leading positive
  adverbs before auxiliaries; keep known ground constants ending in `s`
  (`James`) ground even with coordination. Preserve guarded semantics and
  zero definite wrong answers.
  - **Evidence.** `first_order::tests::*` **24 passed** (new participial /
    known-constant composition test); propositional 12; CLI test; JustLogic
    32/32; clippy clean. FOLIO validation CLI: **77/204 correct (38.2%)**, 84
    `UNCERTAIN` mismatches (**0 wrong definite `TRUE`/`FALSE`**), 43 named
    refusals; up from V4.11's 71/204 (rows 157–160 now correct, plus the
    previously folded rows). Committed/pushed and MCP/service restarted.

- `[x]` **V4.13 — Temporal, possessive-predicate, and invariant-subject
  breadth.** Treat leading/trailing `when`/`whenever` clauses as conditionals,
  strip anaphoric `that <noun>` consequent subjects, pass through linking verbs
  (`become`, `seem`, `remain`, ...), allow internal copulas for possessive
  predicate properties (`its survival rate is low`), relax `all` + invariant
  plural agreement, and avoid mistaking an object `by` phrase for passive
  voice in `read the book “Walden” by Henry Thoreau`.
  - **Evidence.** `first_order::tests::*` **25 passed**; propositional 12;
    CLI test; JustLogic 32/32; clippy clean. FOLIO validation CLI: **83/204
    correct (40.7%)**, 91 `UNCERTAIN` mismatches (**0 wrong definite
    `TRUE`/`FALSE`**), 30 named refusals; up from V4.12's 77/204 (+6). MCP and
    service restarted. Remaining refusals are dominated by binding/coordination
    ambiguities and unsupported relational fragments; remaining wrong answers
    are dominated by unguarded-sortal readings that the guarded semantics does
    not assume.

- `[x]` **V4.14 — Verbless class partitions.** Parse top-level `Either <class>
  or <class>.` as a universal disjunction when the branches have no verbal
  reading; preserve the inclusive/exclusive ambiguity for verbal `either … or`
  branches.
  - **Evidence.** `first_order::tests::*` **26 passed** (new verbless-partition
    universal composition test); CLI tests 53 passed; clippy clean. FOLIO
    validation CLI: **84/204 correct (41.2%)**, 92 `UNCERTAIN` mismatches
    (**0 wrong definite `TRUE`/`FALSE`**), 28 named refusals; up from V4.13's
    83/204 (+1: row 39). JustLogic frame routing unchanged (32/32 verified). MCP
    and service restarted.

- `[x]` **V4.15 — Donkey anaphora, bound object pronouns, and dative
  relations.** Recognize conditional antecedents with an indefinite object and
  a bound object pronoun in the consequent (`If Ada watches a film, she
  reviews it`) as a universal over the object; support biconditional donkey
  readings; bind `it` in generic consequents to the antecedent variable;
  encode `<verb> <theme> to <recipient>` as a binary relation with recipient
  fixed in the relation key (distinct recipients stay distinct); strip a
  repeated consequent subject (`the cat`, bare plural NP) so it shares the
  antecedent variable instead of nesting a second quantifier.
  - **Evidence.** `first_order::tests::*` **27 passed** (new donkey/dative/
    repeated-subject test); propositional 12; CLI tests 53; JustLogic manual
    validation sample **32/32**; clippy clean. FOLIO validation CLI:
    **86/204 correct (42.2%)**, 90 `UNCERTAIN` mismatches (**0 wrong definite
    `TRUE`/`FALSE`**), 28 named refusals; up from V4.14's 84/204 (+2: rows
    21–22). MCP and service restarted.

- `[x]` **V4.16 — Named appositives, attested two-word composition, and
  temporal adjuncts.** Parse `a <class> called/named <Name>` as a constant with
  the class guard and relation (`created a podcast called Signals`); allow
  two-word predicate decomposition when both modifier and head are attested in
  the argument (`a popular film`); detach a trailing temporal adjunct
  (`moved to New Haven in 1716`) into a separate conjunct so the base
  predicate remains derivable.
  - **Evidence.** `first_order::tests::*` **27 passed** (expanded donkey test
    with named appositive and temporal adjunct); propositional 12; CLI tests
    53; JustLogic manual validation sample **32/32**; clippy clean. FOLIO
    validation CLI: **86/204 correct (42.2%)**, 88 `UNCERTAIN` mismatches
    (**0 wrong definite `TRUE`/`FALSE`**), 30 named refusals. Correct count is
    flat vs V4.15; two previously silent uncertainty mismatches (rows 66 and
    186) now surface as named ambiguity refusals instead of collapsing.

- `[x]` **V4.17 — Relational objects, named lists, titled appositives, and
  directional disjointness.** Parse relative clauses inside object class
  phrases (`a stable that includes Ivy Nile`), light-verb relational nouns
  with `with` (`has a feud with X`), coordinated object lists (`includes A,
  and B`), prepositional relations (`plays for X`, `loaned out to Y`, `flies
  to Z`), passive participles under `be` auxiliaries, and `along with`
  predicate sharing; detach selected-into membership (`selected into X` ->
  `in X`); parse titled appositives (`the film the Blue Horizon`) as the
  ground name with class guard; parse `A list of <class>: <names>` as class
  membership; derive local `from`/`to` mutual exclusion from explicitly
  stated departure/arrival non-sameness; raise the bounded tableau term cap
  from 16 to 32 for long ground lists.
  - **Evidence.** `first_order::tests::*` **28 passed** (new relational/
    prepositional/list/titled-relation test); propositional 12; CLI tests 53;
    JustLogic manual validation sample **32/32**; clippy clean. FOLIO
    validation CLI: **93/204 correct (45.6%)**, 81 `UNCERTAIN` mismatches
    (**0 wrong definite `TRUE`/`FALSE`**), 30 named refusals; up from V4.16's
    86/204 (+7: rows 12, 14, 35, 68, 180, 181, 201). MCP and service
    restarted. Remaining mismatches are dominated by unguarded sortal
    readings, existential-import choices for bare plurals, and external
    lexical/world facts; remaining refusals by ambiguity-disagreement policy
    and unsupported nested coordination/relative fragments.

- `[x]` **V4.18 — Certain quantifiers, including-appositives, and possessive
  partitives.** Treat `certain` as an existential determiner; allow modal
  prefixes in prepositional relations (`can occur in certain animals`); trim
  `, including ...` appositive tails on relation objects; parse `All of
  <Owner>'s <participle> <head-noun>` as a relational guard over the head
  noun plus the owner relation; allow an attributive language/property prefix
  when the argument attests the corresponding `in <prefix>` predicate
  (`English book` with `in English`).
  - **Evidence.** `first_order::tests::*` **28 passed** (expanded relational
    test with `certain`, `including`, and possessive partitive/attributive
    composition); propositional 12; CLI tests 53; JustLogic manual validation
    sample **32/32**; clippy clean. FOLIO validation CLI: **95/204 correct
    (46.6%)**, 79 `UNCERTAIN` mismatches (**0 wrong definite `TRUE`/`FALSE`**),
    30 named refusals; up from V4.17's 93/204 (+2: rows 6 and 150). MCP and
    service restarted.

- `[x]` **V4.19 — Typed local frames and proof-carrying first-order readings.**
  Add `local_frame` with typed `FrameProvenance` (key, words, arity, roles,
  directions, guards, rules, spans), `ReadingProvenance` (line, span, rules,
  frames, guards, atoms, ambiguity), typed `RuleId`/`AmbiguityKind`, and data
  rule tables. The whole-argument prepass now records local frame spans; the
  main parser merges them and every parsed atom/guard receives frame, rule,
  and span provenance. Ambiguity alternatives mark their reason (`either`
  inclusive/exclusive, indefinite generic/existential, negation scope, bare
  number, passive bare role); subjects/objects retain explicit guards with no
  dropping. Raw special checks for named lists, possessive partitives,
  selected-into membership, `along with`, and departure/arrival non-sameness
  now dispatch through rule tables (`RAW_FRAME_RULES`, `PHRASE_REWRITES`,
  `COMPANION_RULES`, `DISJOINTNESS_RULES`) rather than inline literals.
  `Outcome` exposes `frames` and `reading_provenance`; CLI JSON emits both.
  - **Falsifiers and evidence.** `first_order::tests::*` **29 passed** (new
    provenance test checks every reading atom and guard maps to a frame with
    rules/spans, passive direction/arity, ambiguity reasons, and rule tables);
    propositional 12; CLI `ask` 53 passed (JSON provenance assertions);
    JustLogic manual validation sample **32/32**; clippy `-D warnings` clean.
    FOLIO validation CLI preserved: **95/204 correct (46.6%)**, 79
    `UNCERTAIN` mismatches, **0 wrong definite `TRUE`/`FALSE`**, 30 refusals.
    Dogfood: `rheo ask` on the whitepaper sentence `Every claim is a clause
    with a span.` returns `TRUE` with `p1/query` reading provenance and
    `p0:claim`/`p1:clause`/`p2:span` frames. MCP and service restarted.

- `[x]` **V4.20 — Role and containment frames.** Reify copular role nouns
  (`The winner of E was S` / `S was the winner of E`; `The script editor for B
  was A` / `A was the script editor for B`) into binary relation frames with
  declared argument order, and project local containment cues (`includes the
  city/cities of`, `home to the city of`, `a city in`) into one `city_in`
  relation frame from the rule tables. Frames record `RoleFrame` /
  `ContainmentFrame` rules and roles in the V4.19 provenance ledger.
  - **Evidence.** `first_order::tests::*` **30 passed** (new role/containment
    composition and provenance test); propositional 12; CLI `ask` 53 passed;
    JustLogic manual validation sample **32/32**; clippy `-D warnings` clean.
    FOLIO validation CLI: **96/204 correct (47.1%)**, 78 `UNCERTAIN`
    mismatches (**0 wrong definite `TRUE`/`FALSE`**), 30 named refusals; up
    from V4.19's 95/204 (+1: row 60). MCP and service restarted.

- `[x]` **V4.21 — Existential coordination with role frames.** Split `There was
  <NP1> and <clause2>` into a conjunction of the existential reading of NP1 and
  the compositional sentence reading of clause2 when both sides parse; this
  joins with V4.20 role frames so event/winner queries and existential
  conjunctions parse without swallowing the second clause into the first.
  - **Evidence.** `first_order::tests::*` **30 passed** (role/containment test
    includes existential coordination); propositional 12; CLI `ask` 53
    passed; JustLogic manual validation sample **32/32**; clippy
    `-D warnings` clean. FOLIO validation CLI: **98/204 correct (47.5%)**, 78
    `UNCERTAIN` mismatches (**0 wrong definite `TRUE`/`FALSE`**), 28 named
    refusals; up from V4.20's 96/204 (+2: rows 194–195). MCP and service
    restarted.

- `[x]` **V4.22 — Missing-link diagnostics for `Uncertain`.** Add typed
  `MissingLink` (`QueryOnlyFrame`, `ModelDifference`) to `Outcome`. From the
  V4.19 reading provenance, name query frames whose spans never include a
  premise (`frame ... appears only in the query`); from the two open models,
  name the literals on which they differ (`models differ on ...`) with their
  frame keys. Missing links are sorted/deduplicated, emitted in CLI JSON and
  text (`missing: ...`), and remain empty for definite `TRUE`/`FALSE`.
  - **Evidence.** `first_order::tests::*` **31 passed** (new missing-link test:
    query-only frame, model difference, empty on entailment); propositional
    12; CLI `ask` 53 passed (JSON/text provenance and missing assertions);
    JustLogic manual validation sample **32/32**; clippy `-D warnings` clean.
    FOLIO validation CLI preserved: **98/204 correct (47.5%)**, 78
    `UNCERTAIN` mismatches (**0 wrong definite `TRUE`/`FALSE`**), 28 refusals.
    MCP and service restarted.

- `[x]` **V4.23 — ProofWriter adapter and proof-certificate replay.** Add
  `rheo-reason::proofwriter` accepting flexible ProofWriter JSONL (`theory`
  strings, arrays, or facts/rules objects; `question`; `answer`
  True/False/Unknown; optional string/list/object `proof`). Map theory and
  question through the first-order local-frame reader, emit deterministic
  `ProofCertificate`s carrying spans, typed frames, reading provenance,
  missing links, and official proof steps, and replay by recomputing the
  certificate and checking every atom/guard frame/span path. Add binary
  `rheo-proofwriter <jsonl>` and `evaluate_jsonl_file`. No corpus is embedded.
  - **Evidence.** `proofwriter::tests::*` **2 passed** (4-example synthetic
    JSONL: True/False/Unknown, theory array, official proofs, replay of all
    certificates, tamper rejection, wrong-answer classification, named
    refusal); `cargo run -p rheo-reason --bin rheo-proofwriter -- <sample>`
    reports `2/2 correct, 0 wrong, 0 refused, 2 replayed`; clippy
    `-D warnings` clean. FOLIO validation preserved at V4.22's **98/204
    correct**, **0 wrong definite**.

- `[x]` **V4.24 — Self-dogfood suite over Rheo’s docs and code.** Add
  `crates/rheo-cli/tests/self_dogfood.rs`:
  - attested prose cases extract exact quotes from `docs/whitepaper.md` and
    `docs/testing.md`, verify the source line, evaluate with
    `evaluate_document`, and require reading/frame provenance for every atom;
  - a Rust code case finds `flatten_proof_value` in
    `crates/rheo-reason/src/proofwriter.rs`, checks its source span, and runs
    `rheo_rust::ADAPTER.explain` twice for deterministic replay.
  - **Evidence.** `cargo test -p rheo-cli --test self_dogfood` **2 passed**;
    missing files, missing quotes, or missing spans fail by assertion; clippy
    clean; MCP and service restarted.

- `[x]` **V4.25 — Named role/title frames.** Parse `The <role> <Title> was
  used for <Object>` and the object phrase `a <class> with the <role>
  <Title>` into the same named-role binary frame, introducing an existentially
  bound class instance guarded by the role relation (`working_title(title,
  series)`). Also decompose a comma-appositive article phrase into a prefix
  property plus an attested suffix head (`a British Sitcom series` -> British
  Sitcom ∧ Series), keeping the class head available for role queries.
  - **Evidence.** `first_order::tests::*` **31 passed** (role/containment test
    now covers working-title role composition and `NamedRoleFrame` provenance);
    propositional 12; CLI `ask` 53 passed; JustLogic manual validation sample
    **32/32**; clippy `-D warnings` clean. FOLIO validation CLI: **99/204
    correct (48.5%)**, 77 `UNCERTAIN` mismatches (**0 wrong definite
    `TRUE`/`FALSE`**), 28 named refusals; up from V4.24's 98/204 (+1: row 69).
    MCP and service restarted.

- `[x]` **V4.26 — One frame-composition law and active-rule accounting.**
  Add `ReadingAlgebra` (atom, not, and/all, or, implies, forall, exists,
  map-not, product-and/or/implies) as the single formula-construction path for
  frame constructors, conditionals, guards, negation, disjunction/conjunction,
  and quantifiers. Replace the separate `try_*_frame` methods with one
  `FRAME_CONSTRUCTORS` table and a stage-dispatched
  `apply_frame_constructors` / `build_frame_constructor` path for named-role,
  subject-role, containment, and role-predicate frames. Add
  `LocalFrameLedger::active_rules`: rules are active only when they appear in
  emitted reading traces or in frames referenced by those traces; expose
  `Outcome.active_rules` and CLI JSON `active_rules`.
  - **Evidence.** `first_order::tests::*` **31 passed** (role/containment test
    now asserts active rules and constructor-table stages); ProofWriter **2
    passed**; self-dogfood **2 passed**; CLI `ask` 53 passed; JustLogic manual
    sample **32/32**; clippy `-D warnings` clean. FOLIO validation CLI preserved:
    **99/204 correct (48.5%)**, **0 wrong definite `TRUE`/`FALSE`**, 77
    `UNCERTAIN`, 28 refusals. `try_*_frame` methods are removed and all
    constructor provenance remains in `Outcome.frames` / `reading_provenance`.
    MCP and service restarted.

- `[x]` **V4.27 — General light-head modifiers, coordinated conditional
  antecedents, and ProofWriter corpus calibration.** Make the reader generally
  smarter from real ProofWriter findings: treat comma-separated adjectives
  before light generic heads (`things`, `people`) as conjunctive sortal
  modifiers while preserving compound adjective tokens (`four-sided`); parse a
  generic consequent introduced by a different definite subject as a ground
  sentence instead of reusing the antecedent variable; combine coordinated
  conditional antecedents with a shared quantified subject (including
  pronominal/negated predicate conjuncts). Extend the adapter to accept the
  official `translation.en`/`translation.ro` record format, parse sentence IDs
  in context, and report `naf` (negation-as-failure) gold proofs separately
  without adopting closed-world negation. No corpus is committed.
  - **Evidence.** Local ProofWriter dev slice (199 valid records, external
    file): **181/199 correct**, **18 wrong (all 18 NAF-dependent)**, **0
    refused**, **199 replayed**. General changes are covered by
    `first_order::tests::light_heads_and_coordinated_conditionals_compose`;
    first-order **32 passed**, ProofWriter **3 passed**, self-dogfood **2**,
    CLI `ask` 53, JustLogic manual sample **32/32**, clippy `-D warnings`
    clean. FOLIO validation CLI preserved: **99/204 correct (48.5%)**, **0
    wrong definite `TRUE`/`FALSE`**, 77 `UNCERTAIN`, 28 refusals. MCP and
    service restarted.

- `[x]` **V4.28 — Causal active-information ablation and expanded
  self-dogfood gate.** Add deterministic `Outcome.reading_digest` (derived from
  truth path, proof/search counts, frames, reading provenance, missing links,
  and active rules) and a constructor-disable path through
  `evaluate_document_with_disabled`; prove every `FRAME_CONSTRUCTORS` entry is
  causally active by comparing enabled and disabled reading digests. Expand
  self-dogfood to three attested prose cases (`docs/whitepaper.md`,
  `docs/testing.md`), an attested prose refusal (`whose` relative query),
  two own Rust functions (`proofwriter::flatten_proof_value`,
  `local_frame::active_rules`) with span + deterministic explanation replay,
  and an end-to-end CLI JSON check for answer, frames, reading provenance,
  empty missing links, active rules, and `reading_digest`.
  - **Evidence.** `first_order::tests::*` **33 passed** (new causal ablation
    test); ProofWriter **3 passed**; self-dogfood **3 passed**; CLI `ask` 53
    passed; JustLogic manual sample **32/32**; clippy `-D warnings` clean;
    external ProofWriter dev slice preserved **181/199 correct, 18 wrong (all
    NAF-dependent), 0 refused, 199 replayed**; FOLIO validation CLI preserved
    **99/204 correct (48.5%)**, **0 wrong definite `TRUE`/`FALSE`**, 77
    `UNCERTAIN`, 28 refusals. MCP and service restarted.

- `[x]` **V4.29 — Explicit closed-world hypothesis projection.** Add
  `evaluate_closed_world_hypothesis` (never the default answer path) that
  instantiates negative rule-condition templates over argument constants,
  assumes their negations only when not entailed by the open-world premises,
  and labels every assumption in `Outcome.hypothetical_assumptions`. Add
  `ProofWriterExample` closed-world evaluation/replay (`--closed-world`), with
  certificates recording `closed_world` and assumptions, and prefer irregular
  finite-past verbs over ambiguous `-s` nouns in no-aux clause splits /
  preserved verbless `either` class partitions.
  - **Evidence.** First-order **34 passed**; ProofWriter **3 passed**; external
    ProofWriter dev slice: open-world **181/199 correct, 18 wrong (all
    NAF-dependent), 0 refused, 199 replayed**; explicit closed-world
    hypothesis: **199/199 correct, 0 wrong, 0 refused, 199 replayed**. CLI
    `ask` 53, JustLogic **32/32**, clippy `-D warnings` clean; FOLIO validation
    preserved **99/204 correct (48.5%)**, **0 wrong definite `TRUE`/`FALSE`**,
    77 `UNCERTAIN`, 28 refusals. MCP and service restarted.
- `[x]` **V4.30 — Cross-projection unified ledger.** Add `cross_ledger` with
  one `CrossLedger` claim graph over `Prose` (`Outcome.frames`/`named_terms`
  from attested readings) and `Code` (function symbol + deterministic adapter
  explanation) projections, source digests, shared distinction edges, typed
  `CrossGap` missing-projection refusals, and replayable `CrossCertificate`.
  Own-prose `Provenance is part of the answer.` and own-code
  `proofwriter::provenance_complete` answer a single `provenance` distinction
  query; one-sided queries (`answer`, `complete`) name the missing code/prose
  projection. Falsifiers: certificate replay rejects changed source; no
  manual sync hook or benchmark vocabulary; CLI/self-dogfood all green.
  - **Evidence.** `cross_ledger::tests::*` **1 passed**; new self-dogfood test
    **4 total passed**; first-order **34 passed**; ProofWriter **3 passed**;
    CLI `ask` 53 passed; FOLIO **99/204 correct**, **0 wrong definite**;
    ProofWriter dev slice open-world **181/199**, closed-world hypothesis
    **199/199**; clippy clean; MCP and service restarted.

- `[x]` **V4.31 — Consistency-checked closed-world hypothesis completion.**
  Select each hypothetical negation only when premises plus already-selected
  assumptions plus that negation are satisfiable (`Sat::Model`), preventing
  interacting negative rules from producing contradictory assumptions. Add a
  regression test where NAF-like rules derive a positive atom only via another
  negative assumption; closed-world mode derives it instead of assuming its
  negation. This generalizes the V4.29 hypothesis projection for any first-order
  rule interaction.
  - **Evidence.** First-order **35 passed** (new consistent-hypothesis test);
    ProofWriter **3 passed**; self-dogfood **4 passed**; clippy `-D warnings`
    clean. ProofWriter random dev sample (500 records): open-world **457/500
    correct, 43 wrong (all NAF-dependent), 0 refused, 500 replayed**;
    consistency-checked closed-world **500/500 correct, 0 wrong, 0 refused, 500
    replayed** (previously 498/500 with 2 inconsistent refusals). FOLIO
    validation preserved **99/204 correct**, **0 wrong definite `TRUE`/`FALSE`**,
    77 `UNCERTAIN`, 28 refusals. MCP and service restarted.

- `[x]` **V4.32 — Semantic cross-projection claim ledger.** Upgrade the
  bounded cross-projection ledger from lexical word nodes to first-class
  `SemanticClaimNode`s (subject, predicate, object, polarity, distinctions,
  rules, source span/digest) extracted from prose `Outcome.claims` and code
  function/explanation claims. Add `query_claim_distinction` and
  `replay_claim`: a single query returns a `SemanticClaimCertificate` with both
  claim nodes and explicit prose/code attestation edges, or a typed `CrossGap`
  naming the missing projection/claim. Replay rejects changed source spans or
  digests.
  - **Evidence.** `cross_ledger::tests::*` **1 passed** with semantic claim
    assertions; self-dogfood **4 passed** with own-prose/own-code semantic
    claim certificate and stale-replay rejection; first-order **35 passed**;
    ProofWriter **3 passed**; FOLIO preserved **99/204 correct**, **0 wrong
    definite `TRUE`/`FALSE`**; ProofWriter random dev slice open-world
    **457/500** (43 NAF-dependent) and consistency-checked closed-world
    **500/500**, 0 refused, 500 replayed; clippy `-D warnings` clean; MCP and
    service restarted.

- `[x]` **V4.33 — Single-frame image review default.** Lower the active image
  request limit to one frame while retaining the two-frame panel split,
  roles, comparison prompt, and composite logic behind
  `TWO_FRAME_PANELS_ENABLED = false`; `--panels 2`/`2x1`, MCP `panels: 2`,
  `RHEO_VISION_PANELS=2`, `--roles`, and detected multi-frame composites refuse
  by name before vision runs. CLI and MCP share one panel parser/limit.
  - **Evidence.** `image::tests` **23 passed** (single-frame parser/refusal and
    retained two-frame prompt tests); `rheo-cli --test image` **16 passed**;
    `operations::tests` **8 passed**; `--test mcp` 33/34 passed (the one
    failure is the pre-existing global-library fallback in
    `missing_explicit_code_paths_refuse_instead_of_reading_the_library`);
    self-dogfood **4 passed**; clippy `-D warnings` clean.

- `[x]` **V4.34 — Lawful cross-projection connector.** Require the
  cross-projection ledger to connect prose and code only through the shared
  `cross_order` law over canonical `Spec`/`CoreIR` forms. Add
  `add_prose_spec` and `add_code_core`, `CrossConnector` with canonical form
  id/common atoms/rule, typed derivation edges, and `CrossGapKind` naming
  `missing_prose_support`, `missing_code_support`, or `no_lawful_connector`.
  Shared vocabulary alone refuses; one-sided support names the projection;
  replay rejects changed source digests; no manual pair table or sync hook.
  - **Evidence.** `cross_ledger::tests` **2 passed** (canonical connector and
    lexical-only refusal); self-dogfood **4 passed** with own docs/prose
    lexical refusal and own `active_rules` explanation/`CoreIR` lawful
    connector replay; first-order **35 passed**; ProofWriter **3 passed**;
    clippy `-D warnings` clean. FOLIO/ProofWriter behavior unchanged.

- `[x]` **V4.35 — Preserve cross-projection frontier and order refusals.**
  Replace first-pair selection with a typed join result that preserves
  `Highest::Found` unique certificates, `Highest::Frontier` as a named
  `ambiguous_connector` gap listing competing candidates, and
  `Highest::Refused` as `order_refused` with the exact refusal code
  (`no_common_form`, `not_connected`, `conflict`, `fuel_exhausted`,
  `malformed_grid`, `lossy`, etc.). One-sided distinctions remain
  `missing_prose_support`/`missing_code_support`; lexical-only overlap remains
  `no_lawful_connector`. Replay rejects changed source digests and certificate
  drift; no insertion-order tie break.
  - **Evidence.** `cross_ledger::tests` **4 passed** (unique connector, lexical/
    order refusal separation, ambiguous frontier naming ≥2 candidates, natural
    Outcome claim connector); self-dogfood proves an own `active_rules` frontier
    refusal and unique connector replay; first-order **36 passed**; ProofWriter
    **3 passed**; clippy `-D warnings` clean.

- `[x]` **V4.36 — Natural prose Outcome claims → canonical Spec lowering.**
  Add `Outcome::claim_specs` to project every grounded `ClaimFact` into one
  canonical `Spec` effect using only attested frame words, term arguments,
  polarity, sortal guards, and frame spans; unary properties become
  `predicate`/`negated_predicate` effects, binary claims become
  `relation`/`negated_relation`, and no surface sentence is re-parsed.
  `add_prose_reading` attaches these canonical forms automatically; add
  projection-distinct `CrossMember::Contract` and `CrossLedger::add_code_spec`
  so code contracts can connect to natural prose claims through the same order
  law.
  - **Evidence.** `first_order::tests::outcome_claims_lower_to_canonical_specs`
    passed; first-order **36 passed**; `cross_ledger::tests::
    natural_outcome_claims_attach_canonical_spec_and_join_code_contract` passed;
    `cross_ledger` **4 passed**; self-dogfood **4 passed**; ProofWriter **3
    passed**; clippy `-D warnings` clean; FOLIO/ProofWriter semantics unchanged.

- `[x]` **V4.37 — Whole-argument Outcome → canonical Spec projection.** Add
  `OutcomeForm`/`Outcome::argument_specs` projecting every premise/query
  formula reading into canonical `Spec` effects: structural markers for
  conjunction, disjunction, implication, negation, universal, and existential
  with `binders`/`form`; atom predicate/relation effects; preserved polarity,
  guard effects, and spans. Capture source readings before synthetic direction
  axioms and closed-world assumptions so hypotheticals never become observed
  argument forms. `add_prose_reading` attaches claim forms and adds distinct
  whole-argument form nodes while preserving ambiguous readings as separate
  forms.
  - **Evidence.** First-order **37 passed**, including
    `outcome_argument_specs_project_whole_formulas` (universal, conditional,
    ambiguous disjunction, existential, guarded universal);
    `cross_ledger` **5 passed**, including
    `whole_argument_outcome_forms_join_code_contracts` (universal prose form
    joins a code contract and ambiguous readings remain distinct);
    self-dogfood **5 passed**, including own whitepaper universal lowering;
    ProofWriter **3 passed**; clippy `-D warnings` clean; FOLIO/ProofWriter
    semantics unchanged.

- `[x]` **V4.38 — Causal active-information cross-projection answer.**
  Add `CrossLedger::query_claim_distinction_masked` so the same bounded query
  can run with one connector id masked. Add `rheo_host::cross_answer`:
  `answer_cross_projection` builds one real `rheo_effect::Envelope` carrying
  the certified connector, common atoms, typed derivation edges/path, both
  source spans and source digests, and the certificate digest. The baseline
  envelope is compared with the masked-counterfactual envelope: changed digest
  → `causal` receipt naming changed artifacts; unchanged digest → `advisory`
  receipt with no changed artifacts. `replay_cross_answer` rebuilds the fresh
  answer, verifies the baseline digest and causal/advisory invariants, and
  rejects stale source digests or tampered receipts.
  - **Evidence.** `rheo-host --lib cross_answer` **2 passed** (causal envelope
    + stale replay rejection; unused connector advisory + refusal replay);
    `cross_ledger` **6 passed** (masked connector counterfactual); self-dogfood
    **5 passed** (own `active_rules` causal envelope/receipt, unused connector
    advisory, stale ledger replay rejection); first-order **37 passed**;
    ProofWriter **3 passed**; clippy `-D warnings` clean. Verification gates
    preserved: FOLIO **99/204 correct, 0 wrong definite, 77 uncertain, 28
    refusals**; ProofWriter dev slice open-world **181/199** (18 NAF-dependent),
    closed-world **199/199**, 0 refused, 199 replayed.

- `[x]` **V4.39 — Sound relative-clause guards.** Admit object-relative
  predicates only when they are subject-relative (`animals that are extinct`)
  and refuse explicit-subject/object-gap relatives (`books that John wrote`) by
  name; compose the relative clause with the object's class guard for
  existential, universal, and negative objects. Parse reduced `to be
  <participle>` relatives while keeping `to` in the predicate key so the
  infinitive form does not collapse into the plain participle; handle
  hyphenated participles and the irregular `breed`/`bred` pair.
  - **Evidence.** First-order **40 passed** (reduced and object-relative guard
    composition, explicit-subject refusal helper, document refusal test);
    `proofwriter` **3**, `cross_ledger` **6**, `rheo-host cross_answer` **2**,
    `self_dogfood` **5**, clippy `-D warnings` clean. FOLIO validation
    **100/204 correct, 0 wrong definite, 78 uncertain, 26 refusals** (row 144
    refused → uncertain, row 143 refused → uncertain but gold true); ProofWriter
    dev slice open-world **181/199** (18 NAF-dependent), closed-world
    **199/199**, 0 refused, 199 replayed — unchanged.

## V5 — The Order Field

Plan decision: [`docs/decisions/0227-order-field.md`](./docs/decisions/0227-order-field.md).
One carrier, one movement, one law, many projections: extend the order law
from forms/rules/code to the whole semantic core without flattening polarity,
tier, scope, interval, or order level.

- `[x]` **V5.0 — The Order Field carrier (`Formula` → cells → `Spec` pilot).**
  Add decision 0227 and `rheo-reason::field`: content-addressed `Cell`
  (`path`, `label`, `contact`, `polarity`, `tier`, `scope`, `support`),
  support-excluded identity, `Cell::grid()` lowering to `DistinctionGrid` with
  qualifier-sensitive contact, append-only `Field` movement
  (`Observe`/`Admit`/`Retract`), replay, and digest. Route `Outcome` formula
  projections through cells: `OutcomeForm` stores claim label plus cells;
  `Outcome::argument_specs` re-spans cells and projects `Spec` from them.
  Falsifiers: `field::tests::*` (support merge on repeated observation, named
  retraction/replay, rooted prefix-closed qualifier-sensitive grid);
  `first_order::tests::formula_readings_are_field_cells_projected_to_specs`;
  first-order **41**, `cross_ledger` **6**, `rheo-host cross_answer` **2**,
  `self_dogfood` **5**, clippy `-D warnings` clean; FOLIO **100/204 correct,
  0 wrong definite**; ProofWriter open **181/199** (18 NAF-dependent), closed
  **199/199**, 0 refused, 199 replayed.

- `[x]` **V5.1 — Express one parser law as an admitted enfoldment.** The
  V4.39 relative-object guard is admitted as a field enfoldment cell
  (`Cell::enfoldment`, `Field::enfold`), formula effect cells carry their
  admitted rule laws in `Support::laws`, and `Outcome` owns one `Field`.
  `Outcome::law_receipt` masks a law and compares the field digest: changed is
  causal, unchanged is advisory. `RuleId::RelativeObjectClass` is now noted by
  object-relative guard composition and subject/object guard provenance is
  separated. Falsifiers:
  `first_order::tests::relative_guard_is_an_admitted_field_law_and_masks_causally`
  (field enfoldment cell, cells carrying `relative_object_class`, Spec
  projection, witness replay, causal active law and advisory unused law);
  `field::tests::law_mask_is_a_causal_or_advisory_counterfactual`; first-order
  **43**; FOLIO **0 wrong definite**; ProofWriter unchanged.

- `[x]` **V5.2 — One proof/witness carrier.** Add `field::Witness` /
  `WitnessStep`: a witness is a sealed projection of `Field` events (observe /
  admit / enfold) with one digest, replayed against the field (`verify`) and
  intact on its own (`is_intact`). `Outcome` admits the query conclusion as a
  field proof cell and stores `proof_witness`; `Outcome::replay_witness`
  rebuilds it from the field and movement. `SemanticClaimCertificate` carries
  a sealed `cross_claim` witness. The tableau remains a search/decision
  strategy over the same field/witness carrier, not a separate proof store.
  Falsifiers: `field::tests::witness_projects_field_movement_and_replays`;
  `first_order::tests::relative_guard_is_an_admitted_field_law_and_masks_causally`
  (`replay_witness`); `cross_ledger::tests::cross_ledger_nodes_and_witness_project_from_one_field`
  (`witness.is_intact`); ProofWriter dev replay **181/199** open, **199/199**
  closed, 199 replayed.

- `[x]` **V5.3 — Cross-ledger as field projection.** `CrossLedger` now stores
  one `Field` plus only the thin `CrossMember` IR adapters needed by the shared
  order join; `SemanticClaimNode`s and source digests are reconstructed
  projections over field cells (`CrossLedger::nodes`, `field()`), not a
  parallel node map or source map. Certificate witness/digest participates in
  replay; stale source digests still refuse. Falsifiers:
  `cross_ledger::tests::cross_ledger_nodes_and_witness_project_from_one_field`
  (field movement digest changes on new projection, replay equals field,
  nodes/sources project, witness intact, certificate replays); `cross_ledger`
  **7**; `rheo-host cross_answer` **2**; `self_dogfood` **5**.

- `[x]` **V5.4 — One active-information delta.** Move `CounterfactualReceipt`
  to `field`: `measure` is the one law (changed digest -> causal with named
  changed artifacts; unchanged -> advisory with artifacts cleared; `is_valid`
  checks the invariants). Re-export from `holomovement`; route
  `ActiveInformationGraph::counterfactual_connector`, `rheo_host::cross_answer`,
  and `rheo_host::form_order` plan/answer/test consumer receipts through it;
  field law masking uses the same receipt. Falsifiers:
  `field::tests::law_mask_is_a_causal_or_advisory_counterfactual`;
  `holomovement` **12**; `rheo-host form_order` **8** (causal/advisory
  plan/answer/test receipts); `cross_answer` **2**.

- `[x]` **V5.5 — Parser/frame laws as data.** Add `SENTENCE_WRAPPERS` and
  `RELATIVE_MARKERS`/`OBJECT_RELATIVE_MARKERS` tables in `local_frame`; parse
  truth wrappers by table, use table markers for relative clauses, and admit
  every active parser/frame rule as an enfoldment cell in the outcome field.
  Existing `RAW_FRAME_RULES`, `PHRASE_REWRITES`, `COMPANION_RULES`,
  `DISJOINTNESS_RULES`, `ROLE_FRAME_RULES`, `CONTAINMENT_RULES`, and
  `FRAME_CONSTRUCTORS` remain data tables. Surface adapters propose readings;
  the field gate records law admission. Falsifiers:
  `first_order::tests::truth_wrappers_are_table_driven_and_admitted_laws`;
  `first_order::tests::frame_constructors_are_causally_active` (each enabled
  constructor admits an enfoldment cell and has a causal law receipt; disabled
  constructor changes the digest); first-order **43**; FOLIO **100/204 correct,
  0 wrong definite**; ProofWriter unchanged.

- **V5 final verification (2026-12-20).** `rheo-reason --lib` **957 passed**;
  `rheo-host --lib` **316 passed** (14 ignored); `proofwriter` **3**;
  `cross_ledger` **7**; `self_dogfood` **5**; clippy `-D warnings` clean.
  FOLIO validation unchanged at **100/204 correct, 0 wrong definite, 78
  uncertain, 26 refusals**; ProofWriter dev slice open **181/199** (18
  NAF-dependent), closed **199/199**, 0 refused, 199 replayed.

## V6 — Field-native core and learned laws

- `[x]` **V6.0 — Finish field-native views.** Add `rheo-reason::field_views`:
  `Spec`/`Effect` cells share the formula effect layout, `CoreIR` lowers
  recursively, `Complex` facts carry tier/spans/intervals, `ProofGraph` lowers
  facts/rules to cells and enfoldments, and `Outcome` absorbs its field into
  one aggregate movement (`Field::absorb`). Add
  `rheo-host::field_view` projecting `OutcomeRecord` and the append-only
  `LearningLedger` (events, payloads, outcomes) into the same cell carrier.
  Falsifiers:
  `field_views::tests::aggregate_field_covers_spec_core_complex_proof_and_outcome`
  (one field contains spec/core/complex/proof/enfoldment cells, witness
  verifies, replay equals field, retraction changes digest and replays);
  `field_view::tests::outcome_and_learning_ledger_project_into_one_replayable_field`;
  `rheo-reason --lib` **963**, `rheo-host --lib` **317** (14 ignored).

- `[x]` **V6.1 — Real proof traces.** Extend `Budget` with a bounded tableau
  trace (512 steps + `tableau:truncated` marker): literal admissions,
  clause/disjunction branches, universal instances, existential witnesses,
  conflicts, premise/query satisfiability summaries, and the final decision.
  Each trace step is admitted as a field enfoldment cell and sealed into
  `Outcome::proof_witness`; `Witness::from_field` now honors retractions.
  The tableau stays a search strategy over the same field witness, not a
  second proof store. Falsifier:
  `first_order::tests::tableau_decisions_emit_replayable_literal_branch_and_conflict_steps`
  (literal/conflict/clause/premises/decision and branch steps observed;
  retracting a trace cell invalidates `replay_witness`); ProofWriter dev
  **181/199** open, **199/199** closed, 199 replayed; FOLIO `0 wrong definite`.

- `[x]` **V6.2 — Learned enfoldments.** Add `LearnedRewrite` data cells in
  `local_frame`, `Field::propose_law` (a proposal is admitted only when a real
  parser/outcome projection digest changes; unchanged is advisory and does not
  mutate the field), `Field::retract_law` (named falsification), and
  `LearnedRewrite::from_field`/`evaluate_document_with_field` so rewrites are
  proposed data, not core vocabulary. Falsifier:
  `first_order::tests::learned_rewrite_is_admitted_only_when_causal_and_retracts_on_falsification`
  (unmatched base uncertain -> admitted rewrite yields TRUE -> unused proposal
  advisory/unchanged -> retraction restores uncertain; no benchmark token in
  core); `field::tests::proposal_is_admitted_only_when_a_real_projection_changes_and_retracts`.

- `[x]` **V6.3 — Refusal-partition-driven reasoning law.** Current FOLIO
  refusal partition before change: empty predicate 6, alternative readings 8,
  embedded clause 5, no subject/verb 4, tableau bound 2, object relative 1.
  Implement one general law: `A or, if not, then B` parses as
  `A ∨ (¬A → B)` (`RuleId::ConditionalDisjunction`), preserving both readings
  and admitting the law as a field enfoldment. Falsifier:
  `first_order::tests::conditional_disjunction_or_if_not_then_composes`;
  measured FOLIO **101/204 correct, 0 wrong definite, 81 uncertain, 22
  refusals** (refusals 26 -> 22; row 130 refused -> uncertain gold correct;
  rows 128/129/131 refused -> uncertain, no wrong definite; no other row
  changed); ProofWriter unchanged.

- `[x]` **V6.4 — Full corpus gates.** Add `rheo-reason::justlogic` CSV adapter
  and `rheo-justlogic` binary (RFC4180 quotes, JSON/Python premise lists,
  measurement-only gold labels, per-depth counts, named refusals). Full local
  JustLogic validation measured: **866/1050 correct, 3 wrong definite, 25 wrong
  uncertain, 156 refused** (all refusals named by row/depth/reason). Keep
  ProofWriter dev **181/199** open (18 NAF), **199/199** closed, random500
  **457/500** open (43 NAF), **500/500** closed, 0 refused/500 replayed; FOLIO
  full validation **101/204 correct, 0 wrong definite**; self-dogfood **6**
  including own prose field core. Falsifiers:
  `justlogic::tests::parses_quoted_csv_and_measurement_only_uses_gold_after_answer`;
  `self_dogfood_field_core_covers_own_prose_spec_and_cross_projection`;
  `cargo clippy -p rheo-reason -p rheo-host -p rheo-cli --all-targets -- -D warnings`
  clean. Plan decision: `docs/decisions/0228-field-views-and-learned-laws.md`.

## V7 — Propositional structural boundaries

- `[x]` **V7.0 — Propositional boundary grammar.** Fix three general boundary
  laws in the pure propositional reader: (1) a possessive/contraction
  apostrophe after a word no longer opens a quote and contractions inside
  quotes no longer close it, exposing conditional markers after
  `dinosaurs' diet`; (2) `whenever it is true that`/`so long as` comma-framed
  conditionals prefer a cut whose consequent opens with a quote/truth/claim
  frame before falling back to unique valid cuts; (3) correlative
  `either ... or` pairs the outer `either` with the first `or` not consumed by
  a nested `either ... or`, then falls back to the existing unique/refusal
  search. No benchmark vocabulary or gold lookup enters the parser.
  - **Evidence.** New propositional tests
    `possessive_apostrophe_does_not_hide_conditional_marker`,
    `comma_conditional_prefers_quoted_consequent_over_condition_lists`, and
    `correlative_either_matches_outer_or_across_nested_either` pass;
    `propositional` **15 passed**. Full local JustLogic validation
    **944/1050 correct (was 866), 4 wrong definite, 42 wrong uncertain, 60
    refusals (was 156)**; the four wrong-definite rows (138, 1254, 1747, 1326)
    are all gold-`Uncertain` rows whose question repeats the derived
    conclusion proposition verbatim (generator artifact), not soundness
    regressions. Remaining refusals: 56 unparsed nested connective, 2
    ambiguous disjunction, 1 empty proposition, 1 missing `or` boundary.
    FOLIO unchanged **101/204 correct, 0 wrong definite, 81 uncertain, 22
    refusals**. Decision:
    `docs/decisions/0229-propositional-boundary-grammar.md`.

- `[x]` **V7.1 — Nested quoted claim boundary.** Fix `strip_quoted_claim` to
  strip the matching positive/negative suffix first and then take the content
  between the outer quote pair, so nested same-quote claims (`'if ..., then the
  statement '...' can be considered false' is true`) no longer collide with an
  inner quote. Falsifier:
  `propositional::tests::nested_quoted_claim_consequent_parses_without_quote_collision`;
  `propositional` **16 passed**. Full local JustLogic validation
  **1011/1050 correct** (was 944), **4 wrong definite** (same four
  same-proposition generator artifacts), **14 wrong uncertain** (was 42), **21
  refused** (was 60); remaining refusals: 17 unparsed nested connective, 2
  ambiguous disjunction, 1 empty proposition, 1 missing `or` boundary. FOLIO
  unchanged **101/204 correct, 0 wrong definite, 81 uncertain, 22 refusals**.

- `[x]` **V7.2 — Content `then` and internal periods.** Allow `then` as
  content only when no conditional `if` is left and its predecessor is a
  be/aux/modal/conjunction; otherwise keep refusing leftover conditional
  markers. Fix sentence splitting so `.` followed by lowercase text or
  punctuation (`,`, `.`, `:`, `;`) is internal, and trim repeated trailing
  punctuation/space in `cleaned`. Falsifiers:
  `propositional::tests::content_adverb_then_is_not_a_conditional_leftover`,
  `propositional::tests::sentence_boundaries_keep_internal_periods_before_lowercase_or_punctuation`;
  `propositional` **18 passed**. Full local JustLogic validation
  **1023/1050 correct** (was 1011), **4 wrong definite** (same four
  same-proposition artifacts), **15 wrong uncertain**, **8 refused** (was 21);
  remaining refusals: 6 unparsed nested connective, 2 ambiguous disjunction.
  FOLIO unchanged **101/204 correct, 0 wrong definite, 81 uncertain, 22
  refusals**.

- `[x]` **V7.3 — Whole-argument glossary disambiguation.** Parse propositional
  sentences with one argument-local clause glossary (other premises plus the
  query, excluding the current sentence). When multiple disjunction boundaries
  parse, prefer the unique candidate maximizing the number of sides attested
  as substrings in the glossary; if no candidate is attested or the top is
  tied, fall back to the existing structural/unique/refusal law. This applies
  the whole-argument-before-parts principle to the propositional reader and
  preserves named refusal for unresolved ambiguity. Falsifier:
  `propositional::tests::whole_argument_glossary_resolves_ambiguous_disjunction`;
  `propositional` **19 passed**. Full local JustLogic validation
  **1037/1050 correct** (was 1023), **4 wrong definite** (same four
  same-proposition artifacts), **2 wrong uncertain** (was 15), **7 refused**
  (was 8); remaining refusals: 6 unparsed nested connective, 1 ambiguous
  disjunction. FOLIO unchanged **101/204 correct, 0 wrong definite, 81
  uncertain, 22 refusals**.

## V8 — Shared argument context and learned laws across surfaces

- `[x]` **V8.0 — Shared `ArgumentLexicon` across logic readers.** Add
  `rheo-reason::argument::ArgumentLexicon` with normalized clause containment,
  argument-scoped exclusion (`without`), field-projection digest, and
  `from_document`. Route the propositional reader through it (preserving V7.3
  whole-argument glossary disambiguation) and give the first-order reader the
  same argument lexicon for top-level `either ... or` boundary selection
  (`Parser::select_either_boundary`), with fallback to the first `or` when no
  boundary is uniquely attested. Falsifiers:
  `argument::tests::argument_lexicon_normalizes_contains_excludes_and_projects_to_field`,
  `propositional` tests (19 passed), and
  `first_order::tests::argument_lexicon_selects_attested_top_level_either_boundary`
  (attested boundary beats first; empty lexicon keeps first).

- `[x]` **V8.1 — Learned enfoldments across prose and codegen specs.** Add
  `LearnedRewrite::apply_to_text` and `apply_learned_rewrites` (whole-phrase,
  word-boundary replacement from admitted field laws),
  `field_views::project_prose_with_learned`, and
  `rheo-code::feature_spec::{parse_document_with_learned, parse_prompt_with_learned}`.
  A proposal is admitted only when the real `Spec` or `FeatureSpec` projection
  changes; unused rules are advisory; `retract_law` restores the base refusal
  or missing status. Falsifiers:
  `field_views::tests::learned_rewrite_projects_unparsed_prose_to_spec_and_retracts`
  and
  `feature_spec::tests::learned_label_rewrite_changes_feature_spec_and_generation_retracts`
  (learned label yields a `Defined` feature whose `generate_feature` is ready;
  unused label advisory; retraction restores `Missing`).

- `[x]` **V8.2 — Cross-surface north-star fixture.** Add
  `rheo-cli --test field_laws` exercising one shared lexicon/law field across:
  document-question glossary disjunction (`propositional::evaluate_document`),
  prose mechanism → `Spec` (`project_prose_with_learned`), and feature document
  → `FeatureSpec` → `generate_feature` ready program, then retracting both laws
  restores the prose refusal and missing feature. Falsifier:
  `cargo test -p rheo-cli --test field_laws`. Gates preserved: JustLogic
  **1037/1050 correct, 4 wrong definite (same generator artifacts), 2 wrong
  uncertain, 7 refused**; FOLIO **101/204 correct, 0 wrong definite, 81
  uncertain, 22 refusals**; ProofWriter dev **181/199** open, **199/199**
  closed, 199 replayed; `rheo-reason`, `rheo-code`, `rheo-cli` clippy clean.

- `[x]` **V8.3 — Quality polish: no library side effect on missing-path refusal.**
  Guard the early propositional truth-query probe in `ask_command` so it only
  parses options when an argument actually contains a truth-value query. A
  missing explicit path (`explain missing.rs`, `audit missing.py`) now refuses
  by name without first resolving/printing an implicit library book. Resolves
  the long-standing MCP test failure
  `missing_explicit_code_paths_refuse_instead_of_reading_the_library`.
  Falsifier: `cargo test -p rheo-cli --test mcp` **34 passed**; clippy
  `-D warnings` clean.

- `[x]` **V8.4 — Quality polish: generated Pac-Man fixture assertion.** Update
  the stale test count in
  `generate_write_applies_through_the_gate_and_then_reports_no_changes` from
  11 to the current 7 tests and assert the generated `mod contract` and
  `mod learned_law_replay` modules, matching the generator's current template
  and oracle. Resolves the last known red CLI test.
  Falsifier: `cargo test -p rheo-cli --test generate` **9 passed**; clippy
  `-D warnings` clean.

- `[x]` **V8.5 — Propositional quote scanning and glossary coverage.** Share
  one apostrophe predicate across `sentences` and `positions_outside_quotes`
  so a spaced possessive inside a quoted clause (`children 's`) neither opens
  nor closes a quote. Score disjunction candidates by
  `(attested_sides, attested_clause_chars)` so a one-word substring match
  cannot tie a fully attested disjunct; unresolved ties still refuse.
  Falsifiers:
  `propositional::tests::{spaced_possessive_inside_quotes_preserves_outer_frame_boundary,glossary_prefers_longer_attested_clause_over_short_fragment}`;
  `propositional` **21 passed**, `rheo-reason --lib` **975 passed**; clippy
  `-D warnings` clean. JustLogic **1040/1050** (was 1037), 4 wrong definite
  (same generator artifacts), 1 wrong uncertain, 5 refused; FOLIO **101/204,
  0 wrong definite, 81 uncertain, 22 refused**. Decision:
  `docs/decisions/0231-propositional-quote-and-glossary.md`.

## V9 — One movement, no second stores

- `[x]` **V9.0 — Field authority and round-trip views.** `Field::retract_cascade`
  and `retract_law` retract dependents through support premises;
  `FieldProjection` round-trips `Spec`, `CoreIR`, `Complex`, `ProofGraph`,
  `FeatureSpec`, `Obligations`, `Closure`, `DiscourseGraph`, `FieldReport`,
  `MovementField`, and `AnswerEnvelope`. `MovementField` is a field projection
  whose feedback movement is a cascade; `record_movement_feedback` and failed
  outcome feedback no longer synchronize holon projections. Falsifiers:
  `field::tests::cascade_retraction_removes_dependents_and_replays`,
  `field_views::tests::{spec_round_trips_through_field_and_refuses_after_cascade_retraction,core_round_trips_all_eight_primitives_with_spans_and_law_metadata,complex_round_trips_facts_support_intervals_and_polarity,proof_graph_round_trips_nodes_supports_intervals_and_roots}`,
  `holomovement::tests::movement_field_round_trips_through_one_field_and_feedback_uses_cascade`,
  `feature_spec::tests::feature_spec_round_trips_through_field_and_refuses_after_retraction`,
  `obligations::tests::obligations_round_trip_through_field_and_capability_forms_join_by_order`,
  `envelope::tests::answer_envelope_round_trips_through_field_and_refuses_after_retraction`.
  Boundary: `ProgramPlan`, `TestPlan`, and `CrossLedger` remain forward generated
  projections pinned by digest/activity receipts; they are not second mutable
  stores.

- `[x]` **V9.1 — Prose closure and discourse field movement.** `chain::close_with_field`
  records every closure fact, proof spans, tier, and premise link in one `Field`
  movement; `Closure` round-trips from the field and a retracted premise
  cascades through dependent proofs. `DiscourseGraph` and `FieldReport`
  round-trip through the same field. Falsifiers:
  `chain::closure_tests::closure_round_trips_through_field_and_premise_retraction_cascades`,
  `discourse::tests::discourse_graph_round_trips_through_field_and_refuses_after_retraction`,
  `rheo_read::field::tests::document_field_round_trips_through_the_shared_field_and_refuses_retraction`;
  `rheo-read` lib **297 passed**.

- `[x]` **V9.2 — Whole-context candidate reading.** Add
  `rheo_reason::reading::{CandidateCut, ReadingResolution, resolve_candidates}`
  and `ArgumentLexicon::from_field`: candidate cuts carry required attested
  clauses and spans; resolution scores `(attested_sides, attested_chars)`,
  normalizes candidate order, chooses a unique reading key, and retains a named
  frontier/refusal on ties or no attestation. Falsifiers:
  `reading::tests::{attested_whole_context_chooses_one_candidate_and_is_order_invariant,unresolved_or_tied_candidates_are_a_named_frontier_not_a_guess,same_key_candidates_are_one_reading_and_empty_is_refused}`;
  logic gates preserve `0 wrong definite` (JustLogic **1040/1050**).

- `[x]` **V9.3 — Codegen obligation and capability-form projection.** `FeatureSpec`
  and `Obligations` round-trip through `Field`; `Backend::capability_form`
  lowers each backend to a `FormSpec` of typed capability effects;
  `Obligations::demand_form` lowers obligations; `check_backend` joins demand
  and backend through `order::highest` and refuses unsatisfied capabilities by
  name. Falsifiers:
  `obligations::tests::{obligations_round_trip_through_field_and_capability_forms_join_by_order,declared_surface_storage_commands_and_presentation_gaps_are_named}`,
  `feature_spec::tests::feature_spec_round_trips_through_field_and_refuses_after_retraction`,
  `rheo-cli --test v9_field`; `rheo-code` lib **146 passed**.

- `[x]` **V9.4 — Strategy/oracle orders and one answer envelope.** Extend
  `InsightKind` with `Strategy` and `Oracle`, add `MovementField::insert_strategy`,
  and let organizing kinds constrain lower forms while verified lower feedback
  retracts them transitively. Add `AnswerEnvelope` as one checked projection
  (`status`, claim, support, witness, scope/falsifier, active forms, missing,
  refusal) with `from_reading`, `from_propositional`, `from_first_order`, and
  field round-trip. Falsifiers:
  `holomovement::tests::strategy_and_oracle_forms_constrain_lower_forms_and_retract_with_them`,
  `envelope::tests::{answer_envelope_round_trips_through_field_and_refuses_after_retraction,reader_outcomes_and_reading_resolutions_share_one_envelope}`.

- `[x]` **V9.5 — V9 cross-surface gate.** `rheo-cli --test v9_field` exercises
  one movement across whole-context reading, envelope round-trip, prose closure
  with witness/cascade, feature/obligation field views, capability-form order
  join, generation readiness, strategy/oracle feedback retraction, and exact
  replay. Gates: `rheo-reason --lib` **987 passed**, `rheo-read --lib` **297
  passed**, `rheo-code --lib` **146 passed**, `rheo-host --lib` **317 passed**,
  `rheo-cli --test mcp` **34 passed**, JustLogic **1040/1050 (4 same generator
  wrong-definite, 1 wrong-uncertain, 5 refused)**, FOLIO **101/204 (0 wrong
  definite, 81 uncertain, 22 refused)**, ProofWriter dev **181/199 open
  (18 NAF), 199/199 closed, 199 replayed**; clippy `-D warnings` clean.
  Decision: `docs/decisions/0232-v9-one-movement.md`.


## V10 — The active learning loop

- `[x]` **V10.0 — Learning ledger as a round-tripping field projection.**
  `FieldProjection for LearningLedger` projects metadata (`semantics`, `root`,
  `ledger_id`), the parent-linked event/payload chain, and outcome cells into
  one `Field`; `from_field` reconstructs the exact event order, parent chain,
  `ledger_id`, and verifies the ledger, refusing a missing/retracted event.
  Falsifier:
  `rheo_host::field_view::tests::learning_ledger_round_trips_through_one_field_and_refuses_after_event_retraction`;
  `rheo-host --lib` **318 passed**.

- `[x]` **V10.1 — Causal codegen outcome targets.** `GeneratedProgram::causal_targets`
  selects causal learned forms from `ActiveInformationGraph` premises plus
  applied `order_contract` connectors, excluding advisory and unrelated builtin
  forms; `Generation::revision_targets` unions causal targets and connectors.
  Failed/restored `generate` and build outcomes attach those targets as
  `revision_targets` in the model ledger, emitting `Feedback` and retracting
  target dependents through the same movement. Falsifiers:
  `assemble::retry_tests::causal_targets_select_causal_learned_forms_and_order_connectors_only`,
  `generator::tests::revision_targets_union_causal_forms_and_order_connectors`,
  `rheo-cli --test v10_learning::v10_causal_failure_retracts_form_and_ledger_round_trips_through_field`;
  `rheo-cli --test outcome_loop` **2 passed**.

- `[x]` **V10.2 — Bounded adaptive re-enfold retry.** `build_into` now records
  each failed test report as a restored outcome with causal revision targets,
  reassembles from the recompiled learned context, writes only differing files,
  and continues within the bounded iteration cap. An unchanged program is not a
  retry: it stops with a named refusal naming the retracted causal targets and
  missing realization; blind template re-emission is removed. Falsifiers:
  `code_prompts::loser_tests::unchanged_program_files_are_not_a_retry_and_changed_files_are_diffed`;
  `rheo-cli --test build` **13 passed** (1 ignored); `rheo-cli --test generate`
  **9 passed**.

- `[x]` **V10.3 — V10 cross-surface gate.** `rheo-cli --test v10_learning`
  exercises ledger field round-trip, causal failure feedback, form retraction,
  unrelated-form survival, recompiled snapshot, and restored baseline. Gates:
  JustLogic **1040/1050** (4 same generator wrong-definite, 1 wrong-uncertain,
  5 refused), FOLIO **101/204 (0 wrong definite, 81 uncertain, 22 refused)**,
  ProofWriter dev **181/199 open (18 NAF), 199/199 closed, 199 replayed**;
  `rheo-host` **318**, `rheo-code` **148**, `rheo-cli` build/generate/outcome/V9/V10
  green; clippy `-D warnings` clean. Decision:
  `docs/decisions/0233-v10-active-learning-loop.md`.


## V10.10 — Field-native realization lattice

- `[x]` **10.10.0 — Realization forms and order selection.** Add
  `rheo-code::realization`: each backend is a `RealizationSpec` carrying its
  capability `FormSpec` and a thin unfold adapter; `generator.rs` no longer
  branches on `match backend`. `select_realization` requires an active form,
  checks the obligation demand/backend capability join through the shared
  order law, and uses the preferred backend only when it is admissible.
  Falsifier:
  `realization::tests::capability_forms_select_preferred_and_retract_to_an_alternative`;
  `generator::tests::*` **21 passed**.

- `[x]` **10.10.1 — Plan/test field projection.** `FieldProjection for TestPlan`
  round-trips the typed test plan through one field cell using the existing
  canonical JSON/readback format; retracting the plan cell refuses the view.
  `realization_field` projects every active realization as a main cell with
  capability cells premised on it. Falsifiers:
  `test_plan::tests::test_plan_round_trips_through_field_and_refuses_after_retraction`,
  `realization::tests::exhausted_realizations_refuse_by_name_and_keep_the_projection_consistent`.

- `[x]` **10.10.2 — Retract and rejoin alternatives.** `retract_realization`
  removes a realization through a field cascade;
  `generate_feature_with_field(feature, learned, blocked, field)` selects the
  next admissible capability form, produces a distinct generation, or refuses
  by name listing every retracted/exhausted realization when none remains.
  Falsifier:
  `rheo-cli --test v1010_realization`
  (`v1010_realization_lattice_selects_retracts_and_rejoins`).

- `[x]` **10.10.3 — User-facing gate and regression evidence.**
  `v1010_generate_cli_uses_the_realization_lattice_for_a_feature` drives the
  real `rheo generate` CLI through the lattice; `generate` **9 passed**,
  `build` **13 passed** (1 ignored), `v10_learning` **1 passed**, `v9_field`
  **1 passed**; `rheo-code --lib` **151 passed**; clippy `-D warnings` clean.
  Decision: `docs/decisions/0234-realization-lattice.md`.


## V11 — Live feedback, whole-context readers, and abductive probes

- `[x]` **V11.0 — Fix/repair and real compiler/test outcomes feed the loop.**
  `fix` records one candidate-level outcome per attempt in the shared ledger:
  failed candidates are `restored` with `source/action` steps and the red
  digest, planner search returns every real compiler/test `Attempt` in order,
  success is `verified` with the repair ledger and plan digest, and no attested
  repair is `unknown`; `ChangePlan` no longer duplicates fix outcomes.
  `agent::verify_and_repair` records its compiler-fix rounds. `build_into`
  records a real `cargo test`/node or demo failure as a `restored` outcome with
  causal targets and performs the same bounded, changed-files re-enfold retry
  (unchanged program refuses by name). Falsifiers:
  `rheo_repair::planner::tests::search_returns_each_real_candidate_outcome_in_order`;
  `rheo-cli --test outcome_loop::a_fix_records_compiler_red_green_outcomes_in_the_same_ledger`,
  `a_build_records_a_real_test_failure_as_a_restored_outcome`;
  `rheo-cli --test outcome_loop` **4 passed**, `movement` **6 passed**,
  `build` **13 passed** (1 ignored), `generate` **9 passed**.

- `[x]` **V11.1 — Whole-context candidate reading in the live readers.**
  `resolve_candidates_with_lexicon` shares the field-backed whole-argument
  resolver with the two live readers: propositional disjunction boundaries and
  first-order top-level `either` boundaries no longer carry private attestation
  scoring. Candidate order is normalized, unique attested coverage wins, and a
  tie/unattested set stays a named frontier rather than a guess. Falsifiers:
  `rheo_reason::propositional::tests::whole_argument_glossary_resolves_ambiguous_disjunction`,
  `glossary_prefers_longer_attested_clause_over_short_fragment`,
  `rheo_reason::first_order::tests::argument_lexicon_selects_attested_top_level_either_boundary`;
  `rheo-reason --lib` **987 passed**; JustLogic **1040/1050** (4 same
  generator wrong-definite, 1 wrong-uncertain, 5 refused), ProofWriter dev
  **181/199 open (18 NAF), 199/199 closed, 199 replayed**.

- `[x]` **V11.2 — Abductive probes from Unknown gaps into the field.**
  `rheo_reason::abduction` adds `AbductiveProbe`/`AbductiveProbes`: typed
  `lookup`/`probe`/`question` distinctions derived from Datalog
  `Knowledge::abduce_probe_into_field`, first-order `MissingLink`s, and
  propositional `Uncertain`. Probes are non-contact `Hypothetical` cells
  (`abduction/query` and `abduction/probe/<id>/...`), round-trip through
  `FieldProjection`, refuse retraction/upgrade, never enter the proof as facts,
  and surface in `rheo ask` JSON (`rows[].abductive_probes`) and text
  (`probe: ... hypothetical`). Falsifiers:
  `rheo_reason::abduce_unknown::an_unknown_query_probe_projects_into_the_field_without_promotion`,
  `unknown_reader_outcomes_carry_hypothetical_field_probes`;
  `rheo-cli --test ask::truth_query_unknown_gaps_expose_hypothetical_abductive_probes`;
  `rheo-reason --test abduce_unknown` **7 passed**, `rheo-cli --test ask`
  **54 passed**; `rheo-host --lib` **318 passed**, `rheo-code --lib` **151
  passed**, `rheo-repair --lib` **6 passed**, `v9_field`/`v10_learning`/
  `v1010_realization` **1/1/2 passed**; clippy `-D warnings` clean for
  `rheo-reason`, `rheo-repair`, `rheo-cli`. Decision:
  `docs/decisions/0235-live-feedback-reading-and-probes.md`.

- `[x]` **V11.3 — User-testing fixes across MCP, service, and codegen.**
  MCP `ask` now enforces its read-only contract: build/write/repair/construct/
  overwrite prompts refuse with `reason_code: read_only_tool` before any CLI
  route runs; tool listings publish truthful `annotations.readOnlyHint`
  (`change`/`optimize`/`generate_code`/`edit` false; `ask`/`read` true).
  Service chat answers attached-document truth queries through the same
  propositional/first-order engine and V11 probes, answers attached
  consistency questions through the reader, keeps attachment names in
  consistency/simplify citations, strips `and apply the change` from codegen
  apply prompts, and canonicalizes relative `RHEO_BIN`/`RHEO_READ_BIN` paths.
  Rust `update function ... to returns the sum of values plus one` refuses as
  an unmodeled trailing modifier instead of silently dropping `plus one`.
  Falsifiers:
  `rheo-cli --test mcp::read_only_ask_refuses_build_and_publishes_tool_annotations`;
  `rheo-serve --lib tests::attached_truth_queries_use_the_engine_and_carry_hypothetical_probes`,
  `tests::write_suffix_strips_the_apply_phrase_without_touching_the_mechanism`;
  `rheo-rust --lib spec_rust::quantifier_test::an_unmodeled_reduction_modifier_is_refused_not_dropped`;
  `rheo-cli --test mcp` **35 passed**, `rheo-serve --lib` **57 passed**,
  `rheo-rust --lib` **161 passed** (1 ignored); clippy `-D warnings` clean for
  `rheo-cli`, `rheo-serve`, `rheo-rust`. User tests: MCP read/grep/ask/review/
  change/undo/move/generate_code and service chat/MCP/Rust codegen experiments
  in `tmpagents/` (word-count CLI, pacman, tic-tac-toe, add-function,
  modify-function red/green). Decision:
  `docs/decisions/0236-mcp-service-usertesting.md`.

- `[x]` **V11.4 — MCP direct-tool friction fixes.** `change` is documented as
  the one write tool (`edit` is its immediate-apply alias). MCP
  `structuredContent` carries native gate fields plus one canonical `report`
  and no duplicated top-level report fields or text `body`; preview tips no
  longer promise unreturned `expect_hashes`. Rust previews render full
  function items (visibility, doc, attrs) for every changed function and
  `diff_summary` counts the real whole-file change including tests. Detached
  staging worktrees live under `.git/rheo-worktrees` (sibling fallback only
  when a manifest has an escaping relative path dependency), so the target
  workspace keeps staging inside it. Explicit `suite` timeout is 180s per
  red-before/after run (`RHEO_MCP_SUITE_TIMEOUT_MS` overrides; derived suite
  uncapped), and docs say two witness runs happen. Compile-only red-before
  chooses the accepted reason first and emits `report.warnings`/`tips` code
  `red_compile`; self-attested docs emit `self_attested_doc`. Falsifiers:
  `rheo-cli --test mcp` **36 passed**
  (`a_mcp_preview_diff_shows_visibility_and_counts_the_whole_file_change`),
  `content_gate` **26**, `operations` **3**, `structured_write` **7**,
  `diff_receipt` **7**, `diff_write` **26**, `rheo-serve --lib` **57**,
  `rheo-host --lib write_report` **7**; clippy `-D warnings` clean for
  `rheo-reason`, `rheo-host`, `rheo-cli`. OpenCode `rheo` MCP configured
  `"codemode": false` and restarted; direct-tool subagent retest
  (`tmpagents/subagent-mcp-direct-test`) saw all tools top-level as `rheo_*`
  with no `execute`, preview diff showed `+pub fn product` and its doc,
  `diff_summary` 13/0 matched `git diff --numstat`, no `body`/top-level report
  duplication, staging cwd under `.git/rheo-worktrees` with no leftover
  worktree, no `expect_hashes` in preview text/tips, and `red_compile` in
  `report.warnings`/`tips`; product+test wrote and `cargo test` passed.
  Residual: OpenCode double-prefixes `rheo-help` as `rheo_rheo-help`; direct
  rendering shows text only; `Returns the product of values.` vs
  `values.iter().product()` reports `check_finding`.

- `[x]` **V11.5 — Compact direct-tool MCP surface and residual polish.**
  Advertised MCP tools are now 11 prefix-neutral names: `help`, `read`,
  `grep`, `ask`, `review`, `change`, `optimize`, `generate_code`, `gate`,
  `undo`, `inspect_media`. `change` schema is file edits/patches only;
  `edit`, `summarize`, `move`, `verify`, and raw `rheo-help` stay callable
  compatibility aliases but are unlisted. `gate` verifies a persisted receipt
  via `receipt` while `plan` keeps the applied-plan witness check. Tool
  descriptions are short, preview text says `not applied`, and MCP text now
  carries a compact `--- rheo report ---` block (`oracle` command/cwd/staging,
  `diff`, `warnings`, `next`) because direct clients may render text only.
  `code_prose` reads direct `.iter().sum()`/`.iter().product()` chains, so
  `/// Returns the product of values.` proves against
  `values.iter().product()`. `surface_parity` ignores local stale
  `learning-ledger.rheom` when building its fixture and strips the contextual
  MCP footer when comparing answer text, making the parity gate green.
  Falsifiers: `rheo-cli --test mcp` **36**, `operations` **3**,
  `content_gate` **26**, `change_plan` **2**, `gate` **3**,
  `surface_parity` **1**, `rheo-rust --lib` **162 passed** (1 ignored),
  `operations::tests` **10**, `mcp::tests` **1**; clippy `-D warnings` clean
  for `rheo-cli`, `rheo-host`, `rheo-rust`; MCP/service restarted with the
  new surface.


- `[x]` **V11.6 — Insight/tip uniformity and signal polish.** Shared
  `write_report::append_uniform_report`/`render_value_text` now drives the
  `--- rheo report ---` and `--- rheo write tips ---` blocks in MCP text, CLI
  human write output, OpenAI chat text, and the service `/mcp` write result.
  Generic MCP footer tips are removed; `next` uses advertised `gate` receipts,
  skips `review` for proved bodies, drops redundant suite actions, and rewrite
  follow-up hints apply through `optimize` with an advertised
  `expect_hashes` guard. Loop-sum/product docs prove via
  `loop_reduction_shape`; oracle verdict order names proposed-content failures
  before weak-oracle; new-symbol compile-red wording is accurate;
  `generate_code` text is the readable report and skips generation when a
  feature row already has a concrete reason; unknown `ask` no longer leaks the
  discovery stderr note. `read` text carries a usable `expect_hashes` map,
  surfaces broken Markdown links, drops hidden `summarize`, and fixes
  body-count grammar; `grep` classifies definition/test/reference/doc, shows
  contract summaries, and caps next reads at three. Optimize/check/gate/undo
  text is tool-native, and `check` refused contracts print doc/body detail
  plus a next step. Falsifiers: `rheo-reason --lib`
  `a_loop_reduction_doc_proves_the_accumulating_loop`, `rheo-host --lib`
  insight tests, `rheo-cli --test mcp/operations/content_gate/optimize/check_named/change_plan/gate/surface_parity`,
  `rheo-serve --lib` 57 and native write test; clippy `-D warnings` clean for `rheo-cli`, `rheo-host`, `rheo-rust`, `rheo-reason`, `rheo-serve`. MCP/service restarted after each of the five slices.

- `[x]` **V11.7 — Adoption, optional red-before, and MCP/service speed.** MCP
  `change` defaults to `red_before:"optional"` (CLI `heal` stays strict unless
  `--red-before optional`): a green suite writes with a labelled `weak_oracle`
  warning and `red_before:not-failed` instead of forcing a new test;
  `red_before:"required"` keeps the red witness refusal. MCP instructions, tool
  descriptions, help, README, and the global agent rule tell agents to use
  `rheo_read`/`rheo_grep`/`rheo_change` instead of Bash/Python heredocs/sed,
  and to call `change` once with `write:true` for intended edits. Hot paths:
  read/grep skip the whole-workspace snapshot scan; edit preview runs once
  (JSON rendered to text), skips the repeated model-snapshot pin, batches the
  BM25 scorer and caches parsed passages/WordNet ask maps, and compares words
  without allocations. Measured fixture grep/read ~36/27ms, repo grep/read
  ~0.12/0.3s, repo README preview 11s → ~2.5s; OpenAI attached prose/code
  questions now use the readers, uploads dedupe identical bytes, service write
  previews show uniform report/tips with a real root, and image/video
  comparison prompts plus multiple media paths refuse with one-item guidance.
  Also fixed contradiction phrasing after whole-document cue stripping,
  document-topic theft by prior imperatives, Markdown heading feature parsing,
  presence-contract violations, test-function grep roles, and prose report
  links. Falsifiers: `rheo-cli --test mcp` **38**, `operations` **3**,
  `content_gate` **27**, `check_named` **6**, `image` comparison test,
  `rheo-serve --lib` **57**, attached prose/code tests, `rheo-library` bm25
  batch parity, `rheo-host` write_report/insight, `rheo-read` consistency,
  `rheo-code` feature_spec/realization; clippy `-D warnings` clean for
  `rheo-cli`, `rheo-host`, `rheo-rust`, `rheo-reason`, `rheo-serve`,
  `rheo-read`, `rheo-code`, `rheo-library`, and `plugin-lsp`. MCP/service
  restarted.

- `[x]` **V11.8 — Multi-edit transactions, shell gate, and dirty-target
  snapshots.** MCP `change` accepts `edits:[{path, old_string, new_string,
  replace_all} | {path, content, create}]`, materializes one multi-file patch
  from the current working files, and routes it through one `heal --diff`
  preview/gate/backup/receipt; overlapping edits to one file apply
  sequentially, a bad edit refuses before any write, and new files are created
  from an absent path plus `content` (or guarded with `create:true`; an
  existing file refuses). `.sh`/`.bash` files get a syntax-only `bash -n` gate
  in both whole-file `heal --content` and diff writes, with `red: none
  (syntax)` receipts. Dirty-tree handling auto-snapshots the edited target
  itself when that target differs from HEAD, passes snapshots into the diff
  receipt/worktree, and allows new files without a snapshot while unrelated
  dirty files remain explicitly opt-in via `snapshot_files`. Help, README, MCP
  tool schema, and the global agent rule document the new shapes. Falsifiers:
  `rheo-cli --test mcp` **43** (multi-edit preview/write creating code + test +
  shell, bad-edit refusal with no partial writes, dirty-target auto-snapshot,
  bad shell syntax refusal, create guard), `content_gate` **30** (shell
  syntax gate, dirty target auto-snapshot, new test file on a dirty tree),
  `diff_write` **26**, `operations` **3**, `ask` **54**, `check_named` **6**,
  `image` **17**, `surface_parity` **1**, `rheo-cli --bin rheo` operations and
  content_gate unit tests; clippy `-D warnings` clean for `rheo-cli`,
  `rheo-host`, and `rheo-serve`. MCP/service restarted.

- `[x]` **V11.9 — Bounded local state: worktree and `.rheo` GC.** `rheo gc
  [--root DIR] [--keep N] [--max-age-days N] [--dry-run] [--json]` removes
  stale staging worktrees whose PID is dead or older than 24h, dead-owner temp
  files under `/tmp` (`rheo-content-*`, `rheo-mcp-*`, `rheo-gate-*`,
  `rheo-serve-write-*`), and old `.rheo` state: undo backups keep the latest
  `keep` (default 5) per session, proposal/heal files keep the latest `keep`,
  and plan receipts keep the latest `keep` plus the parent-plan hash closure
  so `receipt --verify` keeps working. `Worktree::new` sweeps stale worktrees
  opportunistically, MCP startup runs full GC, and writes auto-prune
  undo/proposal/heal backups through `write_heal_receipt`/plan apply. Falsifiers:
  `gc::tests` **5** (undo retention/freed bytes, parent-chain closure with
  orphan prune, live vs dead worktrees, dry-run no-delete, live vs dead temp
  owners); `content_gate` **30**, `mcp` **43**, `operations` **3**,
  `diff_write` **26** re-run; clippy `-D warnings` clean for `rheo-cli`.
  Measured on this repo: `.rheo` 2.8 GB / 54,218 files before GC; after `rheo
  gc` 1.9 MB / 42 files (2 stale sibling worktrees removed).

- `[x]` **V11.10 — Feedback: content witnesses, minimal diffs, tile grids,
  Python source check.** Addressed `feedback.md`:
  - Top-level/doc edits (`const`, `pub use`, script `WORKS`/`EXAMPLES`, doc
    comments) are now plain **content witnesses** in whole-file and diff gates:
    syntax/checks + green suite, `red: none (content witness)`,
    `content_witness: true`, no fake red-before; goal is allowed. Test-only
    diffs stay coverage and still refuse a goal.
  - Multi-edit `edits` patches use `git diff --no-index --unified=3` line diffs
    (rewritten headers), so receipt `diff_summary` matches real changed lines;
    a 3-line top-level const addition reported `+3/-0`, not whole-file counts.
  - `inspect_media` accepts explicit tile grids `2x1`, `1x2`, `2x2` (integer 2
    = 2x1) with optional `roles` up to 4; comparison prompts work on an explicit
    grid and 2x2 prompt labels are TOP-LEFT/TOP-RIGHT/BOTTOM-LEFT/BOTTOM-RIGHT.
    Single-frame comparison still refuses, one media file per call remains, and
    auto-detected composites name the exact `panels:"COLSxROWS"` option.
  - Python with no test files derives the short `python3 -B -m py_compile
    '<file>'` source check instead of the long inline unittest/pytest harness;
    the harness remains only when test files exist. `rheo-py` helper added.
  Falsifiers: `mcp` **44**, `content_gate` **32**, `diff_write` **28**, `image`
  **17**, `operations` **3**, `ask` **54**, `check_named` **6**,
  `surface_parity` **1**; `rheo-host --lib write_report` **8**;
  `rheo-cli --bin rheo` gc **5**, operations **13**, image **25**; clippy
  `-D warnings` clean for `rheo-cli`, `rheo-host`, `rheo-py`. `feedback.md`
  cleared. MCP/service restarted after the change.

- `[x]` **V11.11 — Per-panel media, separate MCP tools, 4-panel cap, combined
  vision pass.** `inspect_image` and `inspect_video` are now separate
  advertised MCP tools (12-tool surface; `inspect_media`/`inspect` remain
  compatibility aliases). `inspect_image` owns `.jpg/.jpeg/.png` + explicit
  tile grids (`panels` 2x1/1x2/2x2, `roles` up to 4) and refuses 5+ panels
  with "at most 4 panels per call"; `inspect_video` owns `.mp4/.webm` and
  rejects `panels`/`roles` by name. Panel review crops each tile and makes one
  vision call per panel, returning labelled per-panel descriptions
  (`mode: per_panel`) with no model cross-panel comparison; comparison
  questions on an explicit grid keep per-panel `Unknown: other panel not
  visible` rules instead of a full-sheet pairwise verdict. Still-image review
  now defaults to one combined `DESCRIPTION`+`REVIEW` call per image;
  `RHEO_VISION_COMBINE=0` restores the two-call path. A/B on two real stills
  (708x864 and 487x794, shared llama.cpp server) matched verdicts, focus
  checks, box counts (10 and 12), and clean/defect judgements; warm timings
  9.1 s combined vs 9.0 s two-pass on the 487x794 image. Falsifiers:
  `rheo-cli --test image` **18** (combined call count 1 vs opt-out 2, per-panel
  2 calls, comparison per-panel output, 5+ panel refusal), `mcp` **44**
  (12-tool surface, separate schemas, 5-panel refusal, video panels refusal),
  `operations` **14** (single image/video parse and compatibility aliases),
  `image` unit tests **26** (prompt contracts/headings/tile grid parsing);
  clippy `-D warnings` clean for `rheo-cli`, `rheo-host`. MCP/service
  restarted after the change; `feedback.md` cleared.

- `[x]` **V11.12 — Composite detector precision.** Dark scenes and symmetric
  single frames were falsely refused as contact sheets (`demo3d_emitters`
  3x1, `demo3d_thinwall_leak` 8x8, all three vector Pac-Man captures 2x1).
  Dark-gutter evidence now requires a real nearby edge; mirror-symmetric
  2x1/1x2 candidates are treated as single frames; gutter contact sheets
  still detect. Falsifiers: `image` unit tests **29** (+3: symmetric dark-gap
  scene, dark scene with a small detail, black-gutter 2x2 sheet);
  `rheo-cli --test image` **18**; vector capture now assesses normally.
  Committed `72045bc5`.

- `[x]` **V11.13 — Detailed two-pass default; side-by-side comparison
  workflow.** A/B on 9 stills (4 clean game-engine captures, 4 injected
  glitches, 1 vector capture; shared llama.cpp server) showed the combined
  single call is not detailed enough for game-engine work: 6,106 words vs
  7,645 dual, `FOCUS CHECK` 6/9 vs 9/9, missed the torn-band defect (dual
  found all 4 injected defects), and was slower in 8/9 pairs (dual
  concurrent passes; one vector outlier). Default reverted to the two-pass
  path; `RHEO_VISION_COMBINE=1` opts into one call. Comparison and
  side-by-side prompts are now allowed and use the tiles workflow: MCP
  `inspect_image` accepts `paths` (2-4 images) plus `roles`, CLI
  `inspect-media` accepts multiple leading image paths; each image gets
  independent vision assessment(s) and labelled output (`mode: per_image`),
  never a model cross-image comparison; 5+ images or `panels` mixed with
  `paths` refuse. Falsifiers: `rheo-cli --test image` **18** (default two
  passes vs opt-in one, comparison prompt per-image guards, multi-path roles
  and call count), `mcp` **45** (multi-path call, schema `paths`), operations
  unit **16** (paths parsing/conflicts); clippy `-D warnings` clean for
  `rheo-cli`, `rheo-host`, `rheo-py`.

- `[x]` **V11.14 — MCP feedback: camelCase aliases, real diff deltas, Python
  oracle.** An MCP `change` call failed transiently because the client sent
  camelCase `oldString` with `new_string`; the trace showed no race, only
  missing aliases. `operations.rs` accepts `oldString`/`newString`/
  `filePath`/`replaceAll`/`snapshotFiles`/`redBefore` (including `edits[]`),
  and `mcp.rs` accepts `expectHashes`. Multi-hunk content/prose/script and
  heal writes now compute line deltas from before/after text via
  `write_report::diff_summary_changes` (e.g. `tasks.md` 2-line edit no longer
  reports whole-file churn). Python scripts with no test file naming the
  target now default to `python3 -B -m py_compile '<file>'`; the inline
  unittest harness is used only when relevant tests exist. Falsifiers:
  `operations` unit **16**, `content_gate` **34** (multi-hunk prose delta,
  Python unrelated-test source check), `diff_write` **28**, `mcp` **45**
  (change alias/write tests), `rheo-host --lib write_report` **9**,
  `rheo-py --lib` **58**; clippy `-D warnings` clean for `rheo-cli`,
  `rheo-host`, `rheo-py`. `feedback.md` addressed.

- `[x]` **V11.15 — tmpagents MCP user-test polish.** Fresh fixtures in
  `tmpagents/mcp-usertest-run` and `tmpagents/mcp-usertest-git` exposed:
  - Write tips now summarize long shell oracles (`... (with fallback)`)
    instead of embedding the whole inline harness; `claims_unparsed` reports
    skipped counts/reasons, zero-candidate `library_comparison` checks no
    longer emit warning noise, and prose doc review next-steps call `review
    mode=report` (not the noisy `ask explain`). `impact_from` dedupes
    root-relative vs git-relative paths for one changed file.
  - Structured JSON/YAML previews now include the real text diff and line
    delta (`+1/-1`) instead of "no write" / `+0/-0`.
  - Nested Python projects use their own directory as the unittest discovery
    start (`-s py-app`) and py_compile paths are root-relative; write
    oracles no longer fail with `No module named math_ops`.
  - Optimize previews lead with MCP arguments (`write:true`, `lossy:true`)
    instead of CLI-only flags; read prose next-step wording matches the
    actual prose audit.
  Falsifiers: `rheo-host --lib write_report` **12** (new path-dedupe, skip
  wording, long-oracle summary tests), `rheo-py --lib` **59** (nested Python
  start), `structured_write` **8** (JSON preview diff/lines), `preview` **11**,
  `compaction_prompts` condense test, `operations` unit **16**; clippy
  `-D warnings` clean for `rheo-cli`, `rheo-host`, `rheo-py`,
  `rheo-simplify`.

- `[x]` **V11.16 — Symbol+hash edits, change-impact panel, ranked hints +
  symbol-targeted oracle.** First three code-editing bets (no LSP refactor
  verbs):
  - `change` accepts `symbol` (with `path`, or `path::name`) plus `content`
    to replace the symbol declaration/body slice (leading doc comments and
    attributes included), or symbol-scoped `old_string`+`new_string`; works
    top-level and in `edits[]`. `expect_hashes` guards `path:function`
    bodies; ambiguous symbols list qualified candidates with line ranges and
    hashes, missing symbols list available/closest names. `old_string` misses
    now include nearest-line snippets (including whitespace-only matches) and
    duplicate matches list their line numbers.
  - Focused `read` (`function`) returns an `impact` panel (source
    references, test mentions, doc mentions with locations and counts,
    labelled `identifier-scan`) plus rendered insights and a next read for the
    first test mention; `grep` attaches compact `impacts` for up to three
    matched symbols; `change` previews add `report.change_impact` and render
    `change impact:` lines.
  - `follow_up.hints` carry `rank`/`priority`/`why`, are sorted high→low,
    cover cross-file impact and generalize coverage to supported code
    languages, and expose executable `apply` tool calls for rewrites,
    findings, coverage, and impact hints. Derived Rust suites narrow to
    covering test functions (inline and `tests/` integration) in content and
    diff gates instead of running the whole crate.
  Falsifiers: `rheo-host --lib insight` **6**, `write_report` **12**,
  `rheo-cli --bin rheo operations` **17** (symbol, ambiguity, near-match),
  `mcp` **46** (symbol+hash preview/write, impact panel, ranked hints, oracle
  filter), `content_gate` **35** (targeted covering test), `diff_write` **28**,
  `structured_write` **8**, `preview` **11**; clippy `-D warnings` clean for
  `rheo-cli`, `rheo-host`, `rheo-code`.

- `[x]` **V11.17 — E4 feedback fixes (`edits` base, large-file diff stats,
  fresh restore mtimes).** Critical read of `feedback.md`:
  - `edits` now accepts `base` and forwards `--base` to `heal --diff`, so a
    dirty tree with a clean edited target no longer offers `base` then refuses
    it; `snapshot_files` remains the alternative for dirty overlays.
  - Mixed camel/snake aliases (`oldString` + `new_string`) already parsed on
    the current binary; the earlier transient failure was the pre-fix server
    process. Regression coverage kept.
  - Large multi-hunk files (e.g. 9000-line `whitepaper.md`) now use Myers
    line distance when the quadratic DP would exceed 16M cells, so a small
    two-hunk edit reports `+2/-2` instead of whole-file churn.
  - Diff restore hints use `cp -a --no-preserve=timestamps` (shared
    `write_report::diff_restore_command`) so restored files get fresh mtimes
    and Cargo rebuilds instead of reusing stale artifacts.
  Falsifiers: `operations` unit **17** (base + edits forwarding without
  snapshots), `rheo-host --lib diff_summary` **4** (large two-hunk delta,
  restore command); MCP dogfooded write for all three files.

- `[x]` **V11.18 — Module-qualified and inline-test symbols.** First-class
  symbols for nested modules and Rust tests (no LSP refactor verbs):
  - `code_source::function_entries` qualifies functions inside inline modules
    with their module path (`tests::checks`, `inner::deep::leaf`) while
    preserving existing top-level and owner-qualified method names;
    `function_slice`/`function_range`/`documented_contract` resolve exact
    qualified names and a unique bare suffix, refusing duplicate bare names.
  - `CodeAdapter::symbol_slices` adds all callable symbols including inline
    tests for Rust while library gates keep production-only slices;
    `read` outline/`function_hashes` and `grep` symbol grouping use the
    symbol surface; `change` symbol lookup uses it; tests and nested module
    functions work with symbol-scoped edits and `expect_hashes`
    (`src/lib.rs:tests::total_counts`); key parsing now splits `path:name` on
    the first colon so `::` names round-trip.
  - Contract lookup (`documented_contract`, `body_facts`, contract verdict),
    `entry_point`/`cfg_gated`, and test-change detection follow qualified
    names; `rheo-host` read audits symbol slices in one pass.
  Falsifiers: `rheo-reason --lib` **990** (module qualification, qualified
  hash); `rheo-rust --lib` **162**; `rheo-code --lib` **153**; `rheo-host
  --lib` **343** (qualified read/grep symbols); `operations` **17** (test and
  module symbol edits + bare ambiguity); `mcp` **46** (tests::total_counts
  preview/write with hash guard); clippy `-D warnings` clean for
  `rheo-reason`, `rheo-rust`, `rheo-code`, `rheo-host`, `rheo-cli`.

## V12 — Prose definition eval and self-hosted feature proof

- `[x]` **V12.1 — Frozen prose definition eval and contextual plural lines.**
  Added `crates/rheo-read/tests/definition_eval.rs` over authored Rust, Go,
  dictionary, and philosophy snippets: context-scoped possessive plurals (`Rust’s closures are …`), quantified subjects (`Each channel is …`), a
  dictionary headword, a philosophy definition, homonym abstention (`prime number`), and mention-vs-definition controls (`geometric algebra`). Fixed
  `definitional_sentence` to use the context core term, accept quantified and
  possessive-plural subjects, and recognize copular `are`; fixed
  `predicate_after` to match whole terms with optional plural suffixes instead
  of splitting inside `closures`; candidate subjects and rendered definition
  lines use the core term and strip determiners.
  Measured `python3 bench/definitions.py` on the 20-question set: routed
  **19/20** unchanged, definition lines **7 -> 10** (closure in Rust, channel
  in Go, goroutine), unknown **3/3**; residual miss is geometric-algebra
  routing to the slide deck and returning mentions. Falsifiers:
  `cargo test -p rheo-read --test definition_eval` **3 passed**;
  `cargo test -p rheo-read --lib` **297 passed**; `bench/definitions-results.json` rows
  updated for the 10 definition lines.

- `[x]` **V12.2 — Self-hosted generated feature proof and warm-HEAD reset.**
  Added tracked `examples/selfhost/linecount.feature.md` and its generated
  example `examples/selfhost/linecount/{Cargo.toml,src/main.rs,tests/run.rs}`.
  The production body is emitted from `FeatureSpec` through the deterministic
  `linecount` backend, acceptance `TestPlan`/`TestReport`, and `ChangePlan`
  gate; no hand-written production body. `crates/rheo-cli/tests/selfhost_feature.rs` regenerates into a temp root with an empty model dir, compares all
  generated bytes to the tracked example, and verifies + replays the plan
  receipt. Also fixed the shared warm worktree reset to resolve the repository
  HEAD (`git -C root rev-parse --verify HEAD`) before resetting the detached
  worktree, so newly committed files are visible to gates; regression test
  `worktree::tests::warm_worktree_resets_to_the_repository_head`.
  Named gap: existing-file core feature synthesis remains outside this
  additive example path; the next backend would synthesize an existing-file
  `FeatureSpec` update and keep the same plan receipt/replay contract.
  Falsifiers: `cargo test -p rheo-cli --test selfhost_feature` **1 passed**;
  `cargo test -p rheo-cli --bins worktree::tests::warm_worktree_resets_to_the_repository_head`
  **1 passed**; clippy `-D warnings` clean for `rheo-read` and `rheo-cli`.

- `[x]` **V12.3 — WGSL diff as content witness (E4i).** A recognised source
  language with no behavioral diff gate (WGSL) is no longer classified as an
  unchecked manifest/bench/example/build script. `content_witness_path` keeps
  its after image in `diff_red`, marks a changed WGSL file as production
  content for `content_only`, and leaves the Rust side's red-before intact.
  Multi-file `.rs` + `.wgsl` patches write through `heal --diff` without
  `unchecked files`; WGSL-only diffs receive a content-witness receipt instead
  of a fake red. Falsifiers: new `cargo test -p rheo-cli --test wgsl_diff`
  **1 passed**; `diff_write` **29 passed**; `wgsl` **10 passed**; clippy
  `-D warnings` clean for `rheo-cli`.

- `[x]` **V12.4 — Log-driven write latency and pragmatism polish.** Reading
  the recent dzog3d trace showed writes taking ~19–20s while the oracle took
  0.9s: every plan/session snapshot re-read all 1.4GB of `sources/*.mp4`, and
  the MCP/plan layer repeated the scan. Files above 1MiB now use a bounded
  metadata + 64KiB head/tail stamp instead of full content hashing, so small
  source/docs remain exact and large media scans stay cheap. Also accepted
  quoted `panels` strings (`"2x2"`) and auto-forward `--base HEAD` for clean
  `edits` targets on a dirty tree. Measured on a 512MiB fixture: MCP change
  write **1.76s** (down from the 20.4s trace pattern); targeted `session` tests
  **6 passed**, MCP snapshot tests **2 passed**, operations/image unit suites
  passed; clippy `-D warnings` clean for `rheo-host` and `rheo-cli`.

- `[x]` **V12.5 — Trace-review fixes.** Serialized trace appends under a file
  lock in one write, ending interleaved JSONL lines from concurrent CLI/MCP
  processes (concurrent append test **3 passed**). `review --mode check` now
  resolves inline tests and nested Rust symbols (`tests::name`) through the
  same symbol list `read` prints; `symbol_names` and `check_rust_symbol` tests
  passed, tool-command integration passed. Near-match diagnostics score the
  whole old block and report real file line numbers inside symbol scopes;
  read ranges past EOF clamp to the last line; content-gate refusals name the
  next fix; suite failures now list untracked working files absent from the
  gate worktree and point to `snapshot_files` (new `diff_write` test).
  Falsifiers: `operations::tests` **18 passed**, `insight::tests` **8 passed**,
  `diff_write` untracked test **1 passed**; clippy `-D warnings` clean for
  `rheo-host`, `rheo-code`, and `rheo-cli`.

- `[x]` **V12.6 — Write-path and test-loop latency.** Removed redundant
  workspace scans from writes: plan apply reuses its after-session, receipts
  compute `policy_digest` from the policy file without opening a project
  session, and MCP skips its pre-write snapshot for mutating operations.
  Fixed the single-plan planner search to prune equal-state duplicates instead
  of enumerating every permutation of independent actions (9 actions = 9!
  plans); `program_code_inquiry` fell from **46.95s to 0.02s**, and the full
  `rheo-reason --lib` suite from **51s to 0.25s** at 4 test threads. Added
  `scripts/check.sh clippy [crate...]` using `--no-deps`, explicit crate
  arguments for `fast`/`clippy`, and a four-thread default for local test
  parallelism. Falsifiers: `rheo-reason --lib` **991 passed**; `scripts/check.sh
  fast rheo-reason` **0.36s**; `scripts/check.sh clippy rheo-reason rheo-cli`
  passed; `policy::tests` and MCP dirty-snapshot test passed.

- `[x]` **V12.7 — Smarter read ranges and common-name impact.** Ranged code reads
  now focus the function with the largest line overlap instead of the first
  intersecting function, and an explicit whole-file range behaves like a whole
  file (no arbitrary first-function focus). Bare identifiers matching more than
  40 candidate files are labelled ambiguous instead of reporting global counts
  (`default` previously claimed 2020 references across 300 files); coverage is
  derived from the same candidate scan and skipped for ambiguous names. Ranged
  prose reads show only overlapping section outlines. Measured `read atom.rs
  --start 1 --end 220` **0.42s -> 0.025s** and `--function default` **0.047s**
  with no spurious impact. Falsifiers: `insight::tests` **10 passed**;
  `tool_command` read test passed; clippy clean for `rheo-host`.

- `[x]` **V12.8 — Dec 21 dzog trace fixes.** Fixed `read`/`grep` rejecting
  paths outside `root` (`resolve_in_root` -> `resolve_path`, and
  `rg_matching_files` filters by `scope` instead of `root`), so sibling files
  like `../The_Undivided_universe.md` work (`0a8f505d`). Fixed `inspect_image`
  telling callers to pass unsupported `panels:"3x1"`; `composite_grid_error`
  now recommends `panels` only when `parse_panel_grid` accepts the grid. Added
  double-escape diagnostics (`\\n`/`\\r`/`\\t`/`\\"`) in `replace_with_diagnostics_at`
  and dirty-file naming in `tree_state_for_write` refusals (`e6ba1e57`).
  Falsifiers: `insight::tests` **11 passed** (red-before confirmed),
  `image::tests`/`operations::tests`/`content_gate` dirty test passed
  (red-before confirmed), clippy clean for `rheo-host` and `rheo-cli`.
  Remaining opportunity: large-doc prose `change` still parses the whole file
  once for `before` and once for `after` (`docs/whitepaper.md` **3.61s**
  no-claim / **4.91s** +1 claim; `tasks.md` **1.00s** no-claim).

- `[x]` **V12.9 — Changed-claim prose library checks and structural skips.**
  Fixed the `4719 unknown` bug in `crates/rheo-cli/src/content_gate.rs`:
  `compare_library_claims` previously queried only the file's first 8 claims
  and dumped the rest into `unknown`. `prose_content` now parses `before` once
  with label `"doc"` (eliminating the duplicate full-document parse), diffs
  `changed_candidate_claims`, skips `passages_for_many` when no claims changed,
  queries the changed claims (up to 8), and reports unqueried/unchanged claims
  in `not_queried` rather than `unknown`. Added zero-clone
  `query_ranked_many_refs` in `crates/rheo-library/src/bm25.rs` and used it in
  `passages_for_many`. Separated structural Markdown skips (`heading`,
  `code fence`, `horizontal rule`, `table row`) from unparsed prose claims,
  and suppressed `check_unknown` on `0 changed candidate claims` in
  `write_report.rs`. Measured previews on `dzog3d`: `whitepaper.md`
  **6.47s -> 3.61s** (no new claims) / **4.91s** (+1 new claim, `1 unknown`,
  `4719 unchanged/unqueried not checked`), `tasks.md` **3.25s -> 1.00s**
  (`49a1b466`). Falsifiers: `prose_write_bank` **2 passed** (red-before
  confirmed on the new changed-claim conflict + structural-skip test),
  `bm25::tests` **6 passed**, `content_gate` markdown test **1 passed**,
  clippy clean for `rheo-library`, `rheo-host`, `rheo-cli`.

- `[x]` **V12.10 — Library learning, higher-order folding, `--skip-existing`, and permissive corpus expansion.**
  - **Higher-order folding (`crates/rheo-reason/src/higher_form.rs`):** `maximal_higher_orders` previously returned empty whenever `first_order.len() > MAX_ORDER_MEMBERS (32)`. Added `highest_bounded` to fold sorted deterministic chunks up to `MAX_ORDER_MEMBERS` with `order_key` dedup. Live catalog went from **0 higher-order forms (max level 0)** to **41 higher-order forms (max level 3)** on `./models` (**38** on fresh `/tmp/opencode/models-exp`).
  - **Direct-answer precision (`crates/rheo-host/src/finding.rs`, `crates/rheo-cli/src/domain_answer.rs`):** Added `lookup_findings_scored`; `maybe_answer` now requires `score >= 800` instead of returning partial `50` overlap (`ask --model-only "what is binary search?"` went from wrong `search_issues` to `refused: model_unmatched`).
  - **Domain extraction & dedup (`crates/rheo-host/src/domain_induct.rs`):** Trimmed trailing stopwords/pronouns/auxiliaries in `identifier_from_text`, kept untitled `form_claims` / claim blocks out of `has_component`, added `"algebra"` to `GENERIC`, and required both sides empty before generic raw-token fallback in `domain_names_similar` (fixes `algebra -> covered_by: clifford_algebra` while keeping `logic -> formal_logic`).
  - **Rust stdlib effect cues (`crates/rheo-host/src/program.rs`):** Expanded `RUST_EFFECT_CUES` with `fs::write`, `File::create`, `BufReader`, `BufWriter`, `HashMap`, `BTreeMap`, `Vec::new`, `TcpStream`, `Command::new`, `Mutex::new`, and `Arc::new`. Rust domain `has_effect` cues grew to **16** in fresh training.
  - **Incremental training (`crates/rheo-host/src/learn.rs`, `crates/rheo-cli/src/train.rs`, `crates/rheo-cli/src/main.rs`):** Added `library_inputs_excluding` and `rheo train library|domains library --skip-existing` to skip reading and hashing already-recorded manifest keys (refuses on extractor mismatch). Measured on 37-doc library: **392.6s -> 12.3s** with 0 new books (**32x**), **276.6s** with 8 new books while preserving all 137 historical outcomes.
  - **Permissive library expansion (`/mnt/storage/jdunlap/Downloads/books/stem/`):** Added 8 verified CC BY / Public Domain books (8.1 MB `.txt`, 28 -> 36 folder docs, 8326 -> 10215 pages, 37/37 indexed): `OpenDataStructures-Python.txt` (CC BY 2.5 CA), `Austin-Understanding-Linear-Algebra.txt` (CC BY 4.0), `OpenStax-Introductory-Statistics-2018.txt` (CC BY 4.0), `OpenStax-University-Physics-Vol1-2016.txt` (CC BY 4.0, 2016 Connexions export), `Federalist-Papers.txt` (PD, Gutenberg #1404), `Locke-Two-Treatises-of-Government.txt` (PD, #7370), `Kant-Critique-of-Pure-Reason.txt` (PD, #4280), `Mill-Utilitarianism.txt` (PD, #11224). Live `./models` moved from **409 shapes / 608 forms / 599 first-order / 0 higher-order** to **520 shapes / 719 forms / 679 first-order / 41 higher-order (max level 3)**, `model snapshot: f58596c0e007fbe7`.
  - **Verified:** `clippy` clean (`rheo-reason`, `rheo-host`, `rheo-cli`); `higher_form::tests` 17, `finding::tests` 3, `program::tests` 5, `learn::tests` 7, `domain_induct::tests` 28, `train` integration 11 passed.
  - **Open gaps observed:** `ask "what is Newton's second law?"` still selects `Business-Law` on `"second"`, `ask "what is a linked list?"` selects `HTML5 Pocket Reference`, `OpenStax` p3 license / Gutenberg header boilerplate leaks into `evidence:`, `Spinoza-Ethics.txt` blocks still set `block.title` to full sentences (`has_component=259`), and `OpenDataStructures-Python.txt` auto-quarantines as `pseudocode: replay_failed`.

- `[x]` **V12.11 — Retrieval/ranking precision, boilerplate filtering, linked-list support, and always-restart `rheo serve`.**
  - **Possessive hints (`crates/rheo-library/src/ops.rs`):** `retrieval_hint` strips trailing `'s` / `’s` before trimming punctuation (`"Newton's second law"` -> `"newton second law"`).
  - **Coverage-weighted title bonus (`crates/rheo-library/src/bm25.rs`):** `finalize_ranked` scales the title boost by query-token coverage (`hits² × 5 × coverage²`) so a 1/3 generic filename hit (`law` in `Business-Law`) cannot beat a stronger body match while full title matches keep the full boost.
  - **Near-tie phrase disambiguation (`crates/rheo-cli/src/library.rs`):** `break_near_tie_by_phrase` resolves multi-word BM25 near-ties (`≤15%` gap, top 5) by contiguous case-insensitive phrase count without overriding clear winners.
  - **Boilerplate & passage consistency (`crates/rheo-read/src/query/mod.rs`):** Added `is_license_boilerplate` in both `is_prose_passage` and `entity_view` (removes OpenStax CC-attribution and Gutenberg header boilerplate); `passages_with` prefers whole-term matches and falls back to lowercase for lowercase multi-word phrases; `definition_passages` only narrows to `definitional_sentence` or `naming_definition` when at least one row satisfies `Support::mention` (prevents plural-only `Linked Lists` headings from replacing supported singular `linked list` passages).
  - **Domain head & component cleanup (`crates/rheo-host/src/domain_induct.rs`):** `derive_head` strips parenthetical subtitles (`"Open Data Structures (in pseudocode)"` -> `"structures"`); `extract_outline_theory_book` emits `has_component` only for short non-sentence headings (`<= 6` words, no trailing `.`).
  - **Always restart OpenAI service (`scripts/restart-mcp.sh`):** Unconditionally runs `"$BIN" serve restart` (starts `rheo-serve` if stopped) and removed the obsolete `RHEO_SKIP_SERVE` header comment.
  - **Measured live:** `ask "what is Newton's second law?"` -> `OpenStax-University-Physics-Vol1-2016.txt` (`p52`, `p92`); `ask "what is a linked list?"` -> `OpenDataStructures-Python.txt` (`p11`, `p68`); `ask "what is calculus?"` drops p3 CC-license boilerplate; `ask "what is utilitarianism?"` drops Gutenberg header boilerplate; `rheo-serve` restarted healthy (`pid=826749`).
  - **Verified:** `clippy` clean (`rheo-library`, `rheo-read`, `rheo-host`, `rheo-cli`); `rheo-library --lib` 18, `adjunct_tests` 3, `definition_passages` 1, `passages` 2, `domain_induct::tests` 28, `train` integration 11 passed.
  - **Next queued from `feedback.md` & `trace-2026-12-21.jsonl`:** `room.rs` 7s / `room.wgsl` 1.3s ranged read speedups, `edits:[...]` top-level `use` imports mixed with function hunks, `set -o pipefail` on piped suite commands, dependent dirty-file hints, and `inspect_image` prompt/bbox hardening.

- `[x]` **V12.12 — `feedback.md` and `dzog3d` trace fixes.**
  - **WGSL footgun O(N) scan (`crates/rheo-wgsl/src/lib.rs`):** `footguns` previously called `line_number_at(source, offset)` from byte 0 on every line inside every function (O(N²)). Tracked monotonic `base_line` across sorted function ranges and skipped functions outside `line_ranges`. Ranged `read` on `dzog3d`'s `room.wgsl` (`1300-1390`, 8,592 lines) dropped **0.473s -> 0.221s (2.1x)**. (`room.rs` `13300-13350`, 18,774 lines, measured **0.12–0.40s** on current binary vs 7.0–7.7s on pre-V12.7 trace.)
  - **Piped suite `pipefail` (`crates/rheo-cli/src/content_gate.rs`):** Added `has_shell_pipeline` (ignores `||` and quoted `|`); `run_suite` executes piped commands via `bash -o pipefail -c` so `cargo test ... | rg ...` cannot mask failing test exit status as `outcome=passed`.
  - **Pure Rust `use` imports in `edits:[...]` (`crates/rheo-cli/src/content_gate.rs`):** Added `strip_rust_use_items` / `only_rust_use_imports_changed` (handles multi-line `use foo::{...};` blocks); `diff_red` keeps import-only Rust files alongside function hunks instead of refusing the multi-file transaction (fixes `showcase.rs`), while `const`/`struct`/`static`/signature edits remain refused.
  - **Dirty tracked file overlay hints (`crates/rheo-cli/src/content_gate.rs`):** Added `dirty_tracked_gate_hint` in `witness_detail` to list up to 5 dirty tracked files not in `snapshot_files` with a ready-to-paste `snapshot_files:[...]` array (addresses `shell.rs` + `scene.rs`).
  - **VLM focus prompt hardening (`crates/rheo-cli/src/image.rs`):** `push_answer_requirement` now instructs the model never to assume prompt-suggested elements exist and to write `NOT VISIBLE` for absent/obscured requested elements.
  - **Verified:** `red_before=confirmed` in 10s on `rheo-wgsl --lib` (10 passed), `content_gate::tests` (incl. `piped_suites_fail_on_left_command_and_use_only_rust_edits_pass_diff_red`), and `image::tests`; `clippy` clean (`rheo-wgsl`, `rheo-cli`).

- `[x]` **V12.13 — Visible `write` alias for MCP `change`.**
  - **Alias (`crates/rheo-cli/src/operations.rs`):** Added `write`, `rheo-write`, and `rheo_write` to the `change` alias set; `tools()` now advertises both `change` and `write` with one shared `change_tool` schema/description helper. `write` behaves identically to `change` (preview unless `write:true`); legacy `rheo_write` keeps its direct-write default when `write` is omitted while honoring explicit `write:false`.
  - **Docs/instructions (`crates/rheo-cli/src/mcp.rs`, `README.md`):** Updated module doc, MCP `initialize` instructions, README tool surface (`12` -> `13` advertised tools), and compatibility note. Updated `the_mcp_server_lists_and_calls_rheo_tools` and `operations::tests`; fixed stale near-match diagnostic assertions in `symbol_edits_are_scoped_and_near_matches_are_explained`.
  - **Verified:** `operations::tests` 23 passed (`red_before=confirmed`), `the_mcp_server_lists_and_calls_rheo_tools` passed, `clippy` clean.

- `[x]` **V12.14 — `dzog3d` trace analysis: warm external worktree and bounded follow-up hints.**
  - **Trace sample (`ses_df6119a47ffetjPoe34ZbR49sm`, recent 143 calls):** `read` 88 calls p50 **132ms** / max **432ms**; `grep` 30 calls p50 **222ms** / max **1,600ms** (`room.rs` 18.7k lines); `change` 23 calls p50 **5.5s** / **271s total** (18× `git diff --check`, 4× `cargo test`/`cargo build` 25–42s); `inspect_image` 2 calls (7.5s, 11.7s). Two errors: one genuine shell test failure, one `cargo build` missing symbols from dirty sibling files not in `snapshot_files`.
  - **Warm sibling worktree (`crates/rheo-cli/src/worktree.rs`):** `dzog3d` has external relative path dep `../../../rheo-algebra`, so `has_external_relative_path_dependency` made every gate skip the warm worktree and create a unique disposable worktree. Raw trace showed Cargo compiling `rheo-dzog` from a fresh `rheo-diff-write-*` path each call. `Worktree::warm` now accepts an external flag and reuses a stable same-depth sibling `.rheo-warm-gate-<repo>` under the parent, resetting/cleaning it between gates like the local warm tree. Added `warm_worktree_handles_external_relative_path_dependency`.
  - **Bounded deep follow-up hints (`crates/rheo-cli/src/mcp.rs`):** Trace showed `change` report `time: 0.1s` while MCP call took 5–6s; `follow_up_for_edit` ran `optimize` previews (`scene.rs:matter_mesh` **1.89s**, `shell.rs:impulse_wave` **1.17s**) and other deep parses despite the 3s budget. Added `HINT_DEEP_SOURCE_BUDGET = 64 KiB` gating optimize/census/review scans while keeping cheap impact/coverage up to 256 KiB. Temp-copy `scene.rs` change with `git diff --check` dropped from trace **5.2s** to **~2.2s** including startup/gate (follow-up incremental cost now **0.0s** with `suggest:false` vs true).
  - **Verified:** `worktree::tests` 2 passed (`red_before=confirmed`), `clippy` clean (`rheo-cli`).
  - **Remaining trace findings:** `diff_receipt_with_snapshot` pre-gate calls `contracts::report(worktree)`/`arch::test_findings(worktree)` over the whole worktree before `heal_diff` runs the oracle (~1–2s on `scene.rs`); `grep` on `room.rs` (797 KB) reparses function ranges every call (~1.4s CLI); `inspect_image` boxes still occasionally out-of-frame but footer detects them; dirty dependent tracked files still need `snapshot_files` (now hinted).

- `[x]` **V12.15 — `grep` skips full explain for oversized functions.**
  - **Root cause:** `grep_report` called `code_reader::explain` for every matched symbol, so `room.rs` grep walked multi-thousand-line functions (`new_with_gi` 4,370 lines, `update_inner` 2,701, `render` 2,579) for ~1.3s. `max_total_matches=1` on the same file took 70ms.
  - **Fix (`crates/rheo-host/src/insight.rs`):** Added `MAX_GREP_EXPLAIN_LINES = 400`; functions spanning more than 400 lines fall back to the cheap first-line summary while smaller symbols keep contract/explain output. Added `grep_skips_explain_for_very_large_functions`.
  - **Measured:** `rheo grep 'dynamic_mesh_generation|piece_key|pieces\.iter' room.rs --regex` (dzog3d root) **1.51s -> 0.52s (2.9x)**; `room.wgsl` **0.40s**; `clippy` clean (`rheo-host`, `rheo-cli`); `insight::tests` 15 passed (`red_before=confirmed`).

- `[x]` **V12.16 — Scoped doc follow-up hints and outside-root write errors.**
  - **Doc follow-up scoping (`crates/rheo-cli/src/mcp.rs`):** `follow_up_for_edit` now derives `(line_start, line_end)` ranges from the receipt's changed doc units and filters `broken_link`, `stale_anchor`, `unparsed_claim`, and `duplicate_heading` hints to changed sections/claims (duplicate headings when either occurrence is changed). Unchanged-section noise is dropped: `dzog3d` `docs/whitepaper.md` broken links at `:21`, `:7727`, `:7728` no longer follow a change at `:9106`. Fallback when no line units exist still scans the whole document.
  - **Outside-root paths (`crates/rheo-cli/src/operations.rs`, `content_gate.rs`, `worktree.rs`):** `lexical_normalize` now removes `..` before `strip_prefix`, so a path that lexically starts with the root but escapes via `..` is rejected; `enclosing_git_root` identifies the target repo and the error names its root plus `root: "<target>"`. Fixes confusing refusal for `../rheo-lde/feedback.md` when `root` was omitted.
  - **Verified:** `clippy` clean (`rheo-cli`); `content_gate::tests` 13, `operations::tests` 24, `worktree::tests` 2, doc MCP tests passed with `RHEO_REQUIRE_INPUTS=1`; mutant check disabling `line_in_changed_ranges` fails `doc_follow_up_scopes_hints_to_changed_sections` (`red_before=confirmed`).
