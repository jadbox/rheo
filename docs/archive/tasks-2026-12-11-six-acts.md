# Tasks — Rheo, the Language Derivation Engine

> **Keep this file under 1000 lines.** An index, not a ledger. The integration
> ledger (I0–I6, the six-step run, the discourse seed) is archived at
> [`2026-12-11`](./docs/archive/tasks-2026-12-11.md); the measurement narrative
> stays in [`tasks.md`](../../tasks.md).
>
> **The category.** Rheo is a **Language Derivation Engine (LDE)**: a partial
> function from a prompt to `(answer, support, status)` over one attested
> complex of prose and code. It predicts the derivation, not the token. No
> language model is in the answer path.
>
> **The six acts.** Observe, verify, compact, summarize, heal, generate. One
> engine, one epistemic contract: every claim a span, every inference labelled,
> every act a witness, every unanswered question a named refusal.
>
> **Gate.** `RHEO_REQUIRE_INPUTS=1 cargo test --workspace`, plus
> `cargo clippy --workspace --all-targets`, from a clean checkout (AGENTS.md
> rule 14). Format by explicit `-p` list, never `cargo fmt --all`.
>
> **Legend.** `[x]` landed with a test and a gate, or a measured boundary;
> `[~]` a first slice landed, the rest open; `[ ]` open.

## The contract

- **Answer:** `A(prompt) = (answer, support, status)`, with `status ∈
  {proved, hypothetical, refused}`.
- **Support:** spans, premises, a proof, an oracle verdict, or a ledger diff.
  An answer without support is a hypothesis.
- **Refusal:** `Unknown` names the missing link and one typed next step. A
  prompt outside the declared domain is refused, not guessed.
- **Witness:** a cut, a rewrite, a repair, or a generation is lawful only with
  its witness (a zero-diff re-read, a green suite, a compiled differential, a
  red→green covering test, a paired `Spec`/`Body` key).

## The six acts

### O1 Observe — [x]
**Goal.** Read prose and code into one attested complex: claims, laws, events,
numbers, definitions, arguments, contracts, surfaces, spans. Unparsed input is
kept and labelled, never paraphrased into a fact.
**Landed.** The one census fact (`rheo-census`); the CLI surface (literal, Go
`Flags()`, clap derive, short/long, foreign, `MarkHidden`); the HTTP route
mount graph; the discourse graph (`rheo_read::discourse`, `rheo-discourse`) with
definition, argument, contrast, example, question, claim; **paragraph-window
arguments and contrasts** (a conclusion cue pairs with the previous sentence in
the paragraph); `we call` naming; the minimality rule for a contrast (the
shortest that names both); **the OpenAI service route** for an attached text
(`/v1/chat/completions` -> `rheo_read::discourse`, non-refusal only; the
resource report is the fallback); **the JSON envelope** for a discourse answer
(`response_format: json_object` -> `{status, kind, answer, cites}`); **the
session source law** (a single saved document is inherited for a discourse
follow-up only when the graph answers from it, and a single saved **code**
document when the prompt names one of its functions; a stale upload is not; an
absent session id is a stable fingerprint of the first user message, and two
auto sessions do not share documents); **the attached code reader**
(`explain`/`describe`/`audit` over an uploaded code document, cited by the
attachment's name and declaration line, not the scratch path; `check
<attachment>:<fn>` runs the CLI's contract checker in the scratch crate and
rewrites the cite). Sixteen discourse tests; the demo is
[`docs/experiments/2026-12-11-lde-demo.md`](./docs/experiments/2026-12-11-lde-demo.md).
**Named target [x].** The service removes the document target before the
discourse query: `@docs/a.md what is x?` asks about x; an `@path` and a bare
path are both read, and the file's own contrast/definition answers with its
cite. Text mode returns passages; JSON mode returns `{status, kind, answer,
cites}`. Test: `a_named_document_is_removed_from_the_discourse_question`;
`rheo-serve` 51 + 56.
**Subject appositive [x].** The claim reader strips a comma-delimited subject
appositive before the copula and before a content matrix verb: `The implicate
order, a holistic order, is universal` reads `implicate order is universal`;
`The implicate order, a holistic order, unfolds the whole` reads `implicate
order | whole`. The appositive is a modifier, not part of the subject or a
second claim. A coordinated subject is not this shape (the matrix verb after
the second comma is the guard). Tests:
`a_subject_appositive_is_not_part_of_the_subject`,
`a_non_copular_subject_appositive_is_not_part_of_the_subject`; `rheo-read` lib
268; `compact_render` 48; holdouts green.
**Glossary table row [x].** A glossary/definition row (a tab, or the
`has_table_layout` column gap) is a structural `table row` skip, not a claim:
`implicate order\tan unbroken wholeness` yields no claim and a `table row`
skip. The query reader uses the one table-layout law. Test:
`a_glossary_table_row_is_a_skip_not_a_claim`; `rheo-read` lib 268;
`compact_render` 48; holdouts green.
**Rust verb surface [x].** A public Rust function's name verb is its promise;
the body explanation is its realization. A mismatch is a two-citation
`contradicted` row: `pub fn add_item(...)` with a `len` body is `lib.rs:1` vs
`lib.rs:2` (`promises add; the body is read`). A local accumulator (`get_total`
summing values) is a reduce, not an add, and is coherent. `report` uses the
rows for `.rs` files. Tests:
`a_public_function_verb_and_body_are_two_citations`,
`a_coherent_verb_and_body_have_no_finding`; `rheo-code` 74; `rheo-rust` lib
156; `rheo-read` lib 268; `rheo-cli` 115.
**TS/Go adapters are on hold**: do not extend them; the focus is human language
+ Rust.
**Acceptance.** A held-out text answers `define`, `compare`, `why`, `example`,
and retrieval with exact cites, or refuses; a codebase reports its surface with
two citations per row.
**Falsifier.** An invented quote; a clause without a span; a sentence outside
the fragment paraphrased as a fact.

### V1 Verify — [x]
**Goal.** Judge support: contracts, contradictions, certificates, reference
oracles, surface ledgers. A finding cites both sides; a satisfied pair is a
proof, not silence.
**Landed.** `check` verifies `.rheom` without re-running the closure; the
two-citation `IllogicalityReceipt`; the contract checker; the reference verdict
(`cargo dead_code`, import census, name census); the behavior-oracle gate on
every cut write; the surface `coherent`/`hidden`/`mount`/`missing`/`foreign`.
**LSP reference oracle [x].** The Rust oracle asks rust-analyzer for a
function's references and returns the shared `ReferenceVerdict`: `Live` with
the reference cites, `Dead` with zero-reference evidence, or `Unknown` with a
named reason when the server is absent. `audit --dead-code` prints the verdict
receipt; the name scan is the labelled fallback, never a dead guess. Tests:
`a_missing_lsp_is_an_unknown_reference_verdict` (always) and
`the_lsp_reference_verdict_names_a_dead_function`
(`RHEO_LIVE_TESTS=1`; rust-analyzer 1.100.0).
**Cut certificate [x].** A recorded cut is a JSON certificate: `kind`, the
removed and retained `source:line name` spans with their exact text, the
oracle, the suite, the reduction, and a digest over every field. `check cut
<cert.json>` replays it: the digest must match, the oracle/suite must be
named, the removed span must be absent, and the retained span present — the
cut detector, LSP, and suite are not re-run. A changed record is `Tampered`, a
changed source `Stale`, a missing oracle/suite `Refused`. Tests:
`a_post_cut_certificate_replays_without_rerunning_the_cut`,
`a_changed_record_is_tampered_and_a_changed_source_is_stale`,
`a_recorded_cut_replays_and_tampering_goes_stale`.
**Surface classes [x].** The code surface binder returns two-citation
receipts: `contradicted` (a promise plus a refusal realization), `duplicate`
(two non-refusal realizations for one key), and `inert` (a key binding to an
undeclared target, with the declaration scope as the second cite). A repeated
guide promise is one atom with many spans, not a finding. `rheo-lint --routes`
prints the bind findings. Test: `the_surface_classes_are_two_citation_receipts`.
**Surface findings in report [x].** `report <dir>` prints `surface findings:`
rows: `contradicted` (a guide promise + a refusal realization), `duplicate`
(two realizations for one key; a repeated guide promise is one atom with many
spans), and `inert` (a key binding + the declaration scope that lacks its
target). A realization cite is the file line, and a test fixture's `fn run()`
string is not a CLI. Each row names both cites; the JSON report carries
`surface_findings.rows`. Test: `report_names_the_surface_findings`;
`report_verb` 5.
**Holdouts [x].** The frozen prose holdout (admitted 4, 1 contradiction,
digest `295153ca1271d509`), the cross-domain prose holdout (admitted 8,
entailed 2, 1 contradiction, digest `af91c32310ba28d3`), and the Rust/TS/Python
code holdouts pin their measurements; a drift fails until deliberately
recorded. Tests: `frozen_holdout`, `frozen_cross_domain`, `code_holdout` (3
languages).
**Next.** `go list` is on hold with the Go adapter.
**Acceptance.** A cut or rewrite carries the oracle verdict; a cut with no
oracle refuses; a finding cites two spans.
**Falsifier.** A refusal reported as a finding; a certificate that verifies
without its shape or obligation.

### C1 Compact — [x]
**Goal.** The interior is removed only when the surface and the ledger are
unchanged. The artifact is logic, code, or prose; the act is one.
**Landed.** The proof-carrying cut: cockpit `qoder_native_profile.rs`, 227
lines, **100%**, 6 compiler dead items, suite green before/after; the TS
duplicate interior (`daysBetween` 3→1); the span cut (40/40 sound, mean 8.18%);
the condensation (60.2% on the Undivided book, labelled lossy).
**Single-project 49% cut [x].** `tmpagent/six-step-red`: the duplicate
`total_duplicate` (report row: retained `total`, suite `cargo test -p
six-step-red`) plus the LSP-dead `unused`/`orphan` and the duplicate test;
**25 of 51 source lines (49.0%)** removed as one contiguous block. The cut
certificate `cut.json` replays verified (removed block absent, `total`
retained, oracle/suite/digest); the suite is 2 green; the post-cut report is 2
operations / 100%, 0 duplicates, 0 cuts; the LSP is 0 unreferenced. The
two-citation defect is the report row (removed/retained) and the LSP dead
receipt (definition + oracle).
**Cut ledger [x].** `report` prints one `cuts:` row per redundant duplicate
body: the removed `file:line name`, the retained `file:line name`, the oracle
requirement (`a covering test names the retained owner`), the suite
(`cargo test -p <crate>`), and the measured lines/chars. The JSON `cuts` block
carries the same rows. Test: `report_names_the_cut_ledger`; the report writes
nothing.
**Prose cut ledger [x].** For each top-level `.md`/`.txt` document, `report`
compacts it read-only and emits a row: the first semantic cut's sentence/page
(`p2 [duplicate] "..."`), the retained first page (`p1`), the zero-diff render
oracle (`invariance.sound`), and the total characters removed. A layout-only
document retains `layout`. The JSON `prose_cuts` block carries the same rows.
Test: `report_names_the_prose_cut_ledger`.
**Lossless ceiling [x].** The lossless span cut is bounded by the layout
causes: the whitepaper safe causes **27,800 / 312,384 = 8.90%**; the 40-doc gold
mean **8.18%**; the aggressive all-unparsed ceiling **17.37%**; the candidate
class (26.74%) is kept by rule 29. A ≥40% lossless render is **refused** by
decision 0191; the 60.2% reading condensation is labelled lossy. The
core-coverage target replaces the ratio. Tests: the span cut 40/40 sound;
`compact_render` 44.
**Next.** The core-coverage target (a direction, not a pass/fail).
**TS/Go are on hold**: the Rust file-level cut is the proof; a prose cut is the
next target.
**Acceptance.** A cut names both citations, the oracle, the suite, and the
measured reduction; a live target refuses.
**Falsifier.** A cut without the oracle or the suite; a dead target invented; a
condensation called lossless.

### S1 Summarize — [x]
**Goal.** The essential form is projected from attested spans. The lossless
render is the invariance witness; the reading condensation is a labelled lossy
artifact, never called sound.
**Landed.** The reading render keeps paragraphs, headings, and antecedents
(60.2% on the Undivided book, sound); the cited essence returns the source's
own sentences; the comparison is the contrast that names both sides (the
definitions are the fallback); the why identity projects the question's
candidate declaratives to the engine's `Spec` and matches the conclusion's
span-free `Spec` key, with the syntactic sequence as the fallback, and cites
the premise and conclusion; the
six-question gold set (definition, comparison, argument, example, refusal,
retrieval; every quote a substring; expected cites) is 6/6; the book-scale
gold over *The Undivided Universe* is 4/4 (definition, comparison, passage,
refusal), with wrapped OCR hyphens joined as layout. The
measured demo is
[`docs/experiments/2026-12-11-lde-demo.md`](./docs/experiments/2026-12-11-lde-demo.md):
a cited definition (`undivided.md:19`), a cited contrast (`:534`), a cited
passage (`:337`), and a refusal.
**Spec identity [x].** `why_targets` moves the leading auxiliary after each
subject boundary; each candidate is projected with `project_prose`, and the
conclusion's span-free `Spec` key is the match; the syntactic sequence is the
fallback. Test: `the_why_identity_uses_the_engine_spec`.
**Minimality [x].** A comparison whose contrast names both sides is the contrast
alone; the definitions are the fallback. A retrieval is one passage, preferring
a definition or contrast over a bare claim, then the shortest. Tests:
`a_comparison_uses_the_contrast_that_names_both`,
`a_retrieval_is_the_shortest_supporting_passage`; the gold comparison cites one
line.
**Service book gold [x].** The same four questions over
`/v1/chat/completions` with the 655-line section attached inline: definition,
minimal comparison, passage, and refusal, each with `undivided.md:` citations
(the refusal has none); the comparison in JSON mode returns
`{status: supported, kind: comparison, answer, cites}`. Tests:
`the_undivided_book_answers_through_the_service`,
`the_book_gold_has_a_json_envelope`.
**Codegen route [x].** The service previews `add a function named ... to
<path>` and applies it with `and overwrite`; the envelope carries the crate
suite (the behavior oracle) and `check` on the generated body is exact. A chat
`update function ...` is the read-only proposal; `... and overwrite` applies it
with the suite and restores a red one. Tests:
`a_codegen_request_previews_and_applies_with_the_service_root`,
`an_update_with_overwrite_runs_the_suite_and_restores_a_red_one`.
**Service why gold [x].** A why-question over an attached text projects its
candidate declaratives to the engine's `Spec` and cites the argument's
sentence. Test:
`an_attached_text_answers_a_why_question_by_the_spec_identity`. The engine's
paired table is **32 + 1 state**, 18 operations covered, 7 named gaps
(`rheo-rust` paired_spec).
**Service report [x].** `report [<dir>]` over `/v1/chat/completions`
delegates the CLI's read-only inventory under the root; the JSON mode carries
`cuts` and `prose_cuts`, the text mode the rendered report. Test:
`the_service_reports_the_prose_cut_ledger`.
**Clean comparison envelope [x].** A term comparison over the library in JSON
mode returns `{status, kind: comparison, answer, cites, source}`, not the
reader's wire envelope; the text mode returns the cited passages. Test:
`a_reader_envelope_view_is_the_clean_chat_answer`.
**General Spec key [x].** `Spec::key()` is the ordered effects, every
source-shape field, no span; the claim sentence is provenance. The real
production `rheo-host/src/docdrift.rs::attestation_rows` (a map+reduce) and the
authored mapped-sum claim share one `Spec` key and one `Body` key; moving the
span does not change the key. Tests:
`a_real_function_and_an_authored_claim_share_the_spec_key`,
`a_spec_key_is_the_effects_without_the_span`.
**Real guard pair [x].** The real `rheo-library/src/ops.rs:avgdl_drift`
(`if stored <= 0.0 { return 1.0; } ...`) and a state claim
(`returns 1.0 when stored <= 0.0`) canonicalize to the same guard. The full
and the code `retif` + `return` are one **Body operation**: `Body::key` folds a
first `ReturnIf` plus its tail to `ValueReturn` (key-only; the emitted body
keeps the guard form, like the integer-literal key law). The **Spec** sentences
keep their own forms; a 20-case differential is the value witness. Tests:
`a_real_guard_body_and_a_state_claim_share_the_guard`,
`a_conditional_value_and_a_guard_return_share_the_key_only`; paired spec **7**
tests.
**Real filter_map pair [x].** The real `rheo-read/src/exclusive.rs:discover`
is a nested filter_map; the AST lens (`core_ast::body_from_ast`) reads it, and
an independently authored claim (`keeps each sentence in ... when ... is
present, mapping it to ...`) shares one `Body` key. This is the second real
production body beyond the mapped sum (the first is `attestation_rows`); the
sentence reader still sees the loop, so the AST lens is the code projection.
Test: `a_real_filter_map_and_an_authored_claim_share_the_body_key`;
`paired_spec` 7 tests.
**General operation pairing [x].** The paired table is **32 equal, 0
mismatches**, covering **18 accepted operations**: `argmin`, `dedup`,
`digit_count`, `empty_default`, `fallback`, `filter_join`, `first`,
`first_index`, `group_by`, `join`, `last_segment`, `list_join`, `quantify`,
`quotient_remainder`, `reduce`, `render`, `transform`, `utf8_slice`. Seven
accepted operations are **named gaps** with their reason: `fold_by` and
`recover` have no Rust writer; `path_tail`, `guarded_join`, and `json_pairs`
are not declared for Rust; `scan` is a statement run whose oracle is the
compiled test; `filter_map`'s sentence reader sees the nested loop as a loop
and the AST lens pairs it in
`a_real_filter_map_and_an_authored_claim_share_the_body_key`. The test fails on
an accepted operation that is neither paired nor named, and on a named gap that
has closed. New rows: `transform`, `render`, `first_index`, `list_join` (literal),
`fallback`, `empty_default`, `utf8_slice`, `last_segment`. The `filter_map`
gap's AST witness is the separate real-body test, not a table row. The
`last_segment` row uses the `/` separator form; the writer's `['/', '\']`
spelling is a named lexer gap (`function_body` reports `unclosed block`).
Tests: `a_paired_sentence_and_body_share_one_key`; `paired_spec` 7 tests.
**Next.** A new accepted operation arrives with its pair or a named gap.
**Acceptance.** A summary has zero unsupported claims; every quote is a
substring of the source; a refusal names what the text does not state.
**Falsifier.** A paraphrase presented as a quote; a summary that loses a claim
or a number and is called sound.

### H1 Heal — [x]
**Goal.** The minimal repair, with a red→green covering test. A fix without a
test is refused; a red suite restores the source.
**Landed.** The glow inert binding (`main.go:486`) red→green with
`binding_test.go`; the whitepaper `--rebuild` drift (1 missing → 0); the UTF-8
reader panic (red before, report completes after); the `rheo-lint --fix` gate;
the service codegen apply runs the crate suite, refuses a failing covering
test, and restores the source; a chat `update function ...` is the read-only
proposal, and `... and overwrite` applies it with the suite. Test:
`an_update_with_overwrite_runs_the_suite_and_restores_a_red_one`.
**Repair ledger [x].** `repair_ledger::check` re-reads every frozen path and
digest before building the `repair/v1` ledger (red/green/edit digests, frozen
covering test, undo plan, live witness); a changed frozen covering test
refuses by name. The six-step repair shape is the frozen `tests/sums.rs` (red
7 vs 6, the fold edit, green suite); the measured CLI path is
`fix_requires_a_red_reproduction_and_keeps_only_a_green_patch` (receipt names
the frozen test; a changed frozen test fails) and
`fix_refuses_a_candidate_that_edits_a_frozen_path`. Tests:
`a_frozen_covering_test_is_a_digest_commitment`, the live/weak/tamper tests;
the `fix` suite 17.
**Single-project six-step [x].** `tmpagent/six-step-red` (Rust lib + README):
- Observe: `report` -> guide `README.md`, 2 bodies / 1 operation, 0 duplicate,
  prose cut 1 (65 chars, duplicate gate sentence, zero-diff sound).
- Verify: `check src/lib.rs:total` exact; `audit --dead-code` LSP proves
  `unused` dead (0 references from rust-analyzer).
- Compact: `simplify src/lib.rs` -> already canonical (the red function is
  canonical; the repair is Heal).
- Summarize: `rheo-discourse README "What is the gate?"` -> definition at
  `README.md:3`.
- Heal: red `sums` (`left 7, right 6`) -> `update function total ... to return
  the sum of xs` -> fold; suite 1 green.
- Generate: `add count_values ...` -> function + derived test; `cargo check`
  and behavior ok; final suite 2 green.
The crate and prose are one project; the fixture is local (gitignored).
**>25% proved cut [x].** The same fixture: the report's duplicate row
(`total_duplicate`, retained `total`) and the LSP dead `unused`/`orphan` are
two-citation defects; the removed block (duplicate function + test + dead
functions) is **25 of 51 lines (49.0%)**. `cut.json` replays verified; the
suite is 2 green; the post-cut report/LSP are clean. See C1.
**Platform-gated dead body [x].** A private `#[cfg(...)]` function is
`Unknown` for deadness, never a candidate: the LSP list excludes it and the
audit prints `N cfg-gated function(s) are Unknown (platform-specific; not
called dead)`. `#[cfg(test)]` is the test boundary. Fixture:
`#[cfg(target_os = "macos")] fn mac_only` + `fn plain` -> 2 functions, 1
candidate (`plain`), 1 cfg-gated Unknown. Test:
`a_platform_gated_body_is_not_dead`.
**Real product repair [x].** The real miniflux app (copy at
`/tmp/opencode/miniflux-product`; the original `tmpagent/miniflux` is untouched)
had a latent contract bug: `internal/googlereader/item.go:parseItemIDsFromRequest`
read `r.Form` without parsing it. The covering test
`TestParseItemIDsFromRequestParsesTheForm` (frozen
`internal/googlereader/item_test.go`) was red (`googlereader: no items
requested`); the attested `find_parse_form` law inserted `_ = r.ParseForm()` at
`item.go:51`; the package suite passed. The `repair/v1` receipt: `changed: 1
(item.go:51)`, `frozen: 1 (item_test.go, digest 87b865528a41374c)`, `tests:
passed`, `live: red before; mutant killed`, `unknown: none`. Two citations: the
frozen covering test and the body. The Go adapter is on hold; this is the
existing attested law on a real Go product, not a new Go law.
**Next.** No open repair; a new fix still needs its two citations and a
red→green covering test.
**Acceptance.** A repair names the two citations, the covering test, the
red-before state, and the green-after suite.
**Falsifier.** A fix with no covering test; a repair that reverts silently; a
per-ecosystem receipt called the claim.

### G1 Generate — [x]
**Goal.** The inverse: a claim lowers to the same `Spec` a body projects to;
the writer reads the `Spec`, not a cue table.
**Landed.** The `sum of <field>` route (SQL `SUM(w) AS total`) and its seeded
witness; the composed spec synthesis (Rust); the snake/wc builders.
**Codegen certificate [x].** The service chat previews the generated body and
test; `and overwrite` applies it, the crate suite is the behavior oracle, and
`check` on the generated body is exact. Test:
`a_codegen_request_previews_and_applies_with_the_service_root`.
**Route Spec key [x].** `rheo-lint --ts-prose-spec` prints the compiled route
spec; the prose clause and the synthesized SQL body share the key
`sum|tiles|page_id|w`. Test:
`a_prose_sum_clause_and_its_route_share_the_spec_key`.
**Composed route [x].** A two-operation clause (`returns the number of tiles and
the sum of w for the tiles on the page`) compiles to `kind: composed` with a
count+sum operation list, synthesizes `SELECT COUNT(*) AS count, SUM(w) AS
total ...`, and a witness expecting `{count: 2, total: 5}`. The route key is
`composed|count+sum|tiles|page_id|w`. Test:
`a_composed_prose_clause_synthesizes_count_and_sum`.
**Spec refusal [x].** A clause outside the fragment (`returns the average of
w`) refuses by name (`the clause needs an operation: ...`), emits no route, and
names the supported operations; the refusal is a boundary, not a guess. Test:
`a_spec_outside_the_fragment_refuses_by_name`; `rheo-lint` 35.
**Quantifier, first, and group-by synthesis [x].** The `any` (`has_positive`),
`all` (`all_positive`), `first` (`first_positive`), and `group_by`
(`group_by_parity`) requests write the function and a derived covering test;
the new-file construct and the existing-file LSP splice both carry it. The
applied `tmpagent/g1-any` existing `src/lib.rs` (the `group_by` shape) is 2
tests green. The group_by test is a **property** over `[0..=7]`: every input
appears exactly once (the flattened buckets sorted equal the inputs) and each
bucket key is the key expression evaluated on the value; the empty map is
empty. The property is key-general, not parity-specific: `x % 2`, `x % 3`, and
`x / 10` all derive `assert_eq!(key, value <key>)`. Tests:
`a_group_by_property_follows_a_non_parity_key` (unit and the end-to-end
`write_rs` add, the fixture crate green). The generated bodies are the
paired `quantify_any`, `quantify_all`, `first_positive`, and
`group_by_parity` rows (`paired_spec` **32 + 1 state**, 7 tests, 7 named gaps). The
`first` writer's by-reference closure is `|&x| *x > 0`; the old `|x| *x > 0`
did not compile, and the G1 compile gate caught it. The `group_by` shape added
the Rust writer (`BTreeMap` bucket fold), the inverse reader (`groups each
...`), the `render_prose` clause, and the `groups` request cue. Tests:
`a_quantifier_writes_its_covering_test`,
`a_quantifier_in_an_existing_file_splices_its_test`,
`an_all_quantifier_writes_its_covering_test`,
`an_all_quantifier_in_an_existing_file_splices_its_test`,
`a_first_shape_writes_its_covering_test`,
`a_first_shape_in_an_existing_file_splices_its_test`,
`a_group_by_shape_writes_its_covering_test`,
`a_group_by_shape_in_an_existing_file_splices_its_test`,
`a_group_by_property_follows_a_non_parity_key`; `rheo-cli` write_rs 20.
**Dedup shape [x].** The `dedup` request (`keeps the first occurrence of each
`x` in `xs``) writes `pub fn dedup(xs: &[i64]) -> Vec<i64>` with a `BTreeSet`
guard and a first-occurrence output, plus a derived property test (the expected
list is built by the same first-occurrence rule; the empty slice is empty). The
inverse reader (`dedup_body`) states the sentence, so the generated body
re-reads and certifies. Tests: `a_dedup_shape_writes_its_covering_test`,
`a_dedup_shape_in_an_existing_file_splices_its_test`; `paired_spec` 32;
`rheo-rust` lib 158; `write_rs` 20.
**Next.** A composite request (two shapes).
**Acceptance.** A spec-to-body test with the project's suite; a paired
body/spec key; a refusal where the spec is outside the fragment.
**Falsifier.** The generator invents a body; the cue table is the authority.

## The enablers

- **One complex.** `CoreIR` (Atom, App, Let, Branch, Fold, Loop, Seq, Law) is
  the lowered term; `Spec`/`Effect`/`Span` is the shared contract. The census
  fact is one type (`rheo-census`). The adapters are lexers, block splitters,
  and statement tables; the law lives in the engine.
- **One oracle.** The behavior oracle (a named suite) and the reference verdict
  (compiler deadness, import census, name census) are the same cut gate. The
  differential oracle (`rustc`/`node`) is the rewrite gate. An LSP/`go list`
  oracle is the next extension.
- **One surface.** Promises from the guide, realizations from the code,
  tombstones from maintained hidden markers; `coherent`, `hidden`, `mount`,
  `missing`, `foreign`. Two citations per row or a refusal.
- **One ledger.** `report` is the read-only inventory: bodies, operations,
  duplicates, contracts, surface, cuts, discourse. The six-step held-out ledger
  is the demo.

## The measured state (2026-12-11)

- **Surface:** glow `6 documented · 6 implemented · 0 missing · 5 hidden`;
  cockpit `6 · 5 · 0 missing · 1 foreign · 0 hidden`; etymology `91 routes · 3
  coherent · 88 hidden · 1 mount · 0 missing`.
- **Cut:** cockpit `qoder_native_profile.rs` 227 lines, **100%**, 6 compiler
  dead items, suite green before/after; `report` lists the duplicate cut rows
  with both spans, the oracle, the suite, and the reduction, and the prose rows
  with the cut page, retained page, zero-diff oracle, and chars removed.
- **Repair:** glow `main.go:486` inert binding, red→green; whitepaper
  `--rebuild` 1 missing → 0.
- **Summarize:** the discourse graph, **16** hermetic tests, 268 `rheo-read` lib
  tests; the LDE demo (definition, contrast, passage, refusal) over a 655-line
  Undivided section and `docs/philosophy.md`; an attached code document's
  `explain`/`audit` and its contract `check` with `name:line` cites; the codegen
  add preview/apply and the suite-gated update.
- **Tests:** `rheo-reason` lib 754; `rheo-rust` 60 suites (lib 158; paired spec **32 + 1
  state**, **7** tests); `rheo-host` surface 6; `rheo-cli` green (115 bin, report 5, cut certificate 1, fix 17, write_rs 20); `rheo-read`
  268 lib; `rheo-serve` 51 lib + 56 integration; `rheo-lint` 35;
  `rheo-code` 74. The round-trip sentence-loss ratchet is **29** (baseline 25
  plus the named `codegen_text`, `conclusion_cue`, `contrast_cue`,
  `reader_envelope_view`; `wrong = 0`).
- **The six-step:** the historical run is a composite (glow repair, cockpit
  cut, etymology routes). The focused composite is now **one project**,
  `tmpagent/six-step-red`: a Rust lib + README; observe/report, verify/check +
  LSP dead code, compact/simplify, summarize/definition, heal (red 7 vs 6 ->
  fold, suite green), generate (`count_values` + test, suite 2). The
  >25% proved cut is now the same fixture: 25 of 51 lines (49.0%) removed
  with a two-citation report/LSP defect and a verified cut certificate; the
  cockpit 100% cut remains the separate historical receipt.

## The open decisions

1. **The six-step condition — met on the focused single project.** The
   focused single project is `tmpagent/six-step-red` (Rust lib + README): the
   six acts run, the red→green heal is recorded, and the same fixture has the
   **49.0%** proved cut with a two-citation report/LSP defect and a verified
   cut certificate. The cockpit 100% cut stays a separate historical receipt;
   the surface map is the report's 2/2 operation ledger, not a CLI flag map.
2. **TS/Go — on hold (decided).** The focus is human language + Rust. The
   adapters remain; do not extend them. The file-level TS/Go cut target is
   deferred.
3. **The rename — local done; remote pending.** The local repository is
   `rheo-lde`; the project is `Rheo`; the category is LDE. Decision 0211 records
   it. The GitHub remote is still `jadbox/rheo-llm`: rename it on GitHub, then
   `git remote set-url origin https://github.com/jadbox/rheo-lde.git`.
