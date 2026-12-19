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
- `[x]` **U4 — General prose definition precision.** Compound head fallback
  now requires the category in the cited predicate (`prime number` and
  `operating system` refuse instead of citing homonym or broad mentions);
  all-caps page headers no longer parse as dictionary entries; dictionary
  candidates strip pronunciation/etymology and map folded apostrophes;
  definition display accepts dictionary headword fragments and article-led
  definitions without dressing dangling predicates (`is an example of`,
  `is given as`). `READER_VERSION` 38 -> 39 invalidates stale ledgers.
  Human-labelled 20-question set (`bench/definitions.tsv`,
  `bench/definitions.py`, `bench/definitions-results.json`): 19/20 routed
  (definition 16/17, unknown 3/3), 7/17 definition lines (`liver`,
  `pneumonia`, `shell`, `shell variable`, Rust ownership/crate/slice), warm
  p50 3.87s p95 6.10s. Residual: `geometric algebra` routed to the slide deck
  and returned entity mentions; 10/17 definition-labelled queries remain
  cited passages or mentions rather than a synthesized `definition:` line.
  - Falsifier: `rheo-read --lib` tests
    `a_compound_fallback_does_not_cite_incidental_modifier_or_category`,
    `a_dictionary_headword_definition_skips_pronunciation_and_running_headers`,
    `a_finite_or_cross_reference_fragment_is_not_a_dictionary_entry`; live
    `what is a prime number?` / `what is an operating system?` are `unknown`;
    `what is the liver?` -> `definition: liver = Hepar, jecur; …`.
- `[x]` **U5 — Library ledger fast sidecar and `ls` single load.** `rheo ls`
  parsed the 151 MB pretty `ledger.json` twice and every implicit-library
  `ask` parsed it once per process. `ledger::save` now writes a 20 MB binary
  sidecar stamped with the JSON size/mtime; `load` uses it when fresh and
  falls back to JSON on a missing, stale, or corrupt sidecar (rebuilding it);
  `ls` reuses `sync_entries_with_ledger`. Measured warm: `rheo ls` 3.58s ->
  0.11s (first run 1.71s seeds the sidecar); `rheo ask 'what is a shell?'`
  5.19s -> 3.75s. Remaining per-query cost is the reader's document scan
  (~3s on the 823-page bash book) and one-time ask-ledger rebuilds after
  `READER_VERSION` bumps.
  - Falsifier: `cargo test -p rheo-library` (16 tests) includes
    `binary_sidecar_round_trips_and_stale_bytes_fall_back_to_json`; clippy
    `-D warnings` clean for `rheo-library`/`rheo-cli`; live timings above.
- `[x]` **M1 — Codegen workflow observation (monitor crate).** Built a
  standalone Rust crate `tmpagents/mcp-codegen-monitor` with native writes,
  `cargo test` (0.19s cold; first run caught a sort comparator bug), a one-line
  native `edit`, and a 0.11s warm 3/3 pass. Probed Rheo MCP afterward:
  `ask explain/audit/check`, `summarize`, and `optimize` worked, but `ask` was
  not discoverable as a coding tool, `explain`/`audit` returned identical
  mechanism summaries, `check` said `exact` while tests failed (contract-only),
  `edit` could not serve untracked bootstrap code, and no help tool existed.
  Full timeline and plan: `docs/experiments/2026-12-17-mcp-codegen-workflow.md`.
  - Falsifier: repeat the crate loop and verify `cargo test` red→green plus the
    recorded MCP responses; no generated project is committed.
- `[x]` **M2 — `rheo-help` and codegen-facing MCP discoverability.** Added
  `rheo-help` to stdio MCP and service `/mcp`: first line `git <build hash>`
  (embedded from `git rev-parse HEAD` by `crates/rheo-host/build.rs`), then
  `rheo <version>`, then the embedded `README.md`. It is listed first in
  `tools/list`; MCP `initialize.instructions` now lead with `rheo-help` and a
  code loop (native scaffolding → `ask audit/explain/check/report` → `summarize`
  → `optimize` → gated `edit` → `generate_code`); `ask`/`summarize`
  descriptions are code-first; hyphenated operation aliases (`rheo-ask`,
  `rheo-edit`, etc.) resolve to the same operations.
  - Falsifier: `cargo test -p rheo-cli --test mcp
    the_mcp_server_lists_and_calls_rheo_tools` (checks `rheo-help` first,
    hash/version header, README body, aliases);
    `rheo-serve --test serve openai_chat_and_mcp_tools_and_resources` (service
    `/mcp` exposes and answers `rheo-help`); `operations::tests` and
    `rheo-serve --lib tools_list_has_the_engine_tools` pass. Live Rune MCP
    restart exposes `rheo-help` first and returns the git hash, version, and
    README body.
- `[x]` **M3 — Typed review, honest check scope, and bootstrap refusal.** Added
  MCP `review` (`path`, `mode: audit|explain|check|report`, optional `function`
  for `explain`/`check`) as a thin facade that builds the existing `ask` prompt
  (`check src/lib.rs:top_words`) and runs the same dispatcher; aliases
  `rheo-review`/`rheo_review`/`code_review`; verdict exits behave like `ask`.
  `check` text and JSON now state `scope: round-trip fidelity only; tests not
  run` (named body: `round-trip and documented contract only; tests not run`).
  Whole-file Rust writes refuse an existing untracked file by name and point
  bootstrap scaffolding at native editor + suite; dirty-tree refusals also name
  `rheo gate`/`rheo heal --diff --check` for working diffs.
  - Falsifier: `cargo test -p rheo-cli --test mcp the_mcp_server_lists_and_calls_rheo_tools`
    (lists `review`, audits and checks through it, asserts scope); `--test
    content_gate` includes `an_untracked_existing_file_is_refused_with_the_bootstrap_route`;
    `--test check_named` and `--test check_json` assert scope; `operations::tests`
    covers mode validation and prompt mapping. Live stdio probe on the monitor
    crate: `review audit` 35.1 ms, `review explain` 23.9 ms, `review check`
    27.2 ms, `ask audit` 28.3 ms; full timeline in
    `docs/experiments/2026-12-17-mcp-codegen-workflow.md`.
- `[x]` **M4 — Write-tool self-test, preview default, and truthful backup
  output.** Tested `change`/`edit` through raw stdio MCP on a scratch committed
  crate: whole-file `content` + `path` is natural for single-file changes;
  `git diff` output is natural for multi-file/working diffs. Found and fixed:
  (1) `change` with `content` ignored `write: false` and applied immediately;
  now `change` previews by default (`write: false`; whole-file shows diff and
  planned red-before, patch runs read-only `--check`) and `write: true`/`edit`
  apply. (2) whole-file output labelled the plan JSON as `backup` and printed a
  wrong `restore: cp -a plan.json file`; `PlanApplied` now carries the actual
  undo backup directory and output prints `restore: rheo undo --root <root>` plus
  both plan and heal receipts. (3) successful output now includes test command,
  goal/docs rows, and patch writes include the plan receipt. `edit` tool
  description explains whole-file vs patch and preview via `change`.
  - Falsifier: `cargo test -p rheo-cli --test operations
    change_previews_an_edit_and_writes_with_an_actual_undo_backup` (preview
    leaves file unchanged, write reports real `.rheo/undo/...` backup and
    restore command); `operations::tests::change_previews_an_edit_unless_write_is_true`
    (whole-file/patch flag mapping); `--test mcp` (26) and `--test content_gate`
    (12) pass. Live probe in
    `docs/experiments/2026-12-17-mcp-codegen-workflow.md`.
- `[x]` **M5 — Intent metadata + read-only optimize follow-up prototype
  (subagent dogfood).** Added optional `intent` (CLI `--intent`, echo, receipt;
  omitted = `unset`) and `suggest` (default true) on write paths. After a
  successful write MCP appends a read-only optimize preview over changed paths
  with unified diff, covering-test flag, and `rheo optimize <path> --write`
  apply hint; structured `follow_up` marks `applied: false`. Subagent built
  `sum_positive` through `change` in an isolated committed crate, then
  inspected the follow-up. Feedback: `intent` useful as audit label with no
  semantic gate effect; `goal` unread wording and stray no-goal `docs:` line
  misleading; follow-up text originally hid the diff (fixed); applying the
  rewrite through whole-file `change` hit `UnknownWeakOracle` because a
  behavior-preserving rewrite cannot satisfy red-before, and `optimize
  --write` exposed a real optimizer bug (`filter(|value| value > 0)` receives
  `&i64` after `.copied()`; gate restored). Keep follow-up advisory; fix the
  optimizer law separately.
  - Falsifier: `cargo test -p rheo-cli --test operations` asserts preview/write
    `intent` echo, receipt `intent`, structured `follow_up.applied == false`,
    and preview/write flag mapping; `--test mcp` (26) and `--test content_gate`
    (12) pass; live raw stdio probe shows follow-up diff + apply hint. Full
    feedback in `docs/experiments/2026-12-17-mcp-codegen-workflow.md`.
- `[x]` **M6 — Post-dogfood fixes: optimizer fold closure, goal/doc wording,
  markdown prose writes + library context.** Fixed `rheo-reason` fold rewrite:
  `.copied().filter` keeps `*value` (or destructures `|&value|`) so the emitted
  closure type-checks; live `optimize --write` on `sum_positive` now emits
  `values.iter().copied().filter(|value| *value > 0).sum()` and suite is green.
  Clarified goal rejection as `goal text did not parse as a claim or mechanism`;
  goal-less previews no longer print a misleading `docs: … unread` line; schema
  documents goal grammar. Prose `change` now creates new markdown files
  (including a new parent dir) and includes advisory global-library citations
  (`library context (advisory, not a contradiction check):`) via
  `library::passages_for`; JSON records `library_checked`/`library`.
  - Falsifier: `cargo test -p rheo-reason --lib a_guarded_` (includes
    `a_guarded_copy_sum_keeps_the_copied_element`,
    `a_guarded_destructured_sum_binds_the_filter_reference`); `cargo test -p
    rheo-cli --test content_gate` includes
    `a_goal_less_preview_does_not_report_a_doc_claim_as_an_unread_goal` and
    `a_new_markdown_paper_is_written_and_re_read`; live prose preview on a
    Clifford paper returned cited book passages; live `optimize --write` probe
    passed `cargo test`. Prose subagent wrote a 3039-byte Clifford paper via
    MCP `change`, verified new-file write/receipt, saw an internal-contradiction
    refusal, and reported noisy initial library retrieval + no library
    contradiction check; fixed retrieval to use title/first line and made
    internal-only scope explicit. Feedback in
    `docs/experiments/2026-12-17-mcp-codegen-workflow.md`.
- `[x]` **H1 — Change-anchored, applyable code write hints (five updates).**
  - `[x]` **H1.1 Change-anchored, not restricted:** read changed functions from
    the write receipt; run file-level optimize preview and same-file census
    duplicate scan, keep local rewrites only for changed functions and
    duplicate groups only when a changed function is a member. Untouched
    functions are shown as explicit duplicate partners but not rewritten.
  - `[x]` **H1.2 Applyable candidates:** structured hints carry stable `id`,
    `kind`, `file`, `function`, `before_hash`/`after_hash`, `diff`,
    `covering_test`, and for rewrites an `apply` `{tool: change, arguments:
    {target, write, expect_hashes, root}}`. `change`/`edit` validate
    `expect_hashes` before writing and refuse stale hints by name. Fixed
    `optimize FILE:FN` target conversion (`FN in FILE` without the rejected
    `fn ` prefix) so the apply hint resolves the function target.
  - `[x]` **H1.3 Hint families:** rewrite (optimize), duplicate (census
    duplicate group anchored to changed function), finding (contract violation
    from review check), coverage (no covering test names the changed Rust
    function). Findings/coverage carry `next`, not an automatic rewrite.
  - `[x]` **H1.4 Budget/noise control:** cap changed functions (12), hints (16),
    and elapsed budget (3s); skip law-pack recorded losers; one dedupe by hint
    id; skipped counts reported. No optional verified preview (avoids slowdown).
    Applying via `change` target does not recursively chain hints.
  - `[x]` **H1.5 Measurement/tests:** `tests/operations.rs
    write_follow_up_is_change_anchored_and_apply_hashes_refuse_stale_hints`
    verifies rewrite anchoring (new only, old excluded), duplicate group
    membership old+new, hash-guarded apply, stale refusal without write, and
    successful anchored apply (old keeps loop, new rewrites to
    `values.iter().copied().sum()`). Docs updated in
    `docs/experiments/2026-12-17-mcp-codegen-workflow.md`.
- `[x]` **M7 — Natural codegen acceleration (decided).** No separate
  read-only test/verify tool: `check` stays round-trip/contract-only and
  `gate` plus the shell suite own running tests. No separate scaffold plan:
  native writes plus the gate remain the documented bootstrap path. Existing
  tool names and `rheo_*` aliases stay; aliases are covered by
  `operations::tests::hyphenated_tool_aliases_resolve_to_their_operations`.
  Measured MCP path on the codegen prompt bank: `operations` 3 tests ~0.7s,
  `mcp` 28 tests ~1.1s excluding the intentional 10s timeout test; write
  follow-up hints are bounded to 3s/12 functions and anchored to changed
  functions. Prose library-conflict checking remains covered by P0.
- `[x]` **M8 — Multi-file patch apply order and test-file snapshots.** The two
  `edit` calls in the dzog3d log (7.8s each) were refused, not hung: the patch
  was valid, but `git apply --recount` misread bare `---`/`+++` file boundaries
  and a trailing blank line; the gate also creates an 11 GB repo worktree
  before applying. `apply` now tries exact `git apply --check`/`git apply`
  first and falls back to `--recount` for a stale hunk count. Test-only
  coverage patches also hit `stale_snapshot` because `ProjectSession` skipped
  `tests/`; session snapshots now track test files, and the coverage witness
  pins the post-patch session.
  - Falsifier: `cargo test -p rheo-cli --test diff_write` (21, includes
    `a_multi_file_unified_patch_without_diff_git_headers_applies` and
    `a_stale_hunk_count_is_recounted`); `--test content_gate` 15; `rheo-host
    --lib session` 4; clippy clean.
- `[x]` **M9 — MCP write suite override (superseded by M13).** Originally
  `parse_edit` retained `suite` only to warn and `prepare_cli` never forwarded
  it; M13 re-enables the optional override.
- `[x]` **M10 — Python contracts and census through thin adapter surfaces.**
  Added only syntax facts in `rheo-py` (`function_header`,
  `documented_contract`, public `function_body`, `census::function_bodies`);
  shared `signature::from_header` handles Python arrow-without-unit; the
  `Adapter.declarations` table capability replaces CLI language lists;
  `code_reader::documented_contract_verdict` is the one contract dispatch;
  `BodyFact::from_body` is the one neutral census map used by both CLI crawl
  and host view (Python now included). Python `check`/`explain` report
  `Raises:` contracts and `review doc against code` accepts Python
  declarations. Falsifier: `cargo test -p rheo-py` (adapter surface/census),
  `rheo-code --lib` 132, `rheo-reason --lib signature` 15, CLI `doc_vs_code` 8,
  `check_named` 5, `rheo-host --lib view`; clippy clean. Follow-up: the Python
  AST lens now skips a leading docstring so documented accumulator/build loops
  still lift (`core_ast::tests::a_leading_docstring_does_not_hide_the_loop_shape`);
  live `report` on a Python test project shows 4 bodies / 1 operation (25%).
  Second follow-up: `heal --diff` gates Python behaviorally. `Adapter.diff_gate`
  is the capability table, `function_source`/`changed_functions`/
  `production_source`/`is_test_path` are neutral adapter accessors, and the
  Python suite is `python3 -B -m unittest discover` (`-B` prevents stale
  `__pycache__` after red-before restore). Falsifiers:
  `a_python_patch_is_written_after_green_and_red` and
  `a_python_test_only_patch_is_a_coverage_write`; `diff_write` 23 pass.
  Residual: Python whole-file `.py` writes remain syntax-only; Python
  optimizer has no deep rewrites beyond shared line laws.
- `[x]` **M11 — Bounded write follow-up and narrowed diff witnesses.** A
  dzog3d write took ~250s after the gate: `follow_up_for_edit` ran whole-file
  `optimize` on a 684 KB source, and `code_only` blanking / per-function
  `function_slice` re-masked the file quadratically. Fixes: batch
  `library_function_slices`/`test_function_slices` share one mask,
  `code_only` blanks in place, `doc_block_marks` walks back from the
  declaration, follow-up optimizes each changed function under a source
  budget, and derived Rust diff suites filter to changed `#[test]` functions
  (`changed_tests`). Falsifiers: `a_changed_test_is_named_and_a_changed_helper_is_not`,
  `a_changed_inline_test_narrows_the_derived_suite`, `diff_write` 24,
  `operations` 3, `mcp` 27; `rheo-host --lib update` 34; clippy clean.
- `[x]` **M12 — Python whole-file behavioral write gate.** Existing `.py`
  production writes now run changed-function detection, documented `Raises:`
  contract verdicts (`documented_contract_verdict`), the Python suite, and
  red-before; test-file writes are coverage; new files keep the syntax gate.
  The suite command falls back to the bare pytest-style function harness only
  when `unittest discover` finds zero tests; coverage receipts derive `kind`
  from the adapter. Falsifiers: `a_python_function_change_is_written_after_green_and_red`,
  `a_python_bare_test_function_is_a_witness`, `a_python_weak_test_is_refused`,
  `a_python_documented_raises_contract_is_checked_before_writing`;
  `content_gate` 19, `diff_write` 24, `preview` 11, `write_py_construct` 3,
  `rheo-host --lib update` 34; clippy clean. Residual: Python goal prose is
  not parsed for whole-file writes (only changed-function narrowing and
  `Raises:` contracts); new-file Python writes remain syntax-only.
- `[x]` **M13 — Optional suite override re-enabled with a 10s cancel.**
  `edit`/`change` accept optional `suite` (optional in both schemas), forward
  it as `--test --test-timeout-ms 10000` for patch and whole-file code writes,
  and use the derived covering command when omitted. An MCP write whose
  explicit suite exceeds 10s cancels the suite process group, still writes the
  file, and adds `WARNING: suite was cancelled after running for too long
  (10s timeout); the write was made to the file anyway, without suite
  verification.` to text and `structuredContent.warnings`. The witness records
  `before_timed_out`/`after_timed_out`; an explicit suite timeout skips the
  red/green refusal. Falsifiers: `mcp_write_forwards_a_suite_override`,
  `rheo_write_runs_a_suite_override`,
  `rheo_write_cancels_a_suite_over_ten_seconds_and_writes`,
  `a_suite_override_that_times_out_writes_with_a_warning`; `mcp` 28,
  `diff_write` 25, `content_gate` 19; clippy clean.
- `[x]` **M14 — Gate pipeline cleanup.** Replaced the positional suite/timeout
  arguments and duplicated timeout branches with `SuitePolicy`, `GateOptions`,
  `ContentHeal`/`DiffWrite` requests, and one `run_suite_verdict` helper
  returning `Passed`/`Cancelled`/`WeakOracle`/`Failed`; `Witness::timed_out()`
  is the one timeout query. Rust/Python content, coverage, and diff gates all
  share the runner and warning helper. Falsifiers unchanged: `mcp` 28,
  `diff_write` 25, `content_gate` 19, witness 9; clippy clean.
- `[x]` **M15 — Python docstring and goal polish.** `audit --docstring` blanks
  `Raises:` contract sections before the prose claim pass, preserving line
  numbers so a contract line is not reported as a generic claim. Goal checks
  now dispatch through the file's adapter (`function_source`, `function_line`,
  `explain`) and read Python docstrings via `doc_claim_for`; Python whole-file
  writes record/refuse an explicit contradicted goal. Falsifiers:
  `a_raises_section_is_a_contract_not_a_prose_claim`,
  `a_python_goal_is_checked_against_the_body`; `docstring` 3,
  `content_gate` 20; clippy clean.
- `[x]` **M16 — Language adapter minimization.**
  One adapter surface instead of `match language` ladders in the engine.
  - `[x]` Slice 1: `SyntaxSpec` table in `rheo-reason/src/line.rs` replaces
    per-language lexer conditionals; `rheo-host/model.rs` now uses shared
    `code_reader::function_source` (duplicate `function_slice` deleted).
    Falsifiers: `rheo-reason --lib line` 38; workspace builds; clippy clean.
  - `[x]` Slice 2: `CodeAdapter` trait in `rheo_reason::adapter` with
    per-language implementations in `rheo-rust`/`rheo-ts`/`rheo-py`/`rheo-wgsl`;
    `code_reader` delegates names, ranges, lines, docs, contract verdicts,
    signatures, bodies, test paths, changed tests, and explain through the
    trait (one `reader(language)` table). Shared `declaration_sentence`,
    `rust_function_range`, and `failure_call` keep declaration wording,
    duplicate-safe ranges, and propagation rules in one place. Ratchet still
    passes.
  - `[x]` Slice 3: optimizer/formatter/suite dispatch uses adapter
    capabilities (`OptimizeKind`, `formatter`, `test_command`); Python test
    harness moved to `rheo-py`; duplicate `model.rs` slice deleted.
  - `[x]` Slice 4: Rust/Python content and diff gates share `SuitePolicy`,
    `run_suite_verdict`, and the warning/receipt pipeline; a table-driven
    conformance test (`every_registered_adapter_answers_the_same_syntax_surface`)
    runs the common syntax surface across all registered adapters.
- `[x]` **M25 — Composite-frame false positives.** The contact-sheet detector
  now requires each non-separator seam to change at least 48% of the grid
  cells (55% for single-row/single-column strips) at >=10 luma, not just one
  sharp architectural edge. This stops normal game frames with strong vertical
  edges from being refused as 3x1/4x1 composites while retaining true 4x3, 4x2,
  and 2x2 contact-sheet refusals. Falsifiers:
  `a_scene_with_partial_vertical_edges_is_not_a_contact_sheet`,
  `composite_grid_detects_a_2x2_tiles_and_allows_a_2x1_strip`; `image::tests`
  21; live `/tmp/opencode/x6/rolegeom_3.{png,jpg}` and `_small.png` now assess
  (were 3x1); 2-frame pairs allowed; 4x3/4x2/2x2 sheets still refused.
- `[x]` **M24 — Abrupt scene-change timestamps in video review.** The existing
  native-frame 160x90 temporal scan now records global frame deltas and changed
  cell counts per transition, then flags a cut when mean delta is >=18/255,
  >=2.5x the other-transition median, >=75% of the 4x4 cells visibly change,
  and the delta is a local peak. `ffprobe` frame rate converts the transition
  to seconds; telemetry emits `Abrupt scene change at X.XXs (...)` and JSON
  exposes `temporal_scan.scene_changes` with `at_seconds`, frames, delta,
  baseline, ratio, and changed cells. No extra frame decode; video prompt asks
  the reviewer to verify the timestamp rather than call it style. Falsifiers:
  `temporal_scan_reports_an_abrupt_scene_change_at_seconds`,
  `temporal_scan_reports_a_static_clip_without_spikes`,
  `rheo_inspect_video_samples_a_short_clip_and_refuses_a_long_one`; live 4s
  120-frame red/blue cut detected at 2.00s, testsrc/testsrc2 clips had zero false
  positives, scan+CLI fake run 0.25–0.30s.
- `[x]` **M23 — Fast structural diff refusal and truthful hint.** `changed_functions` now reads one-pass adapter `function_slices` instead of rescanning the whole file per function name; Rust overrides it with `library_function_slices`, making top-level-change refusals linear instead of quadratic. The top-level production refusal `next` step now names consts/structs/derives instead of suggesting a test-only fix. Falsifiers: `a_top_level_const_change_is_not_a_function_target`,
  `a_structural_refusal_next_step_names_top_level_items`,
  `every_registered_adapter_answers_the_same_syntax_surface`; `diff_write` 26,
  `rheo-code` 134, content_gate 8, workspace clippy clean; 25k-line
  `room.rs` top-level const refusal measured 104s -> 0.56s.
- `[x]` **M22 — Two-pass sketchable image review.** One CLI/MCP `inspect_media`
  command runs two llama.cpp passes and merges one advisory response:
  - Description pass: sketchable scene paragraph (viewpoint/framing, focal
    point, depth layers, left/centre/right anchors, light, materials, palette),
    objects with labelled pixel boxes, and visual-language/vibe; no verdict or
    critical-defect prompt.
  - Review pass: direct `ANSWER:` first, source-fidelity `Unknown` when no
    reference is supplied, question-driven verdict labels, `ODDITIES`, focus
    checks, and the default critical review rule. Shared server runs the two
    passes concurrently on its two slots; one-shot CLI runs them sequentially.
  - Box validation converts consistent legacy normalized/y-first boxes to
    labelled pixels (including labelled 0..1000 boxes on large portrait
    frames) and reports the convention instead of false out-of-frame warnings.
    Image passes use a 2048-token output cap so detailed object inventories do
    not truncate the vibe paragraph; the description prompt asks for a vivid
    130-190-word connected scene paragraph (cat review generated 955 tokens,
    well under the cap).
  - OpenAI `/v1/chat/completions` image attachments (`image_url`,
    `input_image`, `image`, `file`/`input_file`) use the same `inspect-media`
    path and inherit for follow-ups.
  Falsifiers: `image::tests` 18 (sketchable scene/paragraph, dual prompt
  separation, normalized y-first and labelled portrait conversion, requested
  verdict labels, source-fidelity abstention), `image` 16 (dual-pass queue
  total 8/max 2), `mcp` 32, `serve` image attachment tests (`image_url`,
  `input_image`, `input_file` follow-up), workspace clippy clean; live
  1280x720 and 1181x1568 MCP reviews returned complete DESCRIPTION + REVIEW
  with converted boxes; live OpenAI `image_url` cat JPEG returned combined
  review with 13/13 boxes valid in ~10.7s; richer cat MCP review 12.4s
  (955 description tokens, 14/14 boxes), `VERDICT: CLEAN`.
- `[x]` **M21 — Insightful write reports across MCP and OpenAI.** Make every
  write/preview return actionable structure, not only text plus a receipt path.
  - `[x]` **1. Full write report.** Shared `write_report` builder adds
    `receipt_summary`, `oracle`, structured `warnings`, and hash-guarded `next`
    actions (`verify`, `undo`, `review`) to MCP write responses and CLI JSON.
  - `[x]` **2. Structured MCP preview.** MCP `change`/`edit` previews run the
    JSON gate and expose `changed_units`, `checks`, planned oracle/red,
    `diff_summary`, and report warnings/next without writing.
  - `[x]` **3. OpenAI write unification.** Expose a native `rheo_write` tool
    that runs the shared gate and returns the full report; keep natural
    language writes on the gate; harness `write`/`edit` tools are honored only
    for explicit calls (no silent double write), with tests.
  - `[x]` **4. Richer document feedback.** Doc writes return changed
    sections/claims, goal spans, skipped-claim rows, library conflict counts,
    verification command result, and follow-up hints for broken links, unparsed
    claims, duplicate headings, and stale anchors.
  - `[x]` **5. Richer code feedback.** Code writes report assert/compile red
    evidence, derived vs override test source, failing tests, witness outcome,
    coverage, changed function hashes, and verify/undo next actions.
  - `[x]` **6. Structured writes parity.** JSON/YAML writes emit `changed_units`
    for changed shape paths (`kind: "path"`), support path anchors in
    `expect_hashes`, and include the same report/plan summary.
  Falsifiers: `rheo-host` write_report 3, `mcp` 32, `operations` 3,
  `content_gate` 25, `structured_write` 7, `diff_write` 26, `serve` native
  write/policy tests and lib 52; workspace clippy clean.
- `[x]` **M20 — Unify code and prose edit gates.** Reduce dual write logic in
  `content_gate` around one transaction, one kind interface, one changed-unit
  model, one oracle runner, and one check/claim engine.
  - `[x]` **Slice 1 — one write transaction.** Shared plan-backed file commit
    and receipt writer for code, prose, structured, syntax-only, coverage, and
    diff writes; preview/write/backup/restore/receipt fields do not drift.
  - `[x]` **Slice 2 — gate kind interface.** Replace the extension ladder in
    `content_heal` with one classified `EditKind` surface that owns validation
    and gate dispatch.
  - `[x]` **Slice 3 — changed-unit/anchor model.** Shared `ChangedUnit` for
    functions, Markdown sections, and prose claims; emit `changed_units` in
    receipts/JSON; `expect_hashes` accepts `path#section` and
    `path:claim@line` beside `path:function`.
  - `[x]` **Slice 4 — one oracle runner.** Rename the suite policy/verdict to
    an oracle policy/verdict and use the same red/green/timed-out runner for
    code suites and explicit document/structured verification commands.
  - `[x]` **Slice 5 — shared claim/check engine.** Prose goals use the same
    `GoalCheck` projection as code; shared `GateCheck` rows and doc follow-up
    hints (broken links, unparsed claims) surface in MCP responses.
  Falsifiers: transaction/kind/unit/oracle/doc-goal tests in `content_gate`,
  `operations`, `mcp`, `structured_write`, `change_plan`, `diff_write`;
  `content_gate` 25, `mcp` 30, `operations` 3, `structured_write` 6,
  `change_plan` 2, `diff_write` 26; clippy clean.
- `[x]` **M19 — Rust red-before reverts whole production, not slices.** A
  struct/type field change plus a test using JSON-key checks produced a false
  compile-red because only changed functions were reverted, leaving after's
  new struct fields beside before's old struct literals. Rust red now uses the
  old production source (tests stripped) plus the new top-level `#[cfg(test)]`
  items; nested test items fall back to the function-slice path. Falsifiers:
  `a_struct_field_change_reverts_all_production_and_keeps_tests`,
  `a_struct_field_change_writes_after_an_assert_red`; `content_gate` 22,
  `diff_write` 26; clippy clean.
- `[x]` **M18 — MCP write timeout and duplicate-plan verify.** The explicit
  MCP write suite default is now 60s (1 minute) so Rust builds fit;
  `RHEO_MCP_SUITE_TIMEOUT_MS` overrides it. The cancellation warning and schema
  text say 60s. Identical consecutive plans share a plan hash; receipts no
  longer record a self-parent (`parent_plan_hash == plan_hash`), and
  verification ignores a legacy self-parent instead of reporting a parent
  cycle. Falsifiers: `rheo_write_cancels_a_suite_over_ten_seconds_and_writes`
  (override 1s), `mcp_write_forwards_a_suite_override`,
  `an_identical_replan_does_not_record_a_self_parent_cycle`.
- `[x]` **M17 — Rust/Python/TypeScript capability parity.** TypeScript now
  has `diff_gate: true`, a `node --test --test-reporter=tap` suite command, and
  the shared script content gate (whole-file existing writes, red-before,
  contracts/goals, receipts). Python has `Verb::Rebuild` with `rebuild_py`.
  Shared adapter methods now cover syntax checks, doc claims, and TS test
  commands; `script_content` serves Python and TypeScript uniformly. Project
  scans skip both `tmpagent` and `tmpagents` scratch trees. Falsifiers:
  `a_typescript_function_change_is_written_after_green_and_red`,
  `a_typescript_patch_is_written_after_green_and_red`,
  `a_python_function_rebuilds_its_own_body`; Rust/Python/TS live checks and
  suites green; clippy clean. Residual: Python optimizer depth is still shared
  line laws plus re-emission, not Rust's full transform suite.
- `[x]` **P0 — Prose write quality and library-conflict gate (checklist).**
  - `[x]` **P0.1** Bounded library-conflict law: candidate claims parsed with
    the same `read_document`/`signed_claim` reader; exact normalized
    subject/predicate/polarity/condition/modality compared against library
    passage claims, plus a bounded token-level negation fallback when the
    retrieved sentence names the subject and predicate (`non-commutative` /
    `not commutative`); conflicts refuse with candidate + library citations
    and next step; denominators report candidate claims, compared, conflicts,
    unknown (with a note when no subject/predicate match exists); no LLM/fuzzy
    verdict. Live global-library check now refuses `Clifford algebra is
    commutative.` citing Hiley p1; temp-library fixture and `prose_write_bank`
    also cover exact claim contradictions.
  - `[x]` **P0.2** Citation quality: `page_sentences` joins wrapped/hyphenated
    lines, splits complete sentences, drops bibliography-like and lowercase
    OCR fragments; title/first-line query replaces whole-body query; batch
    `passages_for_many` syncs/loads the ledger once; citations stay capped.
    Unit test `a_library_passage_is_a_complete_sentence_not_a_bibliography_or_hyphen_fragment`.
  - `[x]` **P0.3** Informative markdown write: unified diff in preview/write;
    `claims: N parsed, M skipped`; internal contradictions with candidate
    line quotes + `next`; library comparison denominators; refusal cites both
    candidate and library spans; JSON carries `diff`, `claims`,
    `library_comparison`, `library`; markdown optimize follow-up is skipped.
  - `[x]` **P0.4** `intent` remains free-text metadata; `goal` remains the
    checked claim/mechanism grammar with clear rejection reason and schema
    examples; no auto-claim conversion; no-goal doc-unread line suppressed.
  - `[x]` **P0.5** Prose write bank (`tests/prose_write_bank.rs`) covers
    library-supported, internal contradiction, library contradiction, and
    unknown rows; asserts denominators, citations, diff, and no write on
    preview. Live Clifford preview measured ~6–8s per cold MCP call on the
    158MB ledger (down from 10–15s after single-load batching; residual is
    ledger load/BM25). Falsifiers: library-conflict row fails if check is
    no-op; supported row verifies equal normalized claim is not refused.
    Subagent Cliffords: valid paper wrote with citations/diff/denominators;
    false `Clifford algebra is commutative.` now refuses with Hiley p1
    citation and `library comparison: 1 candidate claims, 1 compared, 1
    conflicts, 0 unknown`; skipped lines show line/reason/text; long/truncated
    fragments and bibliography lines dropped. Recorded in
    `docs/experiments/2026-12-17-mcp-codegen-workflow.md`.
  - Final: rebuild and restart MCP + OpenAI service; record live checks.

## V2 — Order of orders

> Grounded in Bohm & Hiley, *The Undivided Universe* §3.2, §15.3–15.13.
> Decision: [`docs/decisions/0226-order-of-orders.md`](./docs/decisions/0226-order-of-orders.md).

- `[x]` **V2.0 — One distinction grid, one join law, one global lattice.**
  Every distinction IR lowers to `order::DistinctionGrid`: a rooted,
  prefix-closed `path -> (label, contact)` tree with chain-keyed atoms.
  `order::{highest, build_lattice}` owns the n-ary fold, exact unfold check,
  atom-support selection, frontier/refusal, cover edges, levels and digest.
  `FormSpec`, `CoreIR` and `Rule` are thin adapters; `cluster_arms` and
  `RuleLgg` delegate to the one n-ary fold (`generalize_all`). `FormCatalog::
  {order_lattice, connect}` exposes the catalog as one order and answers
  `Found` / `Frontier` / `Refused`; `Enfolded::uncovered` names every member a
  connector omits. Fixed: rule metavariables can no longer capture a source
  variable named `g0`; `HigherForm::unfold` restores parent `scope`, and a
  derived `HigherForm` carries `Inferred`/`Hypothetical` tier (never
  `Observed`); malformed grids refuse by member and reason.
  Falsifier: `cargo test -p rheo-reason --lib` (`order`, `higher_form`,
  `anti_unify`, `rule_lgg`, `form_spec`); a broken prefix-closed grid,
  lossy unfold, or shared child under differing roots must refuse/fail.
- `[x]` **V2.1 — Lattice as one ledger projection.** The `order-lattice` holon
  layer (`order:{digest}`, node/edge/height/refusal counters, maximal nodes)
  is appended with all other projections, included in the unified
  `rheo-holomovement/v2` digest, and verified on load; a stale or disagreeing
  order projection refuses by layer name. Maximal connectors are re-enfolded
  as `derived:order-lattice` `Distinction` events with `Inferred`/`Hypothetical`
  tier; a missing connector or promoted tier refuses on replay; removing layer
  files rebuilds the same order digest from the ledger. Falsifiers:
  `form_model::tests::{unified_holomovement_digest_covers_forms_and_domain_and_rejects_stale_projections,ledger_reconstructs_every_layer_and_carries_provenanced_distinction_events}`;
  `rheo-cli --test holomovement` expects `order-lattice` in the trained ledger.
- `[x]` **V2.2 — Connect query surface.** `rheo model connect <form>...
  [--json]` and MCP `rheo_connect` share `rheo_host::form_order::
  connect_report`, returning `Found` / `Frontier` / `Refused` with common
  core, difference table, parent bindings (provenance, scope, tier), uncovered
  members, order digest/height, snapshot digests and an active-information
  receipt (`not_selected` without a consumer; V2.4 adds ranking). Form ids and
  keys both resolve; unknown targets refuse by name. Falsifiers:
  `form_order::tests::*`; `rheo-serve --lib` `connect_tool_*` and
  `tools_list_*`; `rheo-cli --test holomovement
  model_connect_reports_found_refusal_and_text`.
- `[x]` **V2.3 — Body-level join and scope intersection.** `BodySkeleton`
  generalizes `FormBody` position-wise into common parts plus explicit body
  variables; unfold reconstructs each parent body exactly (not copied). Body
  content joins the grid as a contact, so a shared member/field alone can
  connect forms; a changed body difference changes the reconstructed key.
  Scope intersection unions exclusions and combines falsifiers; a parent
  exclusion naming another parent is a `ScopeConflict` and the order returns
  `Refusal::Conflict`. Falsifiers: five `higher_form::tests::*` body/scope
  tests; `form_order` JSON reports body/scope/conflict fields.
- `[x]` **V2.4 — Counterfactual active-information ranking.** `ActiveInformationGraph::
  {enfold_connector, counterfactual_connector}` re-projects a consumer with a
  connector organizing its covered parents' artifacts and compares
  baseline/counterfactual artifact digests; changed artifacts are named,
  unchanged is `advisory`, no consumer is `not_selected`.
  `rheo_host::form_order::OrderConsumer::{Plan, Answer, Test}` and
  `connect_report_for_consumer` rank connectors against the plan artifact
  graph or the answer/test participation artifact projection. CLI
  `--plan|--answer|--test REQUEST` and MCP `rheo_connect` `consumer` report
  the selected consumer, causal/advisory receipt and changed artifacts.
  Falsifiers:
  `holomovement::tests::connector_counterfactual_ranks_by_changed_artifacts_not_coverage`,
  `form_order::tests::{connect_ranks_connectors_by_plan_counterfactual,answer_and_test_consumers_rank_connectors_by_their_artifact_projection}`,
  CLI/MCP connect tests.
- `[x]` **V2.5 — Explicit higher-order forms.** `HigherForm` is a `Distinction`
  over its common-core grid; recursive `HigherOrderForm` (levels 2, 3, …)
  joins same-level children and records grid-atom differences-of-differences.
  `MAX_ORDER_LEVEL = 4`; a join beyond it refuses as `FuelExhausted`, never
  silently truncates. `MovementField::insert_second_order` requires child
  connectors, so lower feedback retracts through the hierarchy. Falsifiers:
  `higher_form::tests::{first_order_connectors_enfold_into_a_second_order_form,higher_orders_recursively_join_to_level_three,the_order_level_cap_refuses_with_fuel_exhausted}`,
  `holomovement::tests::second_order_form_requires_child_connectors_and_retracts_with_them`.
- `[x]` **V2.6 — Whitepaper architecture and philosophy.** Whitepaper §3
  states the process/order/active-information philosophy; §5 adds the order
  core architecture (one distinction grid, one join law, body/scope, recursive
  higher orders, counterfactual receipt, query surface); §9 records the
  ledger projections and consumer counterfactual; §13 adds one-order and
  counterfactual guarantees and falsifiers. Falsifier: every V2 test named in
  the whitepaper §13 map remains green.

## V3 — Connector application and output witness

- `[x]` **V3.0 — A higher connector changes emitted plan output.**
  `rheo_reason::order_plan::apply_connector` applies a highest connector to a
  `ProgramPlan` only when at least one covered parent is active, the connector
  is in scope, and the plan has a matched core form; it emits a replayable
  `order_contract(program,<connector>)` Horn law as a causal `order`
  `LearnedContribution` with a `test` witness. `replay_source` (generated
  code) and `plan_output_digest` (plan fingerprint + replay contract) change;
  a no-active-parent/out-of-scope/already-emitted connector is advisory with
  equal before/after digests. The plan consumer in `form_order` ranks by real
  plan output digest; V3.5 replaces the answer/test participation projection
  with real answer envelope and `TestReport` digests. Falsifiers:
  `order_plan::tests::{applying_a_highest_connector_emits_a_replayed_order_contract,a_connector_over_inactive_parents_is_advisory}`,
  `form_order::tests::{connect_ranks_connectors_by_plan_counterfactual,applying_an_active_connector_changes_assembled_program_source}`
  assert changed `order_contract` artifacts and emitted `src/main.rs`, plus
  CLI/MCP connect tests.
- `[x]` **V3.1 — Cross-IR order: prose `Spec`/`Effect` ↔ Rust `CoreIR`.**
  `crates/rheo-reason/src/cross_order.rs` adds `CrossMember::{Spec, Core}` and
  `CrossForm` over the one `DistinctionGrid`: a prose spec lowers through
  `body_from_spec().lower()` to the same structural body grid as a Rust
  `CoreIR` body and also carries effect atoms for spec-only differences.
  `order::highest` finds their common form, unfolds each member by key, and
  refuses unrelated claims/bodies as `NoCommonForm`. Falsifiers:
  `cross_order::tests::{a_prose_spec_and_a_rust_body_join_on_one_grid,an_unrelated_body_is_refused_across_irs}`.
- `[x]` **V2.7 — Persist/expose bounded higher-order forms.**
  `higher_orders_of_catalog` groups forms by first provenance source, joins
  each group's maximal connectors through `maximal_higher_orders` level by
  level (blocked by `MAX_ORDER_LEVEL`), and exposes `higher_orders` on
  `CompiledModelSnapshot`. A `higher-orders` holon projection (digest, count,
  max level, items) joins `order-lattice` in the unified
  `rheo-holomovement/v3` digest; `verify_holon_projections` refuses stale
  higher-orders projections and missing/promoted derived higher-order
  `Distinction` events; `append_holon_projections` re-enfolds them with
  `derived:order-lattice` tier. `rheo model movement` reports `order_digest`,
  `order_height`, `first_order_connectors`, `higher_orders`,
  `higher_order_max_level`, and `higher_order_digest`. Falsifiers:
  `higher_form::tests::catalog_higher_orders_join_local_provenance_orders`,
  `form_model::tests::{unified_holomovement_digest_covers_forms_and_domain_and_rejects_stale_projections,ledger_reconstructs_every_layer_and_carries_provenanced_distinction_events}`,
  `rheo-cli --test holomovement`.
- `[x]` **V3.2 — Natural order questions through `rheo ask`.**
  `ask` recognizes `what connects X and Y`, `what do X and Y have in common /
  share`, `how are X and Y connected / related`, `what differs between X and
  Y` and sibling shapes; resolves catalog forms from names/aliases
  (`game loop` → `game_loop`) without raw form IDs; answers `Found`/`Frontier`
  with common core, differences, and parent provenance, or refuses an unknown
  name with candidate forms. Order questions need no source attachment and
  `--json` emits an `order_answered` envelope; unresolved non-catalog
  commonality questions fall through to the library. Falsifiers:
  `rheo-cli --test holomovement ask_answers_order_questions_without_form_ids`
  (cited answer, relation wording, JSON envelope, unknown-name refusal).
- `[x]` **V3.3 — Order-guided generation.**
  `order_plan::apply_active_order` selects the highest connector over the
  plan's active forms (participation plus matched core forms) and applies each
  causal connector through `apply_connector`, emitting replayable
  `order_contract(program,<connector>)` learned laws and listing
  `order_contract:<connector>` in derived output. Advisory connectors leave the
  plan and output digest unchanged. `rheo-code::generator` and
  `rheo-cli::code_prompts::assemble_request_program` apply this in the normal
  generation path. Falsifiers:
  `order_plan::tests::active_order_applies_connectors_to_a_normal_plan`,
  `generator::tests::a_maze_feature_emits_the_active_order_contract`; generated
  `cargo test` passes with the replayed contract.
- `[x]` **V3.4 — Cross-IR prose ↔ code through `rheo ask`.**
  `ask` parses cross-form questions (`does <sentence> share a form with
  <body|file>` and `what form connects <sentence> and <body>`), lowers a Rust
  function body and a prose mechanism sentence to `CrossMember::{Spec, Core}`,
  and answers with the common `CrossForm`, a `file:function` line citation, and
  common/difference counts, or a named refusal (`missing_code_body`,
  `unknown_code_body`, `unknown_function`, `unparsed_prose_claim`,
  `no_common_form`). Falsifiers:
  `rheo-cli --test holomovement ask_answers_cross_ir_questions_with_citations_and_refusals`.
- `[x]` **V3.5 — Real answer envelope and `TestReport` digests.**
  `connect_report_for_consumer` ranks the answer consumer by the actual
  `rheo_effect::Envelope` digest built from active form answer projections and
  an applied connector row, and the test consumer by assembling the
  connector-applied plan, running its real `TestPlan` through `TestRunner`, and
  digesting the resulting `TestReport` including `law_replay`. Advisory
  connectors leave both digests unchanged. Falsifiers:
  `form_order::tests::answer_and_test_consumers_rank_connectors_by_real_artifact_digests`;
  `rheo-cli --test holomovement model_connect_reports_found_refusal_and_text`
  asserts causal changed artifacts for `--answer` and `--test`.
- `[x]` **Library/order scope, how-to fallback, odd portal mazes, terminal polish (2026-12-19).**
  `parse_options` treats an order question as source-free only when
  `resolve_order_question` resolves it, and `scope_paths` rejects empty tags;
  `comparison_terms` recognizes relation/similarities shapes, so a liver/kidney
  question stays in one selected book instead of comparing all 28. A how-to code
  request with no attested listing in candidate books falls through from the
  action planner to the library reader; `passages_for` admits a two-term
  cross-domain floor and filters untitled incidental matches, returning cited
  passages from multiple books or "passages, not a procedure". `apply_lattice`
  keeps the last row and `enclosure_house` centers odd widths, so 19x21 portal
  mazes solve. Terminal render templates honor `NO_COLOR` plain output,
  `role_render` shows lives, learned-template atom emission dedupes the default
  window rule, `LAYOUT_SYMMETRIC` is test-only, `TestRunner` clears host
  `NO_COLOR` unless a case sets it, and multi-anchor features whose anchors each
  resolve uniquely review `implemented`. A prompt naming an existing file stays
  on the document route rather than the prompt-only logic binder, and typed
  `function named ...` authoring stays with the function construct. Falsifiers:
  `rheo-cli --test cli a_how_to_question_without_a_code_listing_answers_from_the_library`,
  `a_term_comparison_question_stays_in_the_selected_library_book`,
  `how_to_answer_cites_passages_from_multiple_books`;
  `rheo-cli --bin rheo feature_review::tests::a_feature_naming_several_tested_bodies_is_implemented`;
  `rheo-reason --lib spatial::tests::portal_maze_solves_odd_boards_without_losing_the_last_lattice_row`;
  `rheo-code --lib assemble::tests::learned_template_composition_changes_game_and_cli_without_raw_source`;
  MCP 19x21 maze writes with 12 passing tests, zero warnings, and `NO_COLOR=1`
  output carrying zero escape bytes.
- `[x]` **V3.6 — Multi-book evidence composition.**
  `library_evidence` plans declared aspects for an implicit-library how-to:
  concept, procedure, and one implementation per named language. Each aspect
  reuses `passages_for_scoped` over the same BM25 ledger, scoping implementation
  passages to title-matching language books and concept passages to the rest;
  rows are marked `Observed`, partial evidence names missing aspects (for
  example `no attested Rust procedure`), and all-missing evidence returns
  `unknown`/`no_attested_passage` with exit 1 instead of falling through to a
  guessed procedure. Output is capped per aspect and deduped by document/quote.
  `rheo ask` answers library how-tos before the command/code planners while
  explicit folders, files, scopes, workspace prompts, and `-p` code-example
  plans keep their routes. Prefix matching requires a four-letter stem to take
  an inflectional suffix, so `metal` no longer matches `met` in a Rust book.
  Falsifiers:
  `rheo-cli --bin rheo library_evidence::tests::a_language_how_to_splits_into_concept_and_implementation_aspects`,
  `library::tests::prefix_matching_does_not_stretch_short_terms`;
  `rheo-cli --test cli multi_book_evidence_names_a_missing_implementation_aspect`,
  `a_language_how_to_prefers_evidence_over_a_code_listing`,
  `all_missing_evidence_returns_unknown_with_named_aspects`,
  `a_term_comparison_question_stays_in_the_selected_library_book`.
  Real-library checks: Clifford/Rust cites two concept passages and names the
  missing Rust procedure; `remove rust from metal` and `bake bread in an oven`
  return named missing aspects; liver/kidney stays a single-book comparison.
- `[x]` **V3.7 — Outcome re-enfoldment across answers, documents, and code.**
  Grounded in *The Undivided Universe* §3.2 (active information), §15.11
  (two-way relations between implicate levels), §15.12 (subtle levels and
  recollection from the whole), and §15.13 (limited mirrors), the new
  `rheo-host::outcome` loop records one `Outcome` event per act in the shared
  learning ledger: request key, status, witness digest, snapshot and
  holomovement digests, active forms/keys, order connectors, changed artifact
  keys, and optional revision targets. Replays are idempotent; a failed
  outcome with a revision target re-enfolds `Feedback` through the same ledger,
  so later snapshots/plans retract the form and its dependents without a second
  store. `rheo ask` records envelope, text, refusal, and conjoined composite
  answer outcomes; `write_document` records document outcomes and names failed
  document forms as revision targets; `ChangePlan` writes record verified or
  restored code/fix/document outcomes from their receipts; `generate` records
  active forms, connectors, and test-report/receipt witnesses; direct builds
  record generator outcomes. `rheo model ledger` exposes `outcomes` and
  `rheo model movement` publishes outcome totals by act. Falsifiers:
  `rheo-host --lib outcome::tests::{outcomes_replay_idempotently_and_surface_in_movement,a_failed_outcome_re_envelops_feedback_and_retracts_dependents}`,
  `form_writing::tests::a_document_write_records_one_movement_outcome`;
  `rheo-cli --bin rheo plan::tests::one_change_plan_names_its_outcome_act_from_paths_and_oracle`;
  `rheo-cli --test outcome_loop a_code_edit_records_a_code_outcome_in_the_same_ledger`,
  `answer_document_and_generation_share_one_outcome_ledger`.
- `[x]` **V3.8 — One compound movement transaction.**
  Grounded in *The Undivided Universe* §15.12 (subtle levels survey and
  organize lower levels into a whole) and §15.13 (one bounded reflection
  contains the observer and its acts), `rheo-host::movement` owns a strict
  bounded grammar (max 8 typed steps: `answer`, `write`, `generate`, `fix`,
  `verify`; quoted payloads keep separators), a canonical plan digest, exact
  workspace transaction capture/restore (including `.rheo` receipts, removing
  files created by a failed transaction), and one `MovementReceipt` schema.
  `rheo move` and MCP `move` execute steps through the existing act gates in
  child processes with provisional ledger writes suppressed, attribute
  changed files per step, record one outcome per step plus a composite
  `movement` outcome with the plan digest and child event ids, keep child
  forms/connectors/witnesses, and re-enfold failed step revision targets as
  feedback before rollback. Replaying an unchanged applied plan returns the
  persisted receipt idempotently without appending ledger events; a changed
  workspace refuses `stale_plan`; a failure at any step restores the exact
  pre-plan tree byte-for-byte and publishes no applied movement receipt.
  Falsifiers:
  `rheo-host --lib movement::tests::{compound_grammar_covers_the_typed_steps_and_refuses_unknown_shapes,quoted_step_payloads_keep_semicolons_and_newlines,workspace_transaction_restores_modified_deleted_and_new_files_exactly}`;
  `rheo-cli --bin rheo movement::tests::{step_act_and_artifacts_are_deterministic,connector_and_revision_targets_are_extracted_from_child_json,failed_step_revision_targets_re_enfold_feedback_through_the_ledger}`;
  `rheo-cli --test movement compound_answer_write_generate_verify_is_one_transaction_and_one_outcome_chain`,
  `a_late_failure_restores_every_earlier_mutation_and_records_restored_outcomes`,
  `fix_step_repairs_the_reproduction_and_verifies_the_tree`,
  `an_unparsed_clause_refuses_before_any_write_or_receipt`.
- `[x]` **V3 user-testing fixes (2026-12-19).**
  Live OpenAI chat how-to questions now delegate to the CLI's cited
  multi-book evidence route instead of the action planner's code-example
  refusal; `write a hello world program in Rust` no longer fails with the
  cryptic `write <path>:<fn>` parser error but reaches the plan/router
  boundary; movement children keep content-gate plans, undo, and heal state
  under the movement root (`RHEO_MOVEMENT_ROOT`), clean movement-scoped
  plans/undo and empty `.rheo` directories on rollback, and read explicit
  write targets inside skipped snapshot directories without `stale_snapshot`;
  bare feature sentences in `generate ... into` route through the build
  request path; a named document clause drops its dangling locating
  preposition (`What is the lamp in notes.md?`); sandbox `XDG_CONFIG_HOME`
  points under `.rheo/xdg/config` so tool telemetry is not left as a project
  `.config` tree. Real-library service/CLI checks returned cited Clifford/Rust
  passages with the missing Rust procedure, handled liver/kidney term
  comparison in one book, delegated MCP `ask` and `move`, rolled back
  MCP/CLI movement failures byte-for-byte, and generated/fixed code in
  `tmpagent/`. Falsifiers:
  `rheo-serve --lib a_library_how_to_answers_with_cited_aspects_not_a_code_example_refusal`;
  `rheo-host --lib session::tests::an_explicit_write_target_inside_a_skipped_directory_still_reads`;
  `rheo-cli --bin rheo ask::tests::a_named_document_clause_leaves_no_dangling_preposition`,
  `movement::tests::step_act_and_artifacts_are_deterministic`;
  `rheo-cli --test movement generate_step_accepts_a_bare_feature_sentence_into_a_new_directory`,
  `sequential_prose_writes_roll_back_exactly_on_a_late_failure`.

- `[x]` **V3.9 — Codegen fidelity, learned-model safety, and acceptance plans.**
  Added `rheo-code::fidelity` preflight/program checks used by `generate` and
  `ask build`: unsupported domain nouns (`chess`, `sudoku`), AI/opponent policy,
  conditional gates, snake obstacles, HTTP storage/redirects and multi-route
  requests, and acceptance code identifiers that the generated program does not
  expose now return named gaps before writing. `rheo-code::acceptance` builds
  deterministic process `TestPlan`s for HTTP, line-count, word-count/counts,
  task-list, neighbour-count, retry, and board backends; feature acceptance rows
  are pinned as plan citations and receipts carry plan/report digests.
  Learned law matching skips inert rules whose body predicates have no plan
  facts, and learned spatial overrides are limited to spatial game surfaces and
  fall back to the base layout when no composition solves the board. Evidence:
  URL/AI/anchor feature docs refuse with zero files and named reasons; supported
  HTTP/lines/words/counts/todo/retry/neighbours/board writes run their
  acceptance plans and match; `ask build` and `generate` build neighbours and
  retry with the default model tree; chess/sudoku produce named domain refusals.
  Falsifiers:
  `rheo-code --lib generator::tests::{unsupported_feature_clauses_refuse_before_generation,an_acceptance_identifier_that_is_not_generated_is_a_gap,application_features_carry_acceptance_backed_test_plans}`;
  `rheo-code --test application_plan learned_role_laws_do_not_break_template_free_application_plans`;
  `rheo-reason --lib learned::tests::inapplicable_learned_laws_do_not_break_template_free_application_plans`,
  `learned_spatial_and_guarded_forms_drive_layout_and_modes`;
  `rheo-cli --test generate generate_refuses_unsupported_feature_claims_without_writing`,
  `generate_writes_application_feature_with_acceptance_test_plan`.

- `[x]` **V3.10 — Unknown answers request a document gap fill.** The OpenAI
  service appends a concrete next step whenever a chat answer is `unknown:`
  (or a direct answer carries `status: unknown`): without an attachment it asks
  the user to provide a document covering the topic (attach it to the chat or
  add it to the library) and ask again; with a provided document it says that
  document does not cover the topic and asks for another. Streaming and JSON
  direct answers carry the same guidance; known answers are unchanged.
  Falsifiers:
  `rheo-serve --lib tests::an_unknown_answer_asks_for_a_document_to_fill_the_gap`;
  `rheo-serve --test serve an_unknown_topic_asks_for_a_document_to_fill_the_gap`;
  live OpenAI chat unknown query returns the original `unknown:` plus the
  document-gap request (JSON and SSE), while a cited liver/kidney answer has no
  gap hint.
