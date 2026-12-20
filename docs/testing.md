# Testing plan

**Status:** v0.1 (2026-11-21). Start synthetic; add books when the flat reasoner
is exact; add the ZIM only for scale. A corpus never becomes a gate by being
large.

## Principles

1. **Synthetic first.** A hand-written program with a known closure isolates the
   engine from the translator.
2. **Two error budgets.** Translator precision/recall and engine accuracy are
   measured separately and multiplied. Never report one number for both.
3. **Closure, not anecdotes.** The gold set is a set of derivable atoms, not a
   list of impressive answers.
4. **Provenance is part of the answer.** An answer without a span or a checking
   certificate fails.
5. **Abstention is a result.** `Unknown` with the missing atom is correct when
   the premise is absent; it is not a failure to hide.
6. **Store corpora outside the repo.** PDFs, OCR text, ZIM files, and `.rheom`
   models are local and git-ignored.
7. **OCR is not truth.** `scripts/pdf-to-text.sh` extracts a text layer or OCRs
   an image-only scan with Tesseract and page markers. Every gold record still
   cites the page span and is checked against the image before it enters a gate.

**Derived lexicons are local user data.** The only committed translator
lexicon is the hand-authored `corpora/lexicon/argument.lex`. HTML5, Hiley,
Dzogchen, and Rust-ownership lexicons live under
`${RHEO_LEXICON_DIR:-${XDG_CONFIG_HOME:-$HOME/.config}/rheo-llm/lexicons}`.
Their tests are behind the `derived-lexicons` feature:

```bash
scripts/install-lexicons.sh
scripts/install-golds.sh
cargo test -p rheo-reason --features derived-lexicons
cargo test -p rheo-cli --features derived-lexicons --test ask
cargo test -p rheo-read --features derived-gold
```

Book-derived gold data lives under `tests/golds/untracked/` (git-ignored);
`scripts/install-golds.sh` links it back into the test paths.

The links created by the script are git-ignored. A clean checkout runs the
engine tests without them.

## Tier 0 — unit and integration (now)

```bash
cargo test
# A gate run: a missing corpus is a failure, not a skip.
RHEO_REQUIRE_INPUTS=1 cargo test --workspace
```

Gold tests skip when a local corpus, lexicon, or book is absent, so a green
suite can mean "nothing ran" on a fresh checkout. `RHEO_REQUIRE_INPUTS=1` turns
each missing input into a failure via `tests/environment.rs` and
`rheo-read/tests/environment.rs`. Use it for every gate run and in CI.

Covers: parse/refuse, grounding, canonical keys, tier join, contradiction,
interval intersection and containment, term graph, proof render/verify, closure,
determinism, CLI exit codes, `--as-of`, `audit`, `.rheom` round-trip/check, JSON
output, typed `EngineError` display/conversion, and the benchmark harness.

A gate is a test with a recorded number. The current count is maintained in
[`tasks.md`](../tasks.md) §Evidence log; this plan records gates, not a second
ledger.

## Iteration profile (2026-12-10, warm, lld)

Measured on this workstation; a scan running in parallel inflates these by a
few seconds.

| phase | time |
|---|---|
| scoped `rheo-reason --lib` compile+link after one source touch | **2.6 s** |
| scoped run (747 tests) | **4.3 s** |
| no-op warm compile | 0.03 s |
| `cargo build -p rheo-cli` | 1.9 s |
| workspace test build/link (456 targets) | **24.7 s** |
| full gate, total | ~3:46 (run ~3:20 sequential) |
| `scripts/test_parallel.py` (build + parallel run) | **~43 s** |
| `target/` | 27 G (incremental 5.2 G) |

Policy: the **scoped loop** (~7 s) is the edit loop; `test_parallel.py` (~43 s)
is the whole-tree check; the full gate is for cross-crate refactors and
releases. The `report` scan (~4 min) is a separate bottleneck (LSP references
per contract node), not a test; treat a scan as a scheduled measurement, not an
edit-loop step.

## ProofWriter adapter and self-dogfood suite

The local-frame ProofWriter adapter reads local JSONL records without embedding
a corpus, including translation-style `translation.en`/`translation.ro`
records and theory/question/answer/proof objects. Each record is mapped
through the first-order local-frame reader; a certificate carries spans,
frames, reading provenance, missing links, and the official proof text.
Certificate replay re-evaluates the example and checks every atom/guard
frame/span path. Negation-as-failure gold proofs (where a `naf` step assumes an
unproved negative fact) are classified separately; Rheo keeps its open-world
semantics by default. `--closed-world` evaluates under an explicit, labelled,
consistency-checked hypothetical completion of unproved negative rule
conditions (never promoted to an observed fact); assumptions are selected only
when the premises plus prior assumptions plus the negation stay satisfiable, so
interacting negative rules cannot create an inconsistent hypothesis.
Certificates replay the hypothetical assumptions.

```bash
cargo run -p rheo-reason --bin rheo-proofwriter -- /path/to/proofwriter.jsonl
cargo run -p rheo-reason --bin rheo-proofwriter -- --closed-world /path/to/proofwriter.jsonl
cargo test -p rheo-reason --lib proofwriter
```

The order-field carrier (`rheo-reason::field`) stores one content-addressed
`Cell` per distinction, merges repeated support spans on one form, lowers to
the shared rooted `DistinctionGrid`, and replays an append-only
`Observe`/`Admit`/`Retract` movement. `Outcome` formula readings store these
cells and project `Spec` from them; `field::tests::*` and
`first_order::tests::formula_readings_are_field_cells_projected_to_specs`
cover the carrier and projection.

MCP `ask`/`review` missing explicit paths now refuse by name before any implicit
library lookup (no stderr `library:` side effect); `rheo-cli --test mcp` is
**34/34**. The generated Pac-Man fixture now asserts its current contract and
learned-replay test modules (`rheo-cli --test generate` **9/9**). V8 adds the
shared `ArgumentLexicon` (`rheo-reason::argument`) used by the propositional
and first-order readers, plus learned-rewrite surfaces for prose `Spec`
projection and codegen feature specs. The cross-surface fixture
`rheo-cli --test field_laws` checks question answering, prose-to-Spec, and
feature-to-`GeneratedProgram` through one law field and retraction. V8.5
treats a spaced possessive as an apostrophe inside quoted clauses and breaks
glossary attestation ties by attested clause length (`rheo-reason --lib
propositional` **21 passed**; JustLogic **1040/1050**, FOLIO **101/204**).

V6 adds explicit field projections for `Spec`/`CoreIR`/`Complex`/`ProofGraph`/
`Outcome` (`rheo-reason::field_views`) and host `OutcomeRecord`/`LearningLedger`
(`rheo-host::field_view`), replayable bounded tableau trace steps in the same
`Witness`, learned rewrite proposals gated by `Field::propose_law` (advisory
when unused, `retract_law` on falsification), the general `A or, if not, then B`
conditional-disjunction law, and a full local JustLogic runner:
`cargo run -p rheo-reason --bin rheo-justlogic -- benchmarks/justlogic/dataset/validate_dataset.csv`.
The adapter measures after the answer and never embeds a corpus or vocabulary.
Propositional boundary laws (apostrophe/quote handling, quoted consequent in
comma conditionals, and correlative `either ... or` matching across nested
`either`) are covered by `propositional` tests; the full JustLogic validation
currently measures **1037/1050 correct, 4 wrong definite (all same-proposition
generator artifacts), 2 wrong uncertain, 7 refused**; nested same-quote claim
boundaries, content `then`, internal sentence periods, and whole-argument
glossary disambiguation are covered by `propositional` tests.

V5 adds the field witness/law counterfactual path: `field::tests::*` cover
support merging, append-only replay, qualifier-sensitive grids, law masking as
one `CounterfactualReceipt`, and sealed `Witness` replay;
`first_order::tests::{relative_guard_is_an_admitted_field_law_and_masks_causally,truth_wrappers_are_table_driven_and_admitted_laws}`
cover admitted enfoldment cells, causal law masking, and table-driven sentence
wrappers; `cross_ledger::tests::cross_ledger_nodes_and_witness_project_from_one_field`
covers field-projected nodes/sources and certificate witness replay.

First-order relative clauses use one guard law: a relative predicate is
admitted only when it is subject-relative (`animals that are extinct`) and its
guard composes with the object's class guard; explicit-subject/object-gap
relatives (`books that John wrote`) refuse with `object relative clause is
outside the fragment`. Reduced `to be <participle>` relatives keep `to` in the
predicate key so they do not collapse into the plain participle. First-order
tests cover guard composition and the named refusal.

The self-dogfood suite runs Rheo over its own docs and Rust source: quotes are
checked against the live files, evaluated with reading/frame provenance, an
attested own-prose query refusal is checked, own Rust functions are explained
deterministically with source spans, and CLI JSON provenance/active-rules/
missing-links are checked end to end. A constructor-ablation test proves every
frame constructor is causally active by comparing reading digests with the
constructor disabled. The cross-projection ledger test feeds own prose readings/
specs and own code explanations/`CoreIR`/contracts into one graph: natural
`Outcome` claims lower automatically to canonical `Spec` effects
(`Outcome::claim_specs`) with frame words, arguments, polarity, guards, and
spans; whole premise/query readings lower through `Outcome::argument_specs`
with quantifier/connective markers, `binders`/`form` fields, guards, and
separate ambiguous-reading forms (never collapsed); lexical-only overlap
refuses `no_lawful_connector`; one-sided distinctions refuse
`missing_prose_support`/`missing_code_support`; incompatible canonical forms
preserve the named `cross_order` refusal (`order_refused`); multiple lawful
connectors return an `ambiguous_connector` frontier naming the competing
connectors; and a lawful own mechanism/code pair answers only through the
shared `cross_order` connector with a replayable certificate carrying the
connector atoms, typed edges, source spans, and source digests. Certificates
replay through `query_claim_distinction`/`replay_claim`. The causal
active-information gate routes the same bounded query through a real
`rheo_effect::Envelope` carrying the connector, derivation path, and source
spans/digests; masking the selected connector changes the envelope digest
(`causal`), masking an unused connector leaves it unchanged (`advisory`), and
`replay_cross_answer` rejects stale digests or tampered receipts.

```bash
cargo test -p rheo-cli --test self_dogfood
```

## OpenAI service probe

[`scripts/openai-probe.py`](../scripts/openai-probe.py) is the reusable smoke
probe for a running `rheo serve` (`--base-url`, `--timeout`, `--case`, `--json`,
`--skip-slow`). It covers exact math, JSON directives, probability, linear
algebra, soft assertions, writing (including the kidney library answer and shell
regression), profile, and attachments with explicit expectations.

## Prompt bank (hard cases)

[`docs/prompt-bank.tsv`](./prompt-bank.tsv) holds prompts that stress code
construction, literature retrieval, and the answer surface; run them against a
live service with `scripts/prompt-bank.sh`. `pass` rows are commitments; `probe`
rows expose the known gaps and report `GAP`/`FIXED`. The design notes are in
[`docs/prompt-bank.md`](./prompt-bank.md). The committed rows are also a gate:
`crates/rheo-host/tests/prompt_bank.rs` drives `Host::plan` and `form::select`
under `RHEO_REQUIRE_INPUTS=1`, so a regression fails `cargo test` without a
service. A plan report also carries a `PlanCertificate` (source hash + page and
quote per step); `PlanCertificate::check` verifies it. The held-out set
`docs/prompt-bank-heldout.tsv` measures transfer; it is not a gate yet.

## Tier 1 — synthetic gold programs (now, growing)

`tests/gold/*.rhl` — hand-written programs with `query` lines. Each program has
a companion `*.expected` file listing the expected answer and tier per query.

Minimum set:

| Fixture | What it proves |
|---|---|
| `sign.rhl` | Two-premise join, observed→inferred. |
| `contradiction.rhl` | The two sides never merge. |
| `unknown.rhl` | A missing premise names the missing atom. |
| `recursive.rhl` | A transitive closure terminates and is exact. |
| `cycle.rhl` | A cyclic rule set reaches a fixpoint. |
| `alias.rhl` | Entity merge is idempotent and order-independent (R2). |
| `temporal.rhl` (`examples/temporal.rhl`, `tests/temporal.rs`) | `unsigned` → `signed` is an interval boundary, not a contradiction; derived facts inherit the intersection (R3). |
| `tests/scale.rs` | 10k shallow ingest/query gate; 1k/10k two-body joins; open-query p95. |
| `tests/query.rs` | Open-query bindings, constant binding, negative atom, tier. |
| `tests/compaction.rs` | Synthetic paraphrase corpus; closure hash equal with compaction on/off; fact/rule/body/clause ratios. |
| `tests/html5_compaction.rs` | Real-text HTML5 `<a>` paraphrase corpus; state/pointwise equal to raw and base; 2 subsumed rules; ratios. |
| `tests/aliases.rs` | No-alias/self-alias identity, direct-program equivalence, merge-order independence, rule constants, audit provenance, and sort-aware rejection/merge. |
| `tests/subsumption.rs` | Pointwise closure equality, exact interval divergence, span retention, incomparable-rule control. |
| `tests/retraction.rs` | Predicate-local rederive: from-scratch state/pointwise/proof equality, only-support removal, CLI span retraction, 100 retractions on 10k (p95 gate). |
| `tests/branch.rs` | Branch-vs-rebuild hash equality, base immutability, Observed non-downgrade, branch retraction, and the lazy `BranchView`: affected-predicate closure, unaffected fast path, one-shot materialization, transitive downstream predicates. |
| `tests/branch_shared.rs` | R3.2b shared pages (7 tests): 60 fresh-atom branches vs full rebuild, certificate verify/render, base proof reuse, fallback for duplicate assumptions, open query, contradiction, nested branch, upgrade/alternate roots with `.rheom`, and retraction/negation fallbacks. |
| `tests/branch_random.rs` | Randomized differential gate: 60 generated programs, 1,732 ground answers, four discourse points, open queries, shared/fallback hashes and certificates. |
| `tests/translator.rs` | 300-record translator gold: P/R/F1, exact paraphrase invariance, definition sensitivity, undefined/ambiguous refusal, span resolution, and engine oracle accuracy. |
| `tests/heldout_translator.rs` | R6.1 dev/held-out split: held-out P/R/F1, 57/57 refusals, 70/70 spans, 15 paraphrase groups, definition sensitivity, engine oracle. |
| `tests/open_translator.rs` | R6.2 deterministic proposer + definitional gate: 12/12 uncovered records exact, 5/5 undefined refusals, 45/45 held-out refusals, gate precision/recall, 106/106 spans. |
| `tests/model_proposer.rs` | R6.2 frozen Qwen3VL-8B proposals under the same gate: 12/12 proposal recall, 12/12 accepted, 0 false, 12/12 exact, full held-out 68/68 and 45/45. |
| `tests/translator_admission.rs` | Translator admission: candidates are `Hypothesized` with `Lexicon` or `Definitional` basis; `admit` discharges the gate; unsupported proposals refuse `GateRefused`; accepted clauses are `Observed`; direct translation still returns `Clauses` (4 tests). |
| `tests/argument.rs` | Argument seed: 32 facts, 3 rules, 21 queries over claim, reason, scope, omission, and refutation; provisional/definitive scope do not collide; `empty(room)` and `!empty(room)` are both `Unknown`; prasaṅga is `refutes`, not strong negation; scope projection requires `holds`. |
| `tests/argument_translator.rs` | Argument translator gold: 37 records (32 positive, 5 refusals), exact 32/32, P=R=F1=1.0000, spans 32/32; section split dev 19/19 and held-out 13/13; end-to-end engine 21/21 from 32 admitted clauses. |
| `tests/dzogchen_introduction.rs` | Dzogchen Introduction engine oracle: 46 facts, 3 rules, 21 queries over sutra/tantra scope, four distinctions, prasanga refutation, and omission; 10 observed, 6 inferred, 5 unknown, 0 contradictions, 49/49 page spans. |
| `tests/dzogchen_translator.rs` | Dzogchen Introduction translator gold: 51 records (46 positive, 5 refusals), exact 46/46, P=R=F1=1.0000, spans 46/46, basis 46/46; page split dev 31/31 and held-out 15/15; end-to-end engine 21/21 from 46 admitted clauses. |
| `tests/dzogchen_continuum.rs` | Dzogchen continuum engine oracle: 47 facts, 3 rules, 22 queries over basis/path/result, the two stages, outer/inner scope, prasanga refutation, and omission; 11 observed, 5 inferred, 6 unknown, 0 contradictions, 50/50 page spans. |
| `tests/dzogchen_continuum_translator.rs` | Dzogchen continuum translator gold: 52 records (47 positive, 5 refusals), exact 47/47, P=R=F1=1.0000, spans 47/47, basis 47/47; page split dev 35/35 and held-out 12/12; end-to-end engine 22/22 from 47 admitted clauses. |
| `tests/dzogchen_outer_inner.rs` | Dzogchen outer/inner engine oracle: 44 facts, 3 rules, 22 queries over the three outer tantras, outer/inner two-truth and two-stage distinctions, scope, prasanga refutation, and omission; 9 observed, 6 inferred, 7 unknown, 0 contradictions, 47/47 page spans. |
| `tests/dzogchen_outer_inner_translator.rs` | Dzogchen outer/inner translator gold: 49 records (44 positive, 5 refusals), exact 44/44, P=R=F1=1.0000, spans 44/44, basis 44/44; page split dev 10/10 and held-out 34/34; end-to-end engine 22/22 from 44 admitted clauses. |
| `tests/dzogchen_inner.rs` | Dzogchen three-inner-tantras engine oracle: 45 facts, 3 rules, 22 queries over Mahayoga/Anuyoga/Atiyoga, the two stages, the nine subdivisions, scope, prasanga refutation, and omission; 11 observed, 5 inferred, 6 unknown, 0 contradictions, 48/48 page spans. |
| `tests/dzogchen_inner_translator.rs` | Dzogchen three-inner-tantras translator gold: 50 records (45 positive, 5 refusals), exact 45/45, P=R=F1=1.0000, spans 45/45, basis 45/45; page split dev 42/42 and held-out 3/3; end-to-end engine 22/22 from 45 admitted clauses. |
| `tests/dzogchen_mengagde.rs` | Dzogchen Mengagde engine oracle: 39 facts, 3 rules, 22 queries over Thregchod/Thodgal, effort/effortlessness, essence/innermost scope, prasanga refutation, and omission; 11 observed, 5 inferred, 6 unknown, 0 contradictions, 42/42 page spans. |
| `tests/dzogchen_mengagde_translator.rs` | Dzogchen Mengagde translator gold: 44 records (39 positive, 5 refusals), exact 39/39, P=R=F1=1.0000, spans 39/39, basis 39/39; page split dev 27/27 and held-out 12/12; end-to-end engine 22/22 from 39 admitted clauses. |
| `tests/dzogchen_paths.rs` | Dzogchen five-paths engine oracle: 47 facts, 3 rules, 22 queries over the five paths, instant perfection, refutation of despising virtue, scope, and omission; 11 observed, 5 inferred, 6 unknown, 0 contradictions, 50/50 page spans. |
| `tests/dzogchen_paths_translator.rs` | Dzogchen five-paths translator gold: 52 records (47 positive, 5 refusals), exact 47/47, P=R=F1=1.0000, spans 47/47, basis 47/47; page split dev 39/39 and held-out 8/8; end-to-end engine 22/22 from 47 admitted clauses. |
| `tests/dzogchen_composition.rs` | Composition gate: namespaced union of the argument seed and six Dzogchen slices, 300 declared facts, 21 raw rules, 3 canonical rules, 0 contradictions, 0 scope leaks, 0 orphaned holds; every held claim is projected; 2 framing claims remain unscoped and 39 formerly missing claims are held, with per-slice counts pinned. |
| `tests/dzogchen_death.rs` | P1 gold oracle for death and attainment, PDF pp. 53–54: 63 facts, 3 rules, 20 queries over the two deaths, five signs, basis/result refutation, Rainbow Body/Light Body, and the four dissolutions; 9 observed, 6 inferred, 5 unknown, 0 contradictions, 66/66 page spans. |
| `tests/p1_control.rs` | P1 deterministic control over raw pp. 53–54: page-specific extraction, 53/63 atoms, recall 0.8413, precision 1.0000, zero false positives; every claim/scope/refutation matched, 0/7 supports and 0/3 entails. |
| `tests/p1_model_gate.rs` | P1 frozen Qwen3VL-8B gate over raw pp. 53–54: 28 proposals, 15 accepted, 15/63 atoms, recall 0.2381, precision 1.0000, zero false positives; 4/4 adversarial probes refused; accepted program 15 facts / 15 proof nodes, `rheom` check ok; no recall gain over the 53/63 control. |
| `tests/realize.rs` | Proof-to-text: eight proven queries produce exact cited sentences; each root equals the query proof node and every span is a page; missing phrase returns `MissingPhrase`; `Unknown` returns `None`. |
| `tests/dzogchen_death_temporal.rs` | P3 death boundary: 6 facts, 1 rule, 6 queries; `alive`/`mortal_body` end at `dz:p54`, `dissolves`/`liberated`/`intermediate` begin; `freed` inherits `dz:p54..dz:p55`; 0 contradictions; certificate round-trip keeps the interval. |
| `tests/rust_ownership.rs` | Rust ownership probe: 31 facts, 8 rules, 13 hand-lowered snippets (8 dev, 5 held-out); 13/13 rustc agreement, 39/39 spans, 7/7 cited rejection sentences; 0 per-snippet rules. |
| `tests/two_domain_composition.rs` | Rust + Dzogchen: 331 declared facts, 490 total, 11 canonical rules, 0 contradictions, 0 cross-derivations; each domain still answers and neither derives the other. |
| `tests/rust_ownership_boundary.rs` | Rust boundary: 20 facts, 9 rules, 7 adversarial snippets; 7/7 rustc agreement (4 accept, 3 reject), 29/29 spans; one new general rule, 0 per-snippet rules. |
| `tests/voice_coverage.rs` | Data voice coverage over six Dzogchen slices: 95/95 proven answers speak with a proof root and page span; 36/36 unknown answers stay silent. |
| `tests/rust_voice_coverage.rs` | Rust voice coverage over the base and boundary probes: 20/20 public verdicts speak (10 accepted, 10 rejected) with `rust:p…` spans. |
| `tests/fizzbuzz.rs` | FizzBuzz decision logic: 91 facts, 19 rules, 16 queries; naive 15 branch is dead; checks naive 41, flat reorder 47, nested 30; 15/15 equivalence. |
| `tests/table_optimizer.rs` | Proof-carrying table optimizer: FizzBuzz 30 checks with proof (8 candidates); access 30 on 4 conditions (282 candidates); incomplete and bound-exceeded inputs refuse. |
| `tests/fold_view.rs` | Fold/unfold proof view: every rule node in exactly one fold; Rust 8 folds/21 nodes, 1280 vs 4201 render bytes; Dzogchen 3 folds/23 nodes; 10k chain 9999 instances in ~1.8 ms; predicate/query cuts verify; learned action fold admitted. |
| `tests/project_setup.rs` | Action planner: 6 recipes, 10 queries, 53 facts; init is 1 step, run is 3, existing directory uses `cargo init`; missing tool and unknown goal refuse. |
| `tests/git_setup.rs` | Second task with the same schema: `mkdir`, `cd`, `git init`; 3-step plan verifies. |
| `tests/trace_learn.rs` | Trace folding: two named traces produce three laws; held-out trace 3/3; one trace produces no law. |
| `tests/cli.rs` (agent plugin) | Plan/approval/execution/refusal via `rheo`; bash grammar/executor in `crates/plugin-bash`; post-edit `cargo check`, rustc-suggestion repair, import repair, no-fix failure, and `--no-verify`. |
| `crates/plugin-lsp/tests/live.rs` | Real rust-analyzer: symbols, hover signature/docs, workspace rename, apply, `cargo check`, formatting, literal function location, create/replace/remove/move, completion-based API discovery and a composed write call. Skips when the server is absent; `RHEO_REQUIRE_INPUTS=1` turns the skip into a failure. |
| `scripts/scope-scale.py` | Scope scale: 100 and 1,000 synthetic documents; 1,000 warm p50/p95 187/188 ms, 27.5 MB, cache 1,000/1,000. The local library (10 readable documents) is measured separately at warm p50/p95 866 ms, 203 MB, cache 10/10. |
| `crates/rheo-read/tests/consistency.rs` | Document consistency: an explicit positive/negative pair is cited both ways; a consistent document names the checked count; a state change is not a contradiction; no claims is `Unknown`. |
| `crates/rheo-cli/tests/consistency.rs` | `ask` answers “is this document logical?”, “is this doc illogical?”, and “what logical inconsistencies are in this?”; consistent and no-claim documents included. |
| `crates/rheo-read/tests/bohm_gold.rs` | Fourth unseen-document gold: 21 prompts over the Bohm/Hiley pages 350–354 slice; **21/21 exact, 0 `Unknown`, 0 wrong, 0 false citations**; one multi-document scope query. Skips when the local text is absent. |
| `crates/rheo-read/tests/branch.rs` | Ledger → reasoner branch: a ground retraction changes the answer; the `.rheom` branch certificate checks; an unrelated retraction is unchanged; an empty branch matches the base hashes; a variable atom refuses. |
| `crates/rheo-read/tests/scope.rs` | Multi-document scope: `any` with a witness, `all` with a counterexample, empty and unindexed scopes `Unknown`, a clean negative over every member is `no`; scope certificate structure, source check, tampered witness, missing member, unindexed `no`, and bounds. |
| `crates/rheo-cli/tests/scope.rs` | `ask --any`/`--all` over a folder, a path glob, and a library entry; an empty folder is `Unknown`; `ask --retract --query-atom --cert` writes a branch certificate that `check` verifies; `ask --cert` writes a scope certificate that `check-scope` verifies, and a tampered witness fails; `branch-report` writes a constructed report naming the assumption, refuses without `--yes`, and refuses a path outside the current directory. |
| `crates/rheo-build/tests/gold.rs` | Construction gold: 56 cases, exact artifact bytes or exact refusal. Verbs, quoted `and`, escaping, ordered/bulleted lists, Markdown list/table/heading, pipe escape, child tags, Rust wrapper (HTML and Markdown bodies), surface rewrite frames, page range (hyphen/en dash/single), section titles (HTML and Markdown), destination, out-of-range, sectionless, empty items, void children, malformed table, unknown tag, invalid name. |
| `tests/catalog_validation.rs` | Catalog keys: two commands for one action, two observations for one condition, and two probes for one condition refuse; set-valued relations remain lawful. |
| `tests/cli.rs` | CLI: grouped help/version, root wrapper with `RHEO_LLM_BIN`, PDF delegation (fake script), stdout/JSON/default output, parseable JSON error, missing script, page/engine guards, `.pdf` input suggestion, repeatable `-p`, and `--` handling. |
| `tests/ask.rs` | Ask pilot: profile-driven entity proxy and role-aware attested events; possession patient/agent and filters; both-query intersection; JSON rows/caveats; scope controls; unsupported, missing-profile, bad-attestation, duplicate event/role, corpus role-mismatch, and missing-agent-role refusals; entity phrases; Hiley claims list/filter and spans; `ask --help`. |
| `rheo-read/tests/hiley.rs` | K1 held-out reader: WordNet/VerbNet cue expansion, noun-phrase candidates, exact gate on Hiley pages 6–10; 11/11 recall, admission precision 1.0, spans 12/12; skips when local resources/text are absent. |
| `tests/dune_dynamic.rs` | K2.0 held-out questions: 31/31 exact over the Dune PDF; paraphrases, role inversion, scope, negation, unknown relations, and false friends; skips when the PDF is absent. |
| `rheo-read/tests/index.rs` | Document ledger: 18/18 Dune roster recall, aliases/titles/possessives, unresolved pronouns, terms, `.rhl` parse, idempotent index. |
| `rheo-read/tests/graph.rs` | Event graph: roster-bound possess/kill roles, speculative/negated events excluded, claims, `graph.rhl` parses and evaluates. |
| `rheo-read/tests/identity.rs` | 200-mention Dune identity gold: roster 200/200; deterministic 177/200 at precision 1.0000, pairs 8/8, zero false merges; `anno` 175/200, pairs 5/8, one false merge. |
| `rheo-read/tests/events.rs` | 100-event precision gold: 40 admitted, 30 candidate, 30 none, zero failures; stable hashed event IDs. |
| `rheo-read/tests/nlp_compare.rs` | `anno` vs deterministic no-roster Dune: deterministic 169 entities, target 3/3, coref 5/5; `anno` 35 entities, target 0/3, coref 3/5; no ONNX. |
| `rheo-read/tests/query.rs` | No-profile ask: possession/kill questions, yes/no, first, what-is definitions, unknown entity/verb/negation, counts/most, exact `unknown` for wisdom, cache idempotence. |
| `rheo-read/tests/cues.rs` | K2.0 cue lexicon: every admitted Dune cue is a K1 expansion of a declared seed; 13 seeds, 43 admitted cues, no shared cue across relations. |
| `rheo-read/tests/patterns.rs` | K3 pattern gold: 24 rows, 20 parses, per-pattern precision/recall 1.0; definitions, active/passive relations, negation, refusals. |
| `rheo-read/tests/review.rs` | K5 review: proposals → accept/reject ledger → profile/events/roles/narrative fragments; a reviewed `kill` relation answers `who killed Agarves?` as Stilgar p1 with `validation: ok`; rejection stays negative evidence. |
| `tests/dune_narrative.rs` | Full Dune narrative corpus: 327 facts, 18 entities, 63 scenes, 7 events, all event fields, possession roles (patient Alia, agent Baron Harkonnen), coverage 18/63/7. |
| `tests/html5_video.rs` | HTML5 Cookbook Native Video recipe: 4-step plan (`mkdir`, `cd`, `write`, `grep`); base without `write_video` refuses; all steps cite `cookbook:p103`. |
| `tests/dzogchen_ablation.rs` | Lexicon ablation: remove five values from every predicate role; 11 affected records refuse, 33 unaffected stay exact, 5 original refusals still refuse, 0 false accepts; restored baseline 49/49. Safety gate, not vocabulary recovery. |
| `tests/dzogchen_withheld.rs` | Dzogchen withheld-vocabulary gate: five values removed; role-prefix proposer + source-attested gate; 5/5 recovered as `Definitional`, 4/4 unattested probes refused, 0 false accepts, no-gate control 5/5 refused. |
| `tests/demo_audit.rs` | End-to-end CLI audit: base proofs and citations, `branch --assume`, span retraction with audit, from-scratch hash equality, certificate check, and tamper rejection. |
| `tests/unit_propagation.rs` | R2: ground observed guards lifted from the join; pointwise/state equality against `Propagation::Off`; ≥2× join-node reduction; 67/67 proof steps; no tier upgrade; inferred ground literals stay in the join. |
| `tests/negation.rs` | Stratified NAF: fail-closed negation, lower-stratum ordering, negative-cycle rejection, safe-variable rejection, retraction, branch, `.rheom` absence check. |
| `tests/closure.rs` | Explicit closure: `closed p/n.` required for NAF, strong negative facts exempt, malformed/undeclared/wrong-arity/duplicate closure refused, `.rheom` v3 carries closures and rejects a tampered negative rule. |
| `tests/canonical_roots.rs` | Canonical proof roots: all rule supports retained, rule-order reversal keeps state/pointwise/proof and root signature, higher tier wins, `.rheom` round-trip. |
| `tests/hypothesis.rs` | Hypothesis labels: branch assumptions `Hypothesized`, consequences `Hypothetical`, `Predicted` distinct, inferred facts not downgraded, `.rheom` round-trip. |
| `tests/sorts.rs` | Declared-sort validation: undeclared predicate sort, cross-sort constant, cross-sort variable; implicit-sort mode; valid fixture. |
| `tests/quoted.rs` | Quoted constants with escapes: valid facts/rule/query, canonical keys, quoted alias, `.rheom` round-trip, and unterminated/escape/empty refusals. |
| `tests/schema_lines.rs` | Source-line schema errors: undeclared predicate/sort, arity, unsafe negation; physical lines through comments. |
| `tests/r0_gold.rs` | 20-program R0 gold corpus; query order, every answer/tier, aggregate closure counts. |
| `tests/parse_refusals.rs` | 57 refusal cases over 53 `ParseError` sites; physical line and message; count tripwire; closure declarations included. |
| `tests/retrieval.rs` | R4.1/R4.2 controls: truth, memory-only, table, BM25, and BFS JSON with recall, build time, and `peak_rss_kb`. |
| `tests/rheom.rs` | `.rheom` v3 byte-identical round-trips for base/branch/retraction, closures, tampered rule/span/tier/hash failures, malformed snapshots, and CLI `rheom`/`check`. |
| `tests/benchmark.rs` | `rheo-bench` emits machine, command, commit, deterministic hashes, and p50/p95/p99; two runs agree on the hashes. |
| `retract.rhl` | Removing a premise removes exactly its dependents (R3). |
| `paraphrase.rhl` | Duplicate/subsumed clauses compact with the same closure (R2). |
| `spans.rhl` | Every fact/rule cites a source span. |

The gate for a fixture is the closure hash, the answer set, and the proof check,
not the prose in the file.

## Tier 2 — the three books

The books are local references; never commit them.

| Book | Pages | Text status | Use |
|---|---:|---|---|
| `the-practice-of-dzogchen.pdf` | 245 | **Image scan**; `pdftotext` yields form feeds | Definitional/conceptual gold; OCR first. |
| `The_Undivided_universe.pdf` | 407 | **Image scan**; `pdftotext` yields form feeds | Dense multi-hop; OCR first. |
| `Oreilly.HTML5.Pocket.Reference.5th.Edition[A4].pdf` | 184 | Text extractable (261 KB) | Structured facts/rules; start here. |

Dzogchen OCR probe (2026-11-21): front matter pages 1–12 (**29,126 bytes,
23 s**) and Introduction pages 14–26 (**48,010 bytes, 33 s**) are in
`<corpus-root>/dzogchen/` (local, git-ignored). TOC places Part
I / Introduction at PDF p12; the chapter text begins at PDF p14 (printed p4).
Column order, transliteration, and citations are legible. The explicit
sutra/tantra argument on pages 14–17, the continuum/two-stages argument on
pages 17–19, the three outer tantras / outer-inner distinctions on pages 19–23,
the three inner tantras on pages 23–26, the Mengagde trainings on pages 45–46,
and the five paths on pages 50–51 are modeled as engine oracles and translator
golds; the remaining chapters are the next window. No OCR text is committed.

### Prepare text

```bash
scripts/prepare-books.sh          # pdftotext into corpora/text/ (git-ignored)
scripts/ocr-books.sh --pages 1-30 # optional OCR for the two scans
```

`prepare-books.sh` reports empty extraction and points at `pdf-to-text.sh`.
`ocr-books.sh` delegates to it (`pdftoppm` + Tesseract at 300 DPI);
it is slow, so default to a small page range and expand only when the gold set
needs it. `pdf-to-text.sh` uses an existing text layer when one is present.

### Gold fragments

Do not translate a whole book first. Take one chapter, write a `.rhl` fragment
by hand, and list 10–30 queries with expected answers, tiers, and spans. This
tests the engine independently of the translator.

Start with the HTML5 Pocket Reference's Alphabetical List of Elements: it has
short, declarative entries with clear terms and few coreference chains. The
first fixture is `tests/gold/html5-a.rhl` (the `<a>` element, pages 14–16).
Then add a few chapters and OCR one chapter of each scanned book. The goal is 30
questions per book, not full coverage.

Gold format:

```text
tests/gold/html5-ch1.rhl
tests/gold/html5-ch1.queries   # one query per line
tests/gold/html5-ch1.expected  # proven:<tier>:<span> | unknown:<missing> | contradiction
```

The exact format is settled in R0.1; the current scaffold uses `query` lines in
the `.rhl` file.

### Book metrics

- Closure exactness against the hand-authored fragment.
- Citation precision: the cited span contains the clause's terms.
- Abstention: a query whose premise is removed returns `Unknown` and names the
  missing atom.
- Ingest time, query p50/p95/p99, peak RSS.

## Tier 3 — Kiwix ZIM (later, scale only)

`wikipedia_en_top_nopic` is a large offline Wikipedia snapshot. It is useful for
ingest throughput, memory, and translator robustness. It is **not** a truth gold
set.

- Latest checked: `wikipedia_en_top_nopic_2026-09.zim`, **2,745,850,723 bytes**
  (about 2.75 GB).
- Store it under `<corpus-root>/zim` or another local data
  directory. Never commit it.
- Tools: `zimdump` / `zimsearch` from `zim-tools` (install with
  `paru -S zim-tools`). They are not assumed installed.
- Download with `scripts/fetch-zim.sh`; it prints the size and requires `--yes`.
- Extract a fixed subset (e.g., 1,000 articles) with a fixed seed. Record the
  ZIM date and the subset hash.
- Metrics: articles/minute, clauses/article, refusal rate, peak RSS, query
  latency. No accuracy claim without a gold set.

Recommended order: do not download the ZIM until the synthetic and book gates
are green. The 2.75 GB is not a substitute for a gold set.

## Tier 4 — baselines

| Baseline | What it measures |
|---|---|
| Flat Datalog (this engine, R1) | The correctness and latency floor; R4.1 winner. |
| BM25 over clause text | Retrieval without structure; R4.1 lab control (mean recall 0.805). |
| Graph BFS over the term graph | Reachability without rules; R4.1 lab control (mean 0.800, broad 0). |
| Optional frontier LLM | Accuracy ceiling on paraphrase, not a latency gate. |

A new abstraction must beat the relevant baseline on a measured metric; if it
does not, record the loser and delete the abstraction.

## Report format

For every gate, record:

```text
corpus: <name and size>
machine: <CPU, RAM, OS>
command: <exact command>
result: <exact match, citation precision, abstention, p50/p95/p99, RSS>
state hash: <hex>
proof hash: <hex>
verdict: pass | fail | not run
```

No aggregate score that hides a failing partition.

## Translator and schema gates (R6)

The reasoner is English-blind; predicates are schema-defined. Test the
translator separately:

- **Paraphrase invariance.** Different surface words with the same definition
  produce the same schema predicate and the same engine answer.
- **Definition sensitivity.** A changed definition (direct vs. transitive
  containment) produces a different schema/answer; the old answer is not
  silently retained.
- **Refusal.** A relation with no schema predicate/definition produces a
  refusal, not a guessed predicate.
- **Definition citation.** Every definition and emitted clause cites a span
  that resolves.
- **Gold set.** 100–300 sentence-to-`.rhl` pairs from the HTML5 reference;
  report precision, recall, span accuracy, and refusal rate. ZIM later; OCR the
  two scanned books first.

### R6 baseline (2026-11-20)

`tests/gold/html5-translator.gold` has **300 records** from the 89 non-void
HTML5 element entries: 267 labeled book fields, 20 paraphrases, 3 subject/value
holdouts, and 10 undefined terms. Of the book fields, 180 translate and 87
refuse because the value has an unrepresented qualifier.

```text
R6 translator: records=300 positive=203 atoms=308 precision=1.0000 recall=1.0000 f1=1.0000 exact_positive=203/203 refusals: expected=97 correct=97 spurious=0 ambiguous=0 rate=0.3233 span=308/308 (1.0000) engine_oracle=285/285 end_to_end=1.0000
engine oracle: 285/285 clauses observed; interactive_element(a)=Inferred; unknown holdout=Unknown; accuracy=1.0000
```

All **300/300** basis quotes resolve on the cited page when the local source is
present. The score is a **closed-lexicon baseline**, not open-domain
translation. The book fields and the lexicon share the book's structure; the
paraphrases and holdouts test frame invariance. Regenerate with
`scripts/build-html5-gold.py`. The source text is local and git-ignored; the gold
carries the verbatim basis, and `tests/translator.rs` checks it against the
source when present. See
[`decisions/0005-translator-gold.md`](./decisions/0005-translator-gold.md).

The `<a>` containment example is in
[`demo.md`](./demo.md) and
[`decisions/0002-schema-and-lexicon.md`](./decisions/0002-schema-and-lexicon.md).
The content-model sentence is on page 15; the earlier p. 14 citation was the
page footer.

Downloaded lexical resources live under
[`training/`](../training/README.md); WordNet 3.1, Open English WordNet, and
VerbNet are scripted, while FrameNet and SemLink are manual.

## Retrieval and lazy query (R4.1)

`scripts/retrieval-bench.sh 10000 50 256` runs a truth pass, then the
materialized table, BM25, and term-graph BFS in separate processes so `VmHWM`
is comparable.

| Mode | Build | Peak RSS | Selective p95 | Broad p95 | Mean recall |
|---|---:|---:|---:|---:|---:|
| Table | **103–114 ms** | **87.6–89.9 MB** | **0.61–1.09 µs** | **9.3–12.0 ms** | **1.000** |
| Lazy (deleted) | 21.3 ms | 85.0 MB | 5.8–7.1 µs | 81.4 ms | 1.000 |
| BM25 (lab) | 130–150 ms | 87.4–89.7 MB | 2.0–3.5 ms | 2.1–2.6 ms (top-k) | 0.805 |
| BFS (lab) | 121–143 ms | 87.3–89.6 MB | 1.6–2.1 ms | 44 ns (empty) | 0.800 |

`peak_rss_kb` is `/proc/self/status` `VmHWM`; the MB column is kB/1000.

The table is the only engine path. Lazy was deleted; BM25/BFS are lab controls.
R4.2 reduces 10k peak RSS to **46.9–47.4 MB** memory-only and **47.7–48.1 MB** with
the broad query and truth set (from 87.6–89.9 MB); the 50 MB gate is met. It
shares index/proof/root/seed atoms, moves the consumed `Program` via
`evaluate_owned`, and interns span sources with `Arc<str>`. See
[`decisions/0008-compact-encoding.md`](./decisions/0008-compact-encoding.md).

## Held-out translator (R6.1)

`scripts/build-html5-heldout.py` writes
`tests/gold/html5-heldout.gold` from a 58-dev / 31-held-out element split.
Dev supplies 13 `(predicate, value)` constants; held-out elements are schema
constants. Held-out-only constants (`sectioning content`, `heading content`,
`form-associated element`, `labelable element`, `metadata content`) are withheld
so 12 records must refuse.

```text
R6.1 heldout: records=287 dev=174 heldout=113 covered=56 positive_atoms=70
precision=1.0000 recall=1.0000 f1=1.0000 exact=56/56
refusals: expected=57 correct=57 precision=1.0000 recall=1.0000
spurious=0 false_accepts=0 ambiguous=0 span=70/70 (1.0000)
R6.1 paraphrase invariance: 55 atoms, 15 groups with paraphrases
R6.1 definition sensitivity: direct=Unknown, transitive=Inferred
R6.1 engine oracle: 55/55 covered clauses observed; end_to_end=1.0000
```

The 1.0 is a closed-lexicon held-out baseline, not open-domain translation;
R6.2 is the model/lexicon-induction layer. See
[`decisions/0009-heldout-translator.md`](./decisions/0009-heldout-translator.md).

## Definitional gate (R6.2)

`tests/open_translator.rs` runs the dev-filtered lexicon plus a 16-value
definitional vocabulary generated by
`scripts/build-html5-definitional-vocab.py`. The exact lexicon wins; on a miss,
`propose_constant` normalizes the surface and the gate decides. The test
covers the 12 records R6.1 refused and the 5 undefined sentences.

```text
R6.2 open: constants=16 unknown_atoms=12 proposed=12 correct=12
           gate_accepts=12 gate_false=0 gate_precision=1.0000 gate_recall=1.0000
R6.2 uncovered: records=12 exact=12/12 precision=1.0000 recall=1.0000 f1=1.0000
R6.2 undefined: refused=5/5 false_accepts=0
R6.2 heldout: positives=68 exact=68/68 refusals=45/45
              false_accepts=0 spans=106/106
```

This is deterministic normalization plus source-attested evidence, not
open-domain model translation; `content` values remain closed. See
[`decisions/0012-definitional-gate.md`](./decisions/0012-definitional-gate.md).

## Model proposer (R6.2)

`tests/model_proposer.rs` reads `tests/gold/html5-model-proposals.tsv`, a frozen
Qwen3VL-8B-Instruct run (llama.cpp, temperature 0, seed 42, prompt
`html5-proposer-v2`). The test does not load the model; `translate_with_proposer`
injects the candidates and the definitional gate still decides. The
deterministic proposer is the control.

```text
R6.2 model: Qwen3VL-8B-Instruct-Q4_K_M.gguf (html5-proposer-v2) proposals=12
            unknown_atoms=12 correct=12 recall=1.0000
R6.2 model gate: accepts=12 correct=12 false=0 precision=1.0000 recall=1.0000
R6.2 model uncovered: records=12 exact=12/12 precision=1.0000 recall=1.0000 f1=1.0000
R6.2 model heldout: positives=68 exact=68/68 refusals=45/45
                    false_accepts=0 spans=106/106
```

Regenerate the fixture with `scripts/propose-html5-model.py`. See
[`decisions/0013-model-proposer.md`](./decisions/0013-model-proposer.md).

## Translator admission (R6.2 boundary)

`tests/translator_admission.rs` separates proposal from admission. Candidate
helpers return `Translation::Candidates`, every clause `Hypothesized` with a
`ClauseBasis`. `admit` validates the clause and discharges the gate; a
`Definitional` candidate without a `(predicate, constant)` row or evidence
refuses with `GateRefused`. Accepted clauses become `Observed`. Direct
`translate`/`translate_open` and `translate_with_proposer` still return
`Translation::Clauses`.

```text
$ cargo test --test translator_admission
test exact_lexicon_candidate_is_hypothesized_until_admitted ... ok
test proposal_is_a_candidate_and_the_gate_admits_it ... ok
test an_unsupported_proposal_is_refused_at_admission ... ok
test direct_translation_still_returns_admitted_observed_clauses ... ok
test result: ok. 4 passed
```

See [`decisions/0030-translator-admission.md`](./decisions/0030-translator-admission.md).

## Argument seed (R6 boundary)

`tests/gold/argument.rhl` is a hand-authored engine fixture over one explicit
argument. It separates the five record kinds: claim (`asserts`), reason
(`supports`, `entails`, `grounds`, `paths`), scope (`scopes`, `holds`), omission
(no `empty(room)` fact; `!empty(room)` also has no evidence), and refutation
(`refutes` + `thesis_claim` -> `refuted_claim`). The spans are synthetic
sections `arg:s1`–`arg:s5`; this is an engine oracle, not a book translation.

```text
$ cargo test --test argument -- --nocapture
argument seed: facts=31 rules=3 queries=21 observed=8 inferred=5 unknown=8
               contradictions=0 spans=34/34
```

The engine gate is measured independently: every fact and rule cites a span,
every query matches the `.expected` file, no contradiction is produced, and
`Observed`/`Inferred`/`Unknown` counts are exact.

`corpora/lexicon/argument.lex` and `tests/gold/argument-translator.gold` map the
same argument to clauses through the admission path:

```text
$ cargo test --test argument_translator -- --nocapture
R6.3 argument translator: records=36 positive=31 refusals=5 precision=1.0000
  recall=1.0000 f1=1.0000 exact=31/31 refusals_ok=5/5 false_accepts=0
  spans=31/31
R6.3 argument split: dev records=21 exact=18/18 f1=1.0000 refusals=3/3;
  heldout records=15 exact=13/13 f1=1.0000 refusals=2/2 false_accepts=0
  spans=13/13
R6.3 argument engine: clauses=31 answers=21/21 unknown=8
```

The split is by section, not withheld vocabulary; R6.1 remains the vocabulary
holdout. See [`decisions/0031-argument-corpus.md`](./decisions/0031-argument-corpus.md).

## Dzogchen Introduction (R6.4)

`tests/gold/dzogchen-introduction.rhl` models the explicit sutra/tantra
argument from *The Practice of Dzogchen*, Introduction, PDF pages 14–17
(printed 4–10). The OCR text is local and git-ignored; the gold records short
basis phrases and page spans. The argument covers the shared goal, the four
distinctions, cause/result indivisibility, the iron-into-gold refutation, and
the emptiness/appearances scope split.

```text
$ cargo test --test dzogchen_introduction -- --nocapture
dzogchen introduction: facts=46 rules=3 queries=21 observed=10 inferred=6
  unknown=5 contradictions=0 spans=49/49
```

`corpora/lexicon/dzogchen.lex` and
`tests/gold/dzogchen-introduction-translator.gold` map the same argument through
admission:

```text
$ cargo test --test dzogchen_translator -- --nocapture
R6.4 dzogchen translator: records=51 positive=46 refusals=5 precision=1.0000
  recall=1.0000 f1=1.0000 exact=46/46 refusals_ok=5/5 false_accepts=0
  spans=46/46
R6.4 dzogchen basis: 46/46 resolve on their cited page
R6.4 dzogchen split: dev records=33 exact=31/31 f1=1.0000 refusals=2/2;
  heldout records=18 exact=15/15 f1=1.0000 refusals=3/3 false_accepts=0
  spans=15/15
R6.4 dzogchen engine: clauses=46 answers=21/21 unknown=5
```

The split is by page (`dz:p14`–`dz:p15` dev, `dz:p16`–`dz:p17` held-out), not
withheld vocabulary. See
[`decisions/0032-dzogchen-introduction.md`](./decisions/0032-dzogchen-introduction.md).

## Dzogchen continuum (R6.5)

`tests/gold/dzogchen-continuum.rhl` models the next explicit argument:
tantra as continuum (basis, path, result), the two stages essential to every
tantra, and the lower tantras' lack of the perfection stage and the union of the
two stages. Source: Introduction, PDF pages 17–19 (printed 10–14).

```text
$ cargo test --test dzogchen_continuum -- --nocapture
dzogchen continuum: facts=47 rules=3 queries=22 observed=11 inferred=5
  unknown=6 contradictions=0 spans=50/50
```

`corpora/lexicon/dzogchen-continuum.lex` and
`tests/gold/dzogchen-continuum-translator.gold` map the same argument through
admission:

```text
$ cargo test --test dzogchen_continuum_translator -- --nocapture
R6.5 dzogchen continuum translator: records=52 positive=47 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=47/47 refusals_ok=5/5
  false_accepts=0 spans=47/47
R6.5 dzogchen continuum basis: 47/47 resolve on their cited page
R6.5 dzogchen continuum split: dev records=36 exact=35/35 f1=1.0000
  refusals=1/1; heldout records=16 exact=12/12 f1=1.0000 refusals=4/4
  false_accepts=0 spans=12/12
R6.5 dzogchen continuum engine: clauses=47 answers=22/22 unknown=6
```

The split is `dz:p17`–`dz:p18` dev, `dz:p19` held-out. See
[`decisions/0033-dzogchen-continuum.md`](./decisions/0033-dzogchen-continuum.md).

## Dzogchen outer/inner tantras (R6.6)

`tests/gold/dzogchen-outer-inner.rhl` models the three outer tantras and the
outer/inner contrast: two truths, two stages, empowerments, purity/equalness,
and the refutation of outer union / inner separation. Source: Introduction, PDF
pages 19–23 (printed 14–23).

```text
$ cargo test --test dzogchen_outer_inner -- --nocapture
dzogchen outer/inner: facts=44 rules=3 queries=22 observed=9 inferred=6
  unknown=7 contradictions=0 spans=47/47
```

`corpora/lexicon/dzogchen-outer-inner.lex` and
`tests/gold/dzogchen-outer-inner-translator.gold` map the same argument through
admission:

```text
$ cargo test --test dzogchen_outer_inner_translator -- --nocapture
R6.6 dzogchen outer/inner translator: records=49 positive=44 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=44/44 refusals_ok=5/5
  false_accepts=0 spans=44/44
R6.6 dzogchen outer/inner basis: 44/44 resolve on their cited page
R6.6 dzogchen outer/inner split: dev records=14 exact=10/10 f1=1.0000
  refusals=4/4; heldout records=35 exact=34/34 f1=1.0000 refusals=1/1
  false_accepts=0 spans=34/34
R6.6 dzogchen outer/inner engine: clauses=44 answers=22/22 unknown=7
```

The split is `dz:p19`–`dz:p21` dev, `dz:p22` held-out. See
[`decisions/0034-dzogchen-outer-inner.md`](./decisions/0034-dzogchen-outer-inner.md).

## Dzogchen three inner tantras (R6.9)

`tests/gold/dzogchen-inner.rhl` models Mahayoga, Anuyoga, and Atiyoga: the
development/perfection/view emphases, the two stages, the nine subdivisions,
and the refutation of Atiyoga having gradual visualization. Source:
Introduction, PDF pages 23–26 (printed 22–25).

```text
$ cargo test --test dzogchen_inner -- --nocapture
dzogchen inner: facts=45 rules=3 queries=22 observed=11 inferred=5
  unknown=6 contradictions=0 spans=48/48
```

`corpora/lexicon/dzogchen-inner.lex` and
`tests/gold/dzogchen-inner-translator.gold` map the same argument through
admission:

```text
$ cargo test --test dzogchen_inner_translator -- --nocapture
R6.9 dzogchen inner translator: records=50 positive=45 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=45/45 refusals_ok=5/5
  false_accepts=0 spans=45/45
R6.9 dzogchen inner basis: 45/45 resolve on their cited page
R6.9 dzogchen inner split: dev records=45 exact=42/42 f1=1.0000
  refusals=3/3; heldout records=5 exact=3/3 f1=1.0000 refusals=2/2
  false_accepts=0 spans=3/3
R6.9 dzogchen inner engine: clauses=45 answers=22/22 unknown=6
```

The split is `dz:p23`–`dz:p25` dev, `dz:p26` held-out. See
[`decisions/0038-dzogchen-inner-tantras.md`](./decisions/0038-dzogchen-inner-tantras.md).

## Dzogchen Mengagde trainings (R6.10)

`tests/gold/dzogchen-mengagde.rhl` models the two Mengagde trainings:
Thregchod (naked awareness, no reliance on appearances, effortless) and
Thodgal (appearances of clarity, effort); Thregchod is the essence, Thodgal is
related to the Innermost Secret; both share naked realization. Source:
Three Divisions of Atiyoga, PDF pages 45–46 (printed 67–68).

```text
$ cargo test --test dzogchen_mengagde -- --nocapture
dzogchen mengagde: facts=39 rules=3 queries=22 observed=11 inferred=5
  unknown=6 contradictions=0 spans=42/42
```

`corpora/lexicon/dzogchen-mengagde.lex` and
`tests/gold/dzogchen-mengagde-translator.gold` map the same argument through
admission:

```text
$ cargo test --test dzogchen_mengagde_translator -- --nocapture
R6.10 dzogchen mengagde translator: records=44 positive=39 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=39/39 refusals_ok=5/5
  false_accepts=0 spans=39/39
R6.10 dzogchen mengagde basis: 39/39 resolve on their cited page
R6.10 dzogchen mengagde split: dev records=31 exact=27/27 f1=1.0000
  refusals=4/4; heldout records=13 exact=12/12 f1=1.0000 refusals=1/1
  false_accepts=0 spans=12/12
R6.10 dzogchen mengagde engine: clauses=39 answers=22/22 unknown=6
```

The split is `dz:p45` dev, `dz:p46` held-out. See
[`decisions/0039-dzogchen-mengagde-trainings.md`](./decisions/0039-dzogchen-mengagde-trainings.md).

## Dzogchen five paths (R6.11)

`tests/gold/dzogchen-paths.rhl` models Dzogpa Chenpo attaining the paths and
stages: the five paths (accumulation, application, seeing, meditation, no more
training) perfected in the instant realization of intrinsic awareness, the
refutation of despising virtuous activities, and the natural six perfections.
Source: Three Divisions of Atiyoga, PDF pages 50–51 (printed 77–78).

```text
$ cargo test --test dzogchen_paths -- --nocapture
dzogchen paths: facts=47 rules=3 queries=22 observed=11 inferred=5
  unknown=6 contradictions=0 spans=50/50
```

`corpora/lexicon/dzogchen-paths.lex` and
`tests/gold/dzogchen-paths-translator.gold` map the same argument through
admission:

```text
$ cargo test --test dzogchen_paths_translator -- --nocapture
R6.11 dzogchen paths translator: records=52 positive=47 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=47/47 refusals_ok=5/5
  false_accepts=0 spans=47/47
R6.11 dzogchen paths basis: 47/47 resolve on their cited page
R6.11 dzogchen paths split: dev records=42 exact=39/39 f1=1.0000
  refusals=3/3; heldout records=10 exact=8/8 f1=1.0000 refusals=2/2
  false_accepts=0 spans=8/8
R6.11 dzogchen paths engine: clauses=47 answers=22/22 unknown=6
```

The split is `dz:p50` dev, `dz:p51` held-out. See
[`decisions/0040-dzogchen-paths.md`](./decisions/0040-dzogchen-paths.md).

## Composition gate (R6.12)

`tests/dzogchen_composition.rs` namespaces the fixture-local argument constant
per slice and merges the argument seed with the six Dzogchen corpora into one
complex. It checks that the union closes without contradictions and that a claim
is projected into a scope only when `holds(scope, claim)` is a fact.

```text
$ cargo test --test dzogchen_composition -- --nocapture
composition: declared_facts=300 facts=439 observed=300 inferred=139
  raw_rules=21 canonical_rules=3 contradictions=0 scope_leaks=0
  orphaned_holds=0 unscoped=2/80 framing=2 scoped=39 missing=0
```

The old `asserts ∧ scopes` projection produces **509** facts (209 inferred), 70
of them false. The strict `asserts ∧ scopes ∧ holds` projection produces
**439** (139 inferred). The witness is
`scoped_claim(a_outer_inner, c_outer_stages_separate, s_inner)`: proven before,
`Unknown` now. See
[`decisions/0041-scope-composition.md`](./decisions/0041-scope-composition.md).

## Rust ownership probe (Phase 1)

`tests/gold/rust-ownership.rhl` encodes ten ownership/borrowing principles from
the Rust Book in eight general rules. Snippets are hand-lowered to facts;
rustc is the external oracle.

```text
$ cargo test --test rust_ownership -- --nocapture
rust ownership: snippets=13 dev=8/8 heldout=5/5 agreement=13/13
  facts=31 rules=8 spans=39 contradictions=0
```

`scripts/rust-ownership-oracle.py` confirms the manifest: 6 accepted, 7
rejected (E0382, E0502, E0499, E0515, E0597). Every rejection becomes a cited
sentence:

```text
$ cargo run -- tests/gold/rust-ownership.rhl --say --lexicon corpora/lexicon/rust-ownership.lex -p "rejected(s1, e_use_after_move)"
Snippet move then use is rejected for use after move.  [@src("rust:p84"), inferred]
```

See [`decisions/0045-rust-ownership-probe.md`](./decisions/0045-rust-ownership-probe.md).

## Rust boundary (Phase 4)

`tests/gold/rust-ownership-boundary.rhl` adds seven combinations the first rules
did not see: field borrows, `Copy`, a non-lexical borrow end, move-while-borrowed,
and return-local. The original eight rules scored **5/7**; one general rule for
“a borrowed binding cannot move” brings it to **7/7**.

```text
$ cargo test --test rust_ownership_boundary -- --nocapture
rust boundary: snippets=7 agreement=7/7 accepted=4 rejected=3
  facts=20 rules=9 spans=29 contradictions=0
```

The rustc oracle confirms 4 accepted and 3 rejected (E0505, E0505, E0515). See
[`decisions/0047-rust-boundary.md`](./decisions/0047-rust-boundary.md).

## Two-domain composition (Phase 2)

```text
$ cargo test --test two_domain_composition -- --nocapture
two-domain composition: declared_facts=331 facts=490 observed=331 inferred=159
  raw_rules=29 canonical_rules=11 contradictions=0 cross_derivations=0
```

Rust predicates and Dzogchen predicates stay disjoint; `accepted(s1)` is
unknown while `accepted(s2)` is inferred; no Dzogchen scope holds a Rust error.
See [`decisions/0046-two-domain-composition.md`](./decisions/0046-two-domain-composition.md).

## Voice coverage (Phase 5)

`tests/voice_coverage.rs` walks every expected query in the six Dzogchen slices.

```text
$ cargo test --test voice_coverage -- --nocapture
voice coverage: slices=6 proven=95/95 unknown_silent=36/36
```

Every proven public answer has a proof root and a `dz:p…` sentence; every unknown
returns no sentence. The Rust probes add 20/20 public verdicts:

```text
$ cargo test --test rust_voice_coverage -- --nocapture
rust voice: fixtures=2 accepted=10 rejected=10 spoken=20/20
```

See [`decisions/0048-voice-coverage.md`](./decisions/0048-voice-coverage.md).

## Agent system (Phase A–E)

> The separate `rheo-agent` CLI was removed (`0109`). The agent is the default
> `agent` plugin in `rheo`; its grammar/executor is `crates/plugin-bash`, and
> `tests/cli.rs` covers plan/approval/execution/refusal. The historical catalog/
> LP/learn/study commands below no longer exist as a separate CLI.

`rheo-agent` was a workspace member over `rheo-reason`. The first slice was
project setup: a cited plan, a confirmation gate, sandboxed execution, observed
effects, and trace folding.

```text
$ cargo run -p rheo-agent -- ask "run a rust project called demo" --root /tmp/demo --yes
...
Hello, world!
observe c_ran_hello (exit 0): yes
plan valid: all predicted effects observed
```

```text
$ cargo run -p rheo-agent -- learn demo.trace alpha.trace --heldout beta.trace
law cargo_new_hello: cargo new {name} -> dir:{name}, file:{name}/Cargo.toml,
  file:{name}/src/main.rs  support=2 spans=rust:p12
law cd_hello: cd {name} -> cwd:{name}  support=2 spans=bash:p55
law cargo_run_hello: cargo run -> exit:0  support=2 spans=rust:p14
learn: laws=3 heldout=3/3
```

The git slice reuses the same schema with `mkdir`, `cd`, `git init`. A learned
Python venv action is admitted into a base catalog with no hand-authored action:

```text
law venv_py: python3 -m venv .venv -> dir:.venv  support=2 spans=python:cli
learn: laws=1 heldout=1/1
admitted venv_py into python-learned.rhl
plan: init_python_venv
  1. python3 -m venv .venv  [python:cli]
observe c_venv_py (dir .venv): yes
plan valid: all predicted effects observed
```

The HTML5 Cookbook adds a third book-backed instance:

```text
law write_video: printf '<video controls src=movie.mp4></video>' > index.html
  -> file:site/index.html  support=2 spans=cookbook:p103
learn: laws=4 heldout=4/4
admitted write_video into html5-learned.rhl
plan: html5_video_page
  1. mkdir site [cookbook:p103]
  2. cd site [cookbook:p103]
  3. printf ... > index.html [cookbook:p103]
  4. grep -q '<video' index.html [cookbook:p103]
observe c_file_index (file site/index.html): yes
observe c_has_video (exit 0): yes
plan valid: all predicted effects observed
```

The learned law is also admitted into `FoldView` as an action fold
(`tests/fold_view.rs`). See
[`decisions/0053-agent-system.md`](./decisions/0053-agent-system.md) and
[`decisions/0054-learned-action.md`](./decisions/0054-learned-action.md).

### Environment grounding (Phase G)

Catalogs declare read-only probes; the harness evaluates them before planning:

```text
probe(condition, kind, value).
kind ∈ {path_absent, dir, file, tool, cwd}
```

An empty root plans `cargo new`; an occupied root plans `cargo init`:

```text
$ cargo test -p rheo-agent --test harness occupied_root -- --nocapture
probe c_dir_hello (dir hello_world): yes
probe c_absent_hello (path_absent hello_world): no
plan: init_rust_project
  1. cd hello_world  [bash:p55]
  2. cargo init      [rust:p12]
observe c_manifest_hello (file hello_world/Cargo.toml): yes
plan valid: all predicted effects observed
```

The trace records the observed set:

```text
initial	c_cwd_root,c_dir_hello,c_tool_cargo
```

A failed command is re-probed once and replanned. `tests/gold/replan.rhl`
injects a partial failure (`touch flag; exit 7`):

```text
1. touch flag; exit 7  [test:replan]
   exit: 7
   observe c_flag (file flag): yes
replanning from the observed state
plan: finish
  1. test -f flag && touch checked  [test:replan]
   exit: 0
plan valid: all predicted effects observed
```

The failed step runs once; `exit: 7` is not repeated. The trace records the
revised initial `c_flag` and the new step.

Probe evaluation is in the harness; `rheo-reason` executes nothing. See
[`decisions/0055-environment-grounding.md`](./decisions/0055-environment-grounding.md).

### Execution boundary (Phase H)

Every step runs with a read-only host, a writable workspace, private `/dev` and
`/proc`, no network, and a cleared environment with a defined `PATH`, `HOME`,
`CARGO_HOME`, and `RUSTUP_HOME`.

An outside write is refused:

```text
1. touch /tmp/rheo-agent-sandbox-escape  [test:sandbox]
   stderr: touch: cannot touch '/tmp/rheo-agent-sandbox-escape': Read-only file system
   exit: 1
   observe c_done (exit 0): no
plan invalid: predicted effects were not observed
```

`cwd` is an observed effect, not a command prefix, so a quoted path works:

```text
2. cd "my site"  [test:cwd]
   exit: 0
   cwd: /tmp/.../my site
   observe c_cwd_site (cwd my site): yes
plan valid: all predicted effects observed
```

`..` and absolute paths refuse; a tool probe is passed as `$1`, so a value
containing `;` executes nothing:

```text
rheo-agent: path `..` escapes the workspace
rheo-agent: path `/etc/passwd` is absolute; expected workspace-relative
probe c_tool (tool cargo; touch /tmp/rheo-agent-probe-injection): no
```

See
[`decisions/0056-execution-boundary.md`](./decisions/0056-execution-boundary.md).

### Checked admission (Phase I)

Admission is a transaction: load the base, refuse an existing action, build the
candidate, optionally plan `--goal`, and write only after the checks.

The audit that motivated it:

```text
command(venv_py, "python3 -m venv .venv2").
command(venv_py, "python3 -m venv .venv").
$ rheo-llm plan learned.rhl --goal init_python_venv
  1. python3 -m venv .venv2  [python:cli]
```

The agent had said “admitted” but planned the base command. After the change:

```text
$ rheo-agent learn one.trace two.trace --heldout held.trace \
    --admit base.rhl --out learned.rhl --action venv_py --goal init_python_venv
rheo-agent: action `venv_py` already exists in base.rhl
$ test -f learned.rhl || echo "no output"
no output
```

Duplicate keys refuse:

```text
action `make` declares more than one command
condition `c_done` declares more than one observation
condition `c_done` declares more than one probe
```

A bad goal refuses after the build:

```text
rheo-agent: admitted catalog does not plan `missing_goal`: unknown goal `missing_goal`
```

Incomplete option groups refuse:

```text
rheo-agent: `--admit` and `--out` must be used together
```

See
[`decisions/0057-checked-admission.md`](./decisions/0057-checked-admission.md).

### Ask (Phase L/M pilot)

`rheo-llm ask` is the pilot end-user surface. It answers profile-declared
relations over the profile roster and supports a claims mode; other questions
refuse.

```text
$ ./rheo-llm ask children-of-dune.pdf     "who are the main characters and who died by the end?"
main characters (mentions proxy):
  1. Leto II — 759 mentions
  2. Alia — 601
  ...
explicit deaths (source-attested):
  - Namri — p151 — "Namri's body hit him"
  - Duncan Idaho — p167 — "Idaho sagged onto the blade"
  ...
in both: Duncan Idaho, Paul Atreides, Alia
caveats: "main" is a proxy; absence is not survival.
```

The profile declares relations, cues, and roles; the CLI has no domain flags.

```text
$ ./rheo-llm ask children-of-dune.pdf "who was possessed in the story?"
possession events (source-attested; role: patient):
  - Alia — p79 — scope s24 (order 24) — "possessed by that cahueit of evil, the Baron Vladimir Harkonnen" [agent=Baron Harkonnen, patient=Alia]
validation: ok

$ ./rheo-llm ask children-of-dune.pdf "who possessed Alia?"
  - Baron Harkonnen — p79 — ... [agent=Baron Harkonnen, patient=Alia]

$ ./rheo-llm ask children-of-dune.pdf "who was possessed and died?"
  ...
in both: Alia
validation: ok
```

The Dune profile is `corpora/profiles/dune/profile.tsv`; it names
`characters.tsv`, `events.tsv`, `roles.tsv`, `scenes.tsv`, and `narrative.rhl`.
The narrative corpus has 327 facts: 18 entities, 63 scenes, 7 events, role
bindings, and coverage 18/63/7. Event attestations are verified on their cited
pages; a missing quote refuses. Entity ranking is the profile's mention proxy,
not an objective judgment. `--profile`, `--limit`, `--through-page`, and
`--through-scope` are the generic controls; domain concepts are not CLI flags.
Ask validates against `narrative.rhl` automatically; a mismatch refuses.

Claims mode uses exact engine facts and a lexicon:

```text
$ ./rheo-llm ask tests/gold/hiley-claims.rhl     "what does it say about process?" --lexicon corpora/lexicon/hiley.lex
claims:
  - The text asserts that process is the primitive notion.  [@src("hiley:p1")]
  ...
```

See
[`decisions/0059-end-user-ask.md`](./decisions/0059-end-user-ask.md) and
[`decisions/0062-role-aware-questions.md`](./decisions/0062-role-aware-questions.md).

### Reader (K1/K3/K5)

`rheo-read` is a separate offline crate. It loads WordNet 3.1 and VerbNet 3.3,
expands seed relation cues through synsets and VerbNet classes, extracts
noun-phrase n-grams, and sends every candidate through
`rheo_reason::candidates::gate`.

```text
$ cargo test -p rheo-read --test hiley -- --nocapture
hiley reader: pages=5 sentences=75 gold=11 candidates=1276 recall=11/11
  candidate_matches=12 candidate_precision=0.0094 admitted_candidates=12
  admitted_claims=11 admission_precision=1.0000 spans=12/12 span_coverage=1.0000
wordnet: lemmas=147982 noun_synsets=82192 verb_synsets=13789 cues=498
verbnet: classes=329 verbs=4577 cues=1632
sources: pattern=783 wordnet=41 verbnet=452
```

The reader is high-recall; the gate is exact. K1 candidate ids are n-gram keys.
K2.0 added a sense-indexed cue lexicon (43 admitted cues from 13 seeds) and a
31-question Dune gate: 31/31 exact, zero false accepts. K3 adds page/sentence
pattern parses for definitions, active/passive relations, and explicit negation;
the 24-row gold is 20/20 at precision/recall 1.0 per pattern. K5 adds
`rheo-read --review`: accepted proposals become profile/event/role/narrative
fragments, and `ask` answers the new relation; rejected proposals stay negative
evidence. K2 frame/role mapping and K4 model/parser are deferred with triggers.
See [`decisions/0060-wordnet-verbnet-reader.md`](./decisions/0060-wordnet-verbnet-reader.md)
and [`decisions/0063-dynamic-reader.md`](./decisions/0063-dynamic-reader.md).

### CLI (Phase J)

The root wrapper runs the CLI from a checkout:

```text
$ ./rheo-llm --version
rheo-llm 0.1.0
$ ./rheo-llm help pdf
usage: rheo-llm pdf <file.pdf> [options]
...
```

`pdf` delegates to `scripts/pdf-to-text.sh`; the output is page-marked text:

```text
$ ./rheo-llm pdf spec.pdf --first 1 --last 1 --out /tmp/spec.txt
engine=text pages=1..1 dpi=300 output=/tmp/spec.txt bytes=2146 elapsed=0s
$ head -3 /tmp/spec.txt
=== page 1 ===
Hermes Kanban
Multi-Agent Profile Collaboration for Hermes Agent
$ ./rheo-llm pdf spec.pdf --engine tesseract --first 1 --last 1 --out /tmp/spec-ocr.txt
rendering pages 1..1 at 300 DPI
engine=tesseract pages=1..1 dpi=300 output=/tmp/spec-ocr.txt bytes=2159 elapsed=2s
```

`--out -` prints text only; JSON reports output, bytes, and the script summary:

```text
$ ./rheo-llm pdf spec.pdf --first 1 --last 1 --out /tmp/spec.txt --json
{"bytes":2146,"engine":"auto","first":1,...,"ok":true,"report":"engine=text ..."}
```

The CLI tests use a fake `RHEO_PDF_SCRIPT` for deterministic wiring; the real
script is measured separately. See
[`decisions/0058-cli.md`](./decisions/0058-cli.md).

## Fold/unfold view (Phase 9)

`src/fold.rs` groups every `Support::Rule` proof node by canonical rule and
exposes a cut by predicate or query. It is a read-only view.

```text
$ cargo test --test fold_view -- --nocapture
fold view: rust folds=8 rule_nodes=21 ground_bytes=4201 folded_bytes=1280
  cut_nodes=2
fold view: dzogchen folds=3 rule_nodes=23 cut_nodes=4
fold view: 10k facts folds=1 instances=9999 build_ms=1.811
```

CLI:

```text
$ cargo run -- fold tests/gold/dzogchen-paths.rhl --predicate scoped_claim
cut roots=13 nodes=40 folds=1
rule 1: scoped_claim(?v0, ?v1, ?v2) :- asserts(?v0, ?v1), holds(?v2, ?v1), scopes(?v0, ?v2)
  instances=13 (partial)
```

See [`decisions/0052-fold-unfold-projection.md`](./decisions/0052-fold-unfold-projection.md).

## Table optimizer (Phase 8)

`src/table.rs` searches ordered lists and binary trees for pure finite tables,
verifies every class and branch, and minimizes unit condition evaluations.

```text
$ cargo test --test table_optimizer -- --nocapture
table optimizer: fizzbuzz classes=15 total=30 max=2 candidates=8
  decision=c3?(c15?(fizzbuzz:fizz):c5?(buzz:number))
table optimizer: access classes=16 total=30 max=4 candidates=282
  decision=banned?(deny:admin?(allow:member?(allow:owner?(allow:deny))))
```

Incomplete tables refuse; `max_candidates=1` returns `BoundExceeded`. See
[`decisions/0051-decision-table-optimizer.md`](./decisions/0051-decision-table-optimizer.md).

## FizzBuzz logic (Phase 7)

`tests/gold/fizzbuzz.rhl` hand-lowers three FizzBuzz decision tables over 15
residue classes.

```text
$ cargo test --test fizzbuzz -- --nocapture
fizzbuzz: residues=15 naive_total=41 reordered_total=47 nested_total=30
  dead_naive_fizzbuzz=yes equivalent=15/15 contradictions=0
```

The naive `%15` branch is dead; the flat reorder is correct but more expensive;
nesting `%5` inside `%3` is correct and cheaper. See
[`decisions/0050-fizzbuzz.md`](./decisions/0050-fizzbuzz.md).

## Death boundary (P3)

`tests/gold/dzogchen-death-temporal.rhl` models the death process as half-open
intervals over the discourse clock.

```text
$ cargo test --test dzogchen_death_temporal -- --nocapture
dzogchen death temporal: before=alive+boundary=dissolves+liberated+intermediate
  freed@boundary=inferred contradictions=0
dzogchen death temporal certificate: facts=6 proof_nodes=6 verify=ok
```

CLI:

```text
$ cargo run -- tests/gold/dzogchen-death-temporal.rhl -p "alive(yogi)" --as-of dz:p53
as of @src("dz:p53")
alive(yogi)  [observed @src("dz:p53") valid @src("dz:p53")..@src("dz:p54")]

$ cargo run -- tests/gold/dzogchen-death-temporal.rhl -p "alive(yogi)" --as-of dz:p54
as of @src("dz:p54")
alive(yogi)  [unknown]
  missing: alive(yogi)
```

State change is not contradiction; the certificate keeps the derived
`freed` interval. See
[`decisions/0044-death-boundary.md`](./decisions/0044-death-boundary.md).

## Proof-to-text (P2)

`src/realize.rs` emits one sentence from a proven atom, a lexicon phrase, and
the proof node's span. A missing phrase or span refuses; `Unknown` is silent.

```text
$ cargo test --test realize -- --nocapture
test sentences_are_grounded_in_proofs_and_spans ... ok
test missing_phrase_refuses_and_unknown_is_silent ... ok
```

CLI:

```text
$ cargo run -- tests/gold/dzogchen-paths.rhl --say --lexicon corpora/lexicon/dzogchen-paths.lex -p "scoped_claim(a, c_five_paths, s_dzogchen)"
In dzogpa chenpo, the text asserts that the five paths are completed in the
instant realization of intrinsic awareness.  [@src("dz:p50"), inferred]
```

`Unknown` prints the missing atom and exits 1; a lexicon without the phrase
exits 3 with `no lexicon phrase for ...`. See
[`decisions/0043-proof-to-text.md`](./decisions/0043-proof-to-text.md).

## P1 deterministic control (raw OCR)

`scripts/p1-control.py` is the page-specific baseline over raw pp. 53–54. It is
deliberately tuned to this slice; it is the ceiling the general proposer must
approach without a page table.

```text
$ cargo test --test p1_control -- --nocapture
P1 control: gold=63 proposed=53 matched=53 recall=0.8413 precision=1.0000
  missing=10 false_positives=0
  asserts: 20/20
  holds: 20/20
  supports: 0/7
  entails: 0/3
  grounds: 3/3
  paths: 3/3
  scopes: 3/3
  thesis_claim: 1/1
  refutes: 1/1
  obscures: 1/1
  manifests: 1/1
```

The ten misses are the seven support edges and three entailments.

## P1 frozen model gate (raw OCR)

`scripts/propose-dzogchen-death.py` freezes Qwen3VL-8B proposals from raw
pp. 53–54; `tests/p1_model_gate.rs` applies the same gate and the four probes.

```text
$ cargo test --test p1_model_gate -- --nocapture
  rejected 6: claim term absent from quote
  rejected 2: quote not on cited page
  rejected 5: unknown claim
P1 model: proposals=28 accepted=15 rejected=13 matched=15/63
  recall=0.2381 precision=1.0000 false_positives=0
P1 probes: refused=4/4
P1 rheom: check ok facts=15 proof_nodes=15
```

The model matched **15/63** atoms versus **53/63** for the control. It emitted
only `asserts`; no holds, scopes, grounds, paths, or argument edges. It does not
enter the default path.

## Dzogchen death and attainment (P1 gold)

`tests/gold/dzogchen-death.rhl` is the independent P1 gold for the signs of
attainment and the death process. It is authored from the pages, not from model
output, and is never shown to the proposer or gate. Source: PDF pages 53–54
(printed 82–83).

```text
$ cargo test --test dzogchen_death -- --nocapture
dzogchen death: facts=63 rules=3 queries=20 observed=9 inferred=6
  unknown=5 contradictions=0 spans=66/66
```

The slice carries the P1 probes directly: Thregchod holds its dissolution and
does not inherit Thodgal's; the basis/result identity is refuted, neither
asserted nor negated as a fact. See
[`decisions/0042-dzogchen-death.md`](./decisions/0042-dzogchen-death.md) and
[`brainstorming/2026-11-21-p1-model-admission.md`](./brainstorming/2026-11-21-p1-model-admission.md).

## Dzogchen lexicon ablation (R6.7)

`tests/dzogchen_ablation.rs` removes five values from every role in the
outer/inner lexicon and runs the same 45 records through the closed translator.
Affected records must refuse; unaffected records must stay exact.

```text
$ cargo test --test dzogchen_ablation -- --nocapture
R6.7 dzogchen ablation: ablated=5 affected=11 refused=16 unaffected=33
  exact=33 spans=33 restored=49/49
```

This is a safety gate: a missing value refuses instead of guessing. It is not a
held-out-vocabulary recovery gate; a Dzogchen definitional gate remains open. See
[`decisions/0035-dzogchen-lexicon-ablation.md`](./decisions/0035-dzogchen-lexicon-ablation.md).

## Dzogchen withheld vocabulary (R6.8)

`tests/dzogchen_withheld.rs` removes five source-only values from every
predicate role. A role-prefix proposer supplies candidates; the source-attested
gate `tests/gold/dzogchen-withheld-gate.tsv` attests only the five
`(predicate, constant)` pairs.

```text
$ cargo test --test dzogchen_withheld -- --nocapture
R6.8 dzogchen withheld: withheld=5 ablated=11 gate=5 recovered=5/5
  gate_accepts=5/5 false_accepts=0 refusals=4/4 no_gate_refused=5/5
  spans=5/5
```

Recovery and refusal are reported separately. The proposer is a deterministic
role-prefix normalization; the gate is hand-authored source attestation, not
open-domain induction. See
[`decisions/0037-dzogchen-withheld-vocabulary.md`](./decisions/0037-dzogchen-withheld-vocabulary.md).

## Unit propagation (R2)

`tests/unit_propagation.rs` builds a 35-rule fixture with 132 ground observed
guards. `Propagation::Off` is the reference join; `Propagation::On` lifts the
guards. The test asserts equal pointwise and state hashes, a ≥2× join-node
reduction, a proof step for every derived fact, and that an inferred ground
literal stays in the join.

```text
R2 unit: guards=132 join_literals=165->33 nodes=19283->2119 reduction=9.10x
         pointwise=ea60cf7d859e202b state=ff41488fab8d5c30 proof_equal=true
R2 proof steps: 67/67 derived facts checked
R2 certificate: 182947 bytes, independent check ok
```

Premise order can differ on a partially guarded rule, so the proof hash may
differ while the certificate stays valid. See
[`decisions/0010-unit-propagation.md`](./decisions/0010-unit-propagation.md).

## Branch view (R3.2)

`tests/branch.rs` covers the functional snapshot and the lazy `BranchView`. The
view borrows the base, stores the delta, and computes the transitive
affected-predicate closure. An unaffected query must answer from the base
without materializing. A positive-assumption affected query uses shared pages;
a retraction materializes the snapshot. Both must match the snapshot's state,
pointwise, and proof hashes.

`scripts/branch-bench.sh 10000 assume` measures 100 held branches on a
20,000-fact base. The `snapshot-affected` and `view-affected` modes query an
affected fact on every held branch. Three release runs, medians:

| 100 branches | Snapshot | Shared view |
|---|---:|---:|
| live RSS overhead | **1,946,080 KB** | **0–16 KB** |
| peak RSS | **1,992,108 KB** | **49,332 KB** |
| creation p50 | 90.41 ms | **0.109 µs** |
| affected query p50 | 4.821 µs | 5.632 µs |
| time to first affected answer | 90.41 ms | **5.74 µs** |
| shared / materialized | 0 / 100 | **100 / 0** |
| last state / proof hash | exact | exact |

Peak RSS falls **40.4×**, creation **~829,000×**, and time to a first affected
answer **~15,700×**. The warm affected lookup is 17% slower because it resolves
the delta first. Every run ends on state `cda4fa4be2fbf1b5`, proof
`4b3fce4918b0e295`, **20,002** facts and proof nodes. The unaffected `view` run
still holds 100 branches for **0–16 KB**, answers **100/100** from the base, and
pays one full materialization **20,908 KB / 72.8 ms**.

Retraction, negative assumptions, and stratified negation stay on the snapshot:
the measured `view-affected --kind retract` run is **1,922,928 KB / 79.2 ms**.
See [`decisions/0024-shared-branch-pages.md`](./decisions/0024-shared-branch-pages.md)
and [`decisions/0011-lazy-branch-view.md`](./decisions/0011-lazy-branch-view.md).

## Parser refusals (R0)

`tests/parse_refusals.rs` gives one case per refusal path. Each case asserts
`ParseError::line` and a message substring:

```text
$ cargo test --test parse_refusals -- --nocapture
parse refusals: 57 cases
test result: ok. 2 passed
```

Coverage: **57** cases, **53** `ParseError::new(` sites, **51** distinct message
templates, **0** templates without a matching case. A count tripwire fails when
a new error site lacks a case. Evaluation refusals such as a negative cycle are
covered by `tests/negation.rs`, not this gate. See
[`decisions/0023-parser-refusals.md`](./decisions/0023-parser-refusals.md).

## R0 gold corpus

`tests/gold/r0/` holds 20 programs with a companion `.expected` file;
`tests/r0_gold.rs` checks every query and tier in order.

```text
R0 gold: 20 programs, 28 queries; observed=7, inferred=9, predicted=0,
hypothesized=1, hypothetical=1, unknown=9, contradiction=1
```

The corpus covers observed/inferred/join, recursion/cycle, intervals,
contradiction/unknown, negative facts, aliases, quoted constants, stratified
negation, assumptions, multi-sort, repeated variables, constant heads, and
two-support rules. See
[`decisions/0022-r0-gold.md`](./decisions/0022-r0-gold.md) and
[`gold/README.md`](../tests/gold/README.md).

## Schema line numbers (R0)

`tests/schema_lines.rs` and the `tests/gold/schema-line-*.rhl` fixtures assert
`ParseError::line` and the rendered `line N:` prefix:

```text
$ rheo-llm tests/gold/schema-line-predicate.rhl
... line 4: fact uses undeclared predicate `nope`
$ rheo-llm tests/gold/schema-line-sort.rhl
... line 3: predicate `p` uses undeclared sort `ghost`
$ rheo-llm tests/gold/schema-line-arity.rhl
... line 4: fact `p` has arity 2, expected 1
$ rheo-llm tests/gold/schema-line-negation.rhl
... line 8: negative body variable `?y` is not bound by a positive literal
```

See [`decisions/0021-schema-lines.md`](./decisions/0021-schema-lines.md).

## Quoted constants (R0)

`tests/quoted.rs` covers `"Ada Lovelace"`, `"O'Reilly"`, `"St. John's"`,
`"back\\slash"`, and `"quote\"inside"`, plus a rule body with `"New York"`.
Canonical keys quote non-plain constants; the valid knowledge round-trips
through `.rheom` with equal state, pointwise, and proof hashes. A quoted alias
with a space merges and answers. Unterminated, invalid-escape, and empty
fixtures are refused.

See [`decisions/0020-quoted-constants.md`](./decisions/0020-quoted-constants.md).

## Declared sorts (R0)

`tests/sorts.rs` and the `tests/gold/sort-*.rhl` fixtures:

```text
$ rheo-llm tests/gold/sort-undeclared.rhl
rheo-llm: ... predicate `p` uses undeclared sort `ghost`
exit=3
$ rheo-llm tests/gold/sort-constant.rhl
rheo-llm: ... constant `bob` is used as sorts: agent, document
exit=3
$ rheo-llm tests/gold/sort-variable.rhl
rheo-llm: ... variable `?x` is used as sorts: agent, document
exit=3
$ rheo-llm tests/gold/sort-valid.rhl --stats
facts: 2 (observed 2, inferred 0, predicted 0, hypothesized 0, hypothetical 0)
p(bob)  [observed @src("a")]
```

A program with no `sort` lines uses predicate argument names as implicit sorts;
constant/variable consistency is still checked. The HTML5 category/content
overlap uses a shared `value` sort. See
[`decisions/0019-sort-validation.md`](./decisions/0019-sort-validation.md).

## Stratified negation (R1)

`tests/negation.rs` covers the rule body `!p(...)`:

- fail-closed negation with `closed blocked/1.` (`allowed(alice)` proves;
  `allowed(bob)` is `Unknown` because `blocked(bob)` is observed);
- lower-stratum ordering (`q` waits for the completed `p` stratum);
- negative dependency cycles (`p -> !r -> p` and `p -> !p`) are rejected;
- unsafe negative variables and bodies without a positive literal are rejected;
- undeclared closure and wrong-arity/duplicate closure declarations are rejected;
- retraction, branching, and a `.rheom` certificate that re-checks the absence
  and closure declaration.

The derived interval is the positive premises' intersection; absence is global
to the completed lower complex, not an interval complement. See
[`decisions/0018-stratified-negation.md`](./decisions/0018-stratified-negation.md)
and [`decisions/0027-explicit-closure.md`](./decisions/0027-explicit-closure.md).

## Real-text paraphrase compaction (R2)

`tests/gold/html5-paraphrase.rhl` restates the `<a>` entry from pages 14–16 with
body-order, alpha-renamed, duplicate-literal, and duplicate-fact variants, plus
two specific rules subsumed by the general forms.
`tests/html5_compaction.rs` requires equal `state_hash` and `pointwise_hash`
under compaction and against the base `html5-a.rhl` model.

```text
html5 paraphrase compaction: fact 1.38x, rule 2.67x, body 2.75x, clause 2.16x;
subsumed 2; state/pointwise equal
```

See [`decisions/0017-html5-paraphrase.md`](./decisions/0017-html5-paraphrase.md).

## Sort-aware aliases (R2)

`tests/aliases.rs` covers the parser gate: constants attested only in disjoint
model sorts cannot be aliased; same-sort aliases merge. Fixtures:
`tests/gold/alias-cross-sort.rhl` and `alias-same-sort.rhl`.

```text
$ rheo-llm tests/gold/alias-cross-sort.rhl
rheo-llm: ... alias @src("bad") a ~ b crosses sorts: element vs category
$ rheo-llm tests/gold/alias-same-sort.rhl --stats
facts: 1 (observed 1, inferred 0, predicted 0, hypothesized 0, hypothetical 0)
aliases: 1 (merged terms 1)
element(a)  [observed @src("a")]
```

See [`decisions/0016-sort-aware-aliases.md`](./decisions/0016-sort-aware-aliases.md).

## Predicate-local retraction (R3.1)

`retract_atom`/`retract_span` retain every unaffected fact and proof node and
run only rules whose head is in the affected predicate set. The canonical
structural `proof_hash` ignores insertion order and node ids, so the local graph
compares equal to a full rebuild. Unit tests cover a simple fixture and an
interleaved fixture where the local join-node count is below the full rebuild.

```text
100 retractions on 10k: p95 23.920323ms,
state/pointwise/proof hashes match rebuild, facts 9902
```

See [`decisions/0015-predicate-local-rederive.md`](./decisions/0015-predicate-local-rederive.md).

## Demo audit

`scripts/demo-audit.sh` and `tests/demo_audit.rs` run the counterfactual audit
through the CLI: base `link_element`/`interactive_element` proofs, the unknown
`violates(a,a)`, the branch assumption, span retraction with `--audit`, the base
`audit`, and the `.rheom` certificate check.

```text
link_element(a)         inferred, html5:p15
interactive_element(a)  inferred, html5:p15
violates(a,a)           unknown
branch violates(a,a)    hypothetical, @src("branch") + html5:p15
retract p15             retracted 7, proof verify ok, contradictions 0
audit                   proof verify ok, contradictions 0
check                   certificate ok; tampered state hash exits 3
```

The retraction's state hash equals a from-scratch rebuild without the p15
facts. See [`demo.md`](./demo.md).

## Certificates and benchmark (R7)

`.rheom` v3 is a deterministic line snapshot of the closed model, not the source.
`rheo-llm check` verifies:

- the topological proof DAG and interval containment;
- each rule step against its canonical head/body with a premise bijection;
- fact nodes against seeds, seed tiers, and rule-node tiers;
- root completeness, alias canonicality, and support spans/intervals;
- the declared `state_hash`, `pointwise_hash`, and `proof_hash`.

A tampered rule, span, tier, or hash fails even when the header is recomputed to
match the tampered body. `tests/rheom.rs` covers twelve cases, including branch/retraction snapshots,
loaded answer/query parity, and a 1k-fact round-trip. The full format and tamper model are in
[`decisions/0006-rheom-format.md`](./decisions/0006-rheom-format.md).

`rheo-bench` is the reproducible harness:

```bash
scripts/bench.sh --facts 10000 --samples 1000
```

It emits one JSON object with `machine`, `command`, `commit`, `state_hash`,
`pointwise_hash`, `proof_hash`, `parse_ms`, `closure_ms`, and
`open_*`/`point_*` p50/p95/p99 nanoseconds. Release 10k two-hop:
**parse 6.1–9.1 ms, closure 100.6–119.0 ms, open p95 359–474 ns, point p95 554–702 ns**.

Release 100k two-hop (P4 scale, 100 samples): **parse 144.8 ms, closure
960.8 ms, open p50/p95/p99 238/249/747 ns, point 395/426/955 ns**, peak RSS
**477,252 KB**, 199,999 complex facts. State `f630d4300c7e4be3`, pointwise
`0dd7f17c25639b08`, proof `1a421a32ddec78bb`. `pointwise_hash` is a streaming
region digest; the old per-boundary scan was quadratic and is deleted. See
[`decisions/0036-streaming-pointwise-hash.md`](./decisions/0036-streaming-pointwise-hash.md).

## Geometric bridge (R5, falsified)

The feature-gated PGA bridge passed numeric parity and rotor/translator
associativity, but failed the speed/simplicity gate: `inside` 100k was
**341 µs PGA vs 158 µs numeric**; transport 20k planes was **10.70 ms vs
39.96 µs**. The feature was deleted. Do not reintroduce it without a measured
win over the numeric baseline; see
[`decisions/0004-geometric-bridge-falsified.md`](./decisions/0004-geometric-bridge-falsified.md).

## Local source guides (LP and calculation)

`/sources/` is git-ignored. The first guide is **Carpentry for Boys** by
J. S. Zerbe (1914, public domain), used for book-grounded make-plan tests.

- Item: `https://archive.org/details/carpentryforboys00zerb`.
- Text layer: `carpentryforboys00zerb_djvu.xml`.
- Page markers are **scan pages** (`=== page 72 ===`); the printed page (`46`)
  is in the OCR header. A gold row cites the scan page and the quote.
- Reproduce:

```bash
curl -L -o /tmp/carpentry.xml \
  https://archive.org/download/carpentryforboys00zerb/carpentryforboys00zerb_djvu.xml
python3 scripts/djvu-to-pages.py /tmp/carpentry.xml sources/carpentry-for-boys.txt
```

Quantitative passages for LP tests: the table top is 42 inches; the facing
boards are 1 inch by 7 inches and 37/31 inches long; the mission chair seat is
16 inches; the armchair seat is 18 by 18 inches; the stool top is 12 by 12
inches with 14-inch legs. Bind a cited answer to a catalog `consumes` or
`produces` fact, solve `rheo-agent make`, and keep both the page span and the LP
certificate.

## The code round trip: fast loop, strict gate

`crates/rheo-reason/tests/round_trip.rs` is the fidelity harness. It reads every
function in `crates/`, explains it, projects the sentence, synthesizes, and
compares; a subset is compiled and evaluated.

```bash
# fast loop: explain + project + synth, no interpreter, no probes — 3.5 s
RHEO_FAST=1 RHEO_SKIP_PROBES=1 cargo test -p rheo-reason --test round_trip -- --nocapture

# gate: the same with evaluation and the compile probes — 19 s at 8 workers
RHEO_PROBE_WORKERS=8 cargo test -p rheo-reason --test round_trip -- --nocapture

# one file, while iterating on a body
RHEO_ONLY_FILE=plugin-api/src/action.rs ...
```

Measured on 386 files: the fast loop 3.5 s, the full loop 19 s. An earlier
version took 18 minutes for the same corpus because a masked `fn` (one quoted
in a doc comment) hit `continue` before the scan offset advanced: an infinite
loop, not a slow algorithm. Advance the cursor first, then skip.

Two rules the harness itself obeys:

- A `fn` inside a string or a comment is data, not a body (`code_mask`). A
  fixture that quotes a program must not be reproduced as one.
- `wrong` must be zero. A probe that cannot resolve a name from the module
  (a helper, a constant, a trait import) is `inconclusive`, never `wrong`.
- A probe whose stderr says rustc saw different bytes than the harness compared
  (`non-printing characters`) is `inconclusive`: the probe, not the body, is
  suspect. Open item: print the probe bytes and diff them against the body.
- Evaluation is bounded: both `for` and `while` stop at 100,000 iterations and
  return a named error, so a body whose sample loops past that is
  `inconclusive`, not a hung harness. An interpreter without a budget is a
  robustness hole, not a speed problem.

## Reading class: exact is not understood

The round trip prints a second line beside `exact`:

```text
reading-class: law=N span=N quoted=N | exact-law=N exact-span=N exact-quoted=N
```

`law` is a body read as clauses (bindings, loops, guards, reductions); `span`
is a body the reader names as one expression without decomposing it; `quoted`
is a statement or block restated verbatim. Only the first is the engine's
fragment. The counts are printed, not asserted, so a change that trades a law
body for a span still shows in `exact` and here.

Measured 2026-11-29 (workspace, full run): 3398 exact, wrong 0;
law 1935, span 1039, quoted 825 explained; exact-law 1707, exact-span 926,
exact-quoted 765. The real-dependency scan is the other side: 54.5% of its
mapped functions are span-read.

## The published TypeScript corpus

The old 20-file dist scan has no committed script or sources, so its `421/455`
figure is retired. The live corpus is local and hash-pinned:

```bash
scripts/scan-published-ts.sh
# published corpus: 32 files, hashes verified
# 233 functions · 233 exact · 233 token-equal · 0 not exact · 0 refused
```

`scripts/published-ts.lock` names the files and their SHA-256. The packages are
pathe 2.0.3, fdir 6.5.0, fast-glob 3.3.3, braces 3.0.3, empathic 2.1.0, defu
6.1.7, fastq 1.20.3, fill-range 7.1.1, hookable 6.1.2, is-glob 4.0.3, merge2
1.4.1, picomatch 4.0.7, tinyexec 1.4.0, and micromatch 4.0.8, installed under
`tmpagent/tinyglobby/node_modules` (or `tmpagent/pathe`). A missing file is a
failure, and a changed hash is a new corpus that needs a new lock; the count is
never updated silently.

The flat form carrier closed five of the eight misses: a brace-less guard or
branch now stays brace-less through `Sequence` and `Stmt::When`, and a flat
state guard keeps its form through `Block`. All eight are closed structurally, and the expanded 233-function slice is
233/233 exact with 0 refusals. A `let`/`var` for-of binding keeps its
declaration; `const` is the default for a bare pattern. No mechanism cue is
missing.

## Scoped tests (the edit loop)

`scripts/test_scope.sh [base]` runs only what a change can reach: a crate's lib
tests for a `src/` change, and the exact target for a changed `tests/<stem>.rs`.
The hiley change measured **11.5 s** scoped versus **3:46** for the full
498-target gate. A reader `src/` change that alters sentences or ranking also
needs the corpus tests it can reach, named by the author; the full gate
(`scripts/test_scope.sh --full`) is for a cross-crate refactor or a release,
and it stays the honest denominator.

## Known reds (published)

The default gate (`scripts/gate.sh`) is green over **498 targets in ~3:36**
with `--no-fail-fast` (2026-12-10). One corpus gold is `#[ignore = "…"]`
with its measured cause; `scripts/gate.sh --strict` runs them and fails.
No gold was edited to fit.

- `bohm_gold` — exact **9/21**, **0 false citations**; the gold passage is not
  the reply's definition (answer selection, rules 353/354). A page-diverse
  definition evidence (one best sentence per page, 30 pages) gained one exact
  with no false citation; the remaining 30-row cap is the sound trade (50 adds
  31 false citations).

A fix lowers the cause and removes the attribute. A nested `error: test failed`
line inside `lookup_apply` is the fixture's **expected** mutant run, not a
failing target.

## What not to test yet

Full natural-language understanding; defaults and "usually"; aggregates;
function symbols; equality axioms; negative heads; GPU; mmap; the REPL. These
are later features with their own gates.

## Gate isolation

- Run the gate **without `CARGO_TARGET_DIR`** (the script scrubs it for each
  test binary). The fixture tests create throwaway crates; when they inherit a
  shared target dir, the verifier can run a stale binary of another crate that
  happens to share the package name, and a write is kept because someone else's
  tests passed. Each fixture also carries its own package name.
- A cold LSP graph needs a larger `RHEO_LSP_READY_MS` than the 20 s default on
  a loaded machine; the refusal names the knob.
- A commit is checked from a **clean checkout**, not only in the shared tree:
  a file can compile locally and be missing its committed dependency (`HEAD`
  once failed to build `rheo-serve` because `audit_report` lived only in the
  working tree).

V9 adds the field-authority witnesses: cascade retraction and round-trip
`FieldProjection` views for `Spec`, `CoreIR`, `Complex`, `ProofGraph`,
`FeatureSpec`, `Obligations`, `Closure`, `DiscourseGraph`, `FieldReport`,
`MovementField`, and `AnswerEnvelope`; whole-context candidate reading in
`rheo-reason::reading`; capability-form order checks for codegen obligations;
strategy/oracle feedback; and the `rheo-cli --test v9_field` fixture. Measured
gates are recorded in `tasks.md` and decision 0232.

V10 adds the active-learning witnesses: `LearningLedger` as a round-tripping
`FieldProjection`; causal codegen revision targets from active-information
premises and order connectors; failed/restored outcome feedback that retracts
causal forms without touching advisory or unrelated forms; and the bounded
adaptive re-enfold retry loop with an unchanged-plan refusal. The cross-surface
fixture is `rheo-cli --test v10_learning`; measured gates are in `tasks.md`
and decision 0233.

Phase 10.10 adds `rheo-code::realization`: capability forms plus unfold
adapters selected through the order law, a `realization_field` with cascade
retraction, alternative rejoin (or named exhaustion refusal), and
`FieldProjection for TestPlan`. The user-facing fixture is
`rheo-cli --test v1010_realization`; `rheo generate` and `rheo build` exercise
the lattice through their CLI suites.

V11 adds live-loop witnesses: candidate-level fix/repair outcomes and real
compiler/test `Attempt` traces (`rheo-repair --lib`, including
`search_returns_each_real_candidate_outcome_in_order`); real build-test failure
outcomes and bounded re-enfold retry (`rheo-cli --test outcome_loop`); shared
whole-context candidate resolution in propositional and first-order readers;
and `Hypothetical` field-projected abductive probes with CLI JSON/text
(`rheo-reason --test abduce_unknown`,
`rheo-cli --test ask truth_query_unknown_gaps_expose_hypothetical_abductive_probes`).
Measured gates are in `tasks.md` and decision 0235.

V11.3 user-testing fixes add MCP read-only/annotation witnesses
(`rheo-cli --test mcp read_only_ask_refuses_build_and_publishes_tool_annotations`),
attached truth/consistency and apply-suffix service tests
(`rheo-serve --lib`), and the Rust trailing-modifier refusal
(`rheo-rust --lib spec_rust::quantifier_test::an_unmodeled_reduction_modifier_is_refused_not_dropped`).
Live experiments live under `tmpagents/usertest-v11-*`.
