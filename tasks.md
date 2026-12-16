# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-15.** The completed form/domain-learning ledger is
> archived at
> [`docs/archive/tasks-2026-12-15-form-domain-learning.md`](./docs/archive/tasks-2026-12-15-form-domain-learning.md).
> Design notes remain in [`docs/plan-learning.md`](./docs/plan-learning.md).
>
> **Focus: one learning ledger.** Both models and every report become
> projections of one append-only, content-addressed event chain. §1 and §2 are
> complete; §3 is the next structural move.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier. A claim is not done because it prints a proposal; it is done when a
> cited witness, a gated write, and an oracle agree.

## Review baseline (evidence, 2026-12-15)

- **Domain model v27**: 29 library books + 7 blessed packs = 36 analyzed;
  **13 active domains** (7 blessed + auto `html5`, `bash`, `go`, `rust`,
  `ethics`, `bun`); **11 auto candidates: 6 admitted, 5 `covered_by`, 0
  auto-quarantined**; held-out **677/694**; **58 contributions** (26
  `invokes_command`, 27 `uses_term`, 5 `covered_by`); 188 candidates, 14
  expectations, 20 plans, 2.8 MB model; `model verify` passes.
- **Per-book domain status**: 6 admitted, 5 `covered_by`, 18
  `no_structured_surface` (dictionaries, poems, novels, essays, law/logic prose,
  math/physics prose, philosophy). The current ceiling is structural, not
  threshold tuning: 18 books have no structural domain reader.
- **Shape model v7**: **115 shapes / 17 schemes**, **1,347 surface bindings**,
  **247 relations** (115 `binds_surface`, 66 `generalizes`, 66 `specializes`),
  **238 sections**, 652 KB. Every library source contributes shapes (20–74 per
  book), but shapes are unevenly useful:
  - broad prose shapes dominate: `claim` 38, `argument` 25, `definition` 12,
    `contrast` 12, `example` 8, `query` 6;
  - concrete structural forms are sparse: `conditional` 3, `rule` 2,
    `reference`/`proof`/`theorem`/`lemma`/`proposition`/`corollary`/`axiom`/
    `equation`/`component` each 1;
  - only 37 shapes are generalized; **0 domain cross-links** (`links: []`);
  - shape provenance covers all 29 books but only OpenLogic (69), Calculus
    (262), Go (40), 1984 Clifford (26), Undivided (20), geometric algebra (15),
    bash (9), Hiley (8) carry repeated section forms.
- **Main gaps**:
  1. Separate per-book ledgers repeat concepts, rules, and aliases; duplicate
     detection is name-family heuristic, and cross-book conflicts are not
     first-class receipts.
  2. Training is a static extractor pipeline: shape/domain models inform hints
     but do not drive hypothesis exploration, curriculum, usefulness ablation,
     or retraction of low-value patterns.

## 1. Shared canonical evidence ledger across books — BIG WIN 1 `[x]`

**Requirement.** Make every learned term, relation, claim/rule, and shape
contribution land in one canonical, content-addressed evidence graph. Identity is
canonical form + provenance, not book/domain name. Evidence support is distinct
sources/sections with spans; conflicts are receipts, never last-writer wins.

**Why super-intelligent.** One graph makes learning cumulative across the
library: books reinforce or contradict each other instead of silently creating
near-duplicate domains, aliases resolve once, duplicate/covered_by becomes
evidence overlap rather than string similarity, and domain/shape proposals can
be validated against the whole library before admission.

**Slices.**

- [x] 1.1 Canonical term ledger slice. `DomainModel.terms` stores content-
  addressed `CanonicalTerm` rows (canonical name/id, unique kind or `conflict`,
  observed aliases, domain ids, source keys, support, kind/domain map) built
  from active non-retracted domains; verify rejects stale/tampered ledgers;
  `model domains --json` exposes terms and conflict count. Shape slots still
  refer to local labels and will be linked in a later slice.
- [x] 1.2 Claim/rule fingerprints. `DomainModel.fingerprints` stores content-
  addressed `ClaimFingerprint` rows (kind, normalized formula/template,
  canonical first-appearance slots, distinct-source support, sources, domain
  ids, exact `ClaimSpan` source/hash/locator). Rules/equations normalize
  variables to `?x`/`?y`/`?z` and whitespace; explicit claim units map to
  `claim(name)` and ground facts to `pred(args)`. Verify replays the ledger;
  two-book fixture merges support and exact spans. Conflicting spans become
  named receipts in 1.3.
- [x] 1.3 Conflict and consistency receipts. `DomainModel.conflict_receipts`
  names term kind conflicts, alias collisions, contradictory claim/rule
  polarity, and refused/quarantined candidate conflicts with witnesses and
  spans. Candidate contradictions route through `candidate_contradiction` and
  are refused with `counterexample:contradiction:*`; cross-domain polysemy stays
  witnessed as `record` receipts (never silently overwritten). Verify replays
  the receipt ledger. Library v30: 21 term kind conflicts recorded; candidate
  conflict fixture asserts `action: refuse`.
- [x] 1.4 Evidence-based duplicate/covered_by. `evidence_overlap` compares
  canonical term sets and candidate claim fingerprints under the same schema
  (>=3 shared terms or >=2 shared claims, >=50% Jaccard), retaining exact/
  similar-name checks first. `covered_by` contributions carry a verified
  witness (`name_exact`/`name_similar`/`evidence_overlap:...`); verify recomputes
  evidence overlap and evidence locator support, blessed targets stay untouched,
  and evidence merges only through admitted candidate evidence. Dissimilar-name
  duplicate fixture proves `covered_by` without overwriting the target.
- [x] 1.5 Readers/report wiring. `DomainModel::ledger_stats` publishes term/
  fingerprint support histograms, kinds, receipt kinds/actions, and
  `covered_by` witness partitions. `model domains --json` includes the ledger
  plus raw terms/fingerprints/receipts; `model verify --json` reports ledger
  counts; `model stats` (JSON/text, shape-only or domain-only) includes domain
  ledger stats; `train domains`/`train library` reports include `ledger`.
- [x] 1.6 Fixtures and library measure. Alias unification, two-book claim/
  rule support, kind/alias/contradiction receipts, candidate-conflict
  refusal/quarantine receipts, evidence-overlap `covered_by` (dissimilar names
  + tamper rejection), retraction inheritance, fresh-dir deterministic replay,
  and 1,280-term/262-fingerprint/21-receipt library ledger are covered.

**Falsifier.** The same canonical fact is learned twice under different names;
a spelling variant changes identity; a conflict picks a last writer; a
covered_by link has no shared evidence witness; or a canonical ledger entry
cannot be replayed to its source spans.

## 2. Model-guided active exploration and usefulness loop — BIG WIN 2 `[x]`

**Requirement.** Let the shape and domain models drive what training explores
next, then keep only what improves held-out performance: rank candidate
sections/sources by expected value, propose extraction hypotheses with replay
witnesses, test on held-out sections/sources and counterexamples, and record an
ablation showing whether the learned shape/domain actually helps.

**Why super-intelligent.** This closes the loop from passive digestion to
scientific learning: the model asks where its uncertainty is highest, proposes
cheap deterministic hypotheses, validates them against held-out evidence and
contradictions, and attributes any gain to a specific shape/domain/rule. It
avoids both brute-force scanning and unfalsifiable "learning" that only grows
model size.

**Slices.**

- [x] 2.1 Curiosity scoring. `explore::curiosity_score` scores each source
  and its form-bearing sections from uncovered/low-support forms, low-support
  shapes, high form density without a domain, conflict-receipt spans, and
  unresolved manifest refusals; `curiosity_order` sorts deterministically by
  score then source key.
- [x] 2.2 Hypothesis proposals. `explore::propose_hypotheses` proposes
  text-free `StructuredUnit` ids from explicit theory blocks and line forms
  with exact locators; `route_extraction_hypotheses` routes accepted novel
  units through `apply_structured_units`/admission replay; no LLM in the path.
- [x] 2.3 Held-out/counterexample gate. `evaluate_hypotheses` checks
  cross-source/held-out kind->role consistency, replays, and active term
  counterexamples; acceptance requires admitted extraction with no held-out
  precision/recall regression; named causes (`held_out_unseen`,
  `held_out_precision:*`, `counterexample:term_kind*`, admission causes) are
  recorded and rejected proposals leave extraction unchanged.
- [x] 2.4 Usefulness attribution. Recorded on/off ablations: domain claim
  extraction and schema routing with shape hints on/off, rule-conclusion
  (`uses`/`has_component`) proof derivations, form retrieval from supported
  cues, and per-hypothesis unit utility. Low-utility hypotheses are rejected
  and single-source shapes remain witnessed but rank below supported shapes.
- [x] 2.5 Curriculum/progress. Domain training orders inputs by curiosity
  score and streams curiosity, hypothesis decisions, and existing progress;
  `train domains`/`train library` reports include `exploration` (curiosity,
  hypothesis table, per-scheme held-out precision/recall, ablations,
  exchanges) and print it in human output.
- [x] 2.6 Two-way exchange. Shape hints rank domain sections and emit
  `ExchangeRecord`s (shape-model -> domain-model) persisted in the domain
  manifest; `absorb_domain_forms` records domain-model -> shape-model
  exchanges in the shape manifest; both manifests verify records require
  `domain_neutral && evidence_gated`; `model domains --json` exposes combined
  exchanges. Shape semantics remain generic and domain models evidence-gated.
- [x] 2.7 Fixtures and library trial. Fixtures cover curiosity ordering,
  held-out acceptance/rejection, counterexample refusal with unchanged
  extraction, useful unit ablation, exchange verification, and deterministic
  scheme held-out stats. Library v32 trial: 36 ordered sources; 64 hypotheses
  (12 accepted, 52 rejected: 26 precision 0, 24 unseen, 2 recall 2600 bps);
  held-out checked 2027/matched 902; 8 shape_hints exchanges; ablations
  domain_claim_extraction useful 2/neutral 6, schema_routing useful 8,
  form_retrieval useful 8/witness-only 5, proof_derivation neutral 2; model
  verify passes (13 domains, 115 shapes, 238 sections, 262 fingerprints, 1280
  terms, 21 receipts).

**Falsifier.** Exploration admits a pattern without held-out/counterexample
evidence; a rejected pattern changes future answers; usefulness is claimed
without an on/off ablation; shape/domain exchange leaks domain semantics into
the shape model or stores prose; or the same training run is non-deterministic.

## 3. One append-only learning ledger — BIG WIN 3 `[x]`

**Requirement.** Every learned, proposed, judged, conflicted, exchanged, or
ablated fact is one content-addressed event in a shared ledger. Shape/domain
models, manifests, stats, and exploration reports are projections of that
chain; replay and verification need no source text. No subsystem writes learned
state through a side channel.

**Why super-intelligent.** One chain replaces several partial replay/cache laws
and repeated extraction paths. Model diffs become ledger diffs, retractions and
quarantines become reversible views, cache hits key on event inputs, and
training reports stop being separate truth stores.

**Slices.**

- [x] 3.1 Shared ledger core. `rheo_host::ledger::LearningLedger` persists
  `learning-ledger.rheom` atomically; events (`observe`, `propose`, `judge`,
  `conflict`, `exchange`, `ablation`) are linked by parent ids and hashed into
  `ledger_id`. `verify` rejects tamper/reorder/drop; `append_once` keeps
  repeated runs idempotent. Unit fixtures cover chain determinism, tamper
  detection, idempotence, projections, and round-trip persistence.
- [x] 3.2 Domain learning writes through the ledger. Domain training emits
  `Observe` for admitted evidence, `Propose`/`Judge` for hypotheses,
  `Exchange` for shape hints, `Ablation` for usefulness records, and `Conflict`
  for receipts; domain manifest exchanges are projected from `Exchange` events;
  `model ledger --json` and `model verify --json` expose the chain. Fixtures
  assert equal fresh runs have equal ledger ids/events and tampering fails.
  Local migration: 45 events (21 conflicts, 15 ablations, 9 exchanges), 68 KB.
- [x] 3.3 Shape learning writes through the ledger. `absorb_domain_forms`
  records `domain-model -> shape-model` `Exchange` events and projects its
  manifest exchanges from the ledger; shape training now emits one `Observe`
  per processed source, stores its event id in the source row for cache
  validation, and projects shape manifest exchanges. Library v33: 29/29 shape
  source rows carry ledger events; shape retrieve ablation + project verify.
- [x] 3.4 Cache and single-extraction path. Cache hits require the source's
  ledger observation event in addition to digest/extractor checks; shape/domain
  training emit one `Observe` per processed source; structured ingestion is
  authoritative with `extract_guided` fallback only; shape-hint ablations reuse
  the baseline extraction and recorded `hash=` ablation events on reanalysis
  instead of re-extracting off-counterfactuals; repeated library run skips all
  29/36 sources with unchanged ledger id.
- [x] 3.5 Pure fold and replay. `LearningEvent::Projection` snapshots final
  domain/shape models in the chain; `fold_domain_model`/`fold_shape_model`
  reconstruct verified models and ids without source text; `model verify`
  rejects projections whose folded id disagrees with the file model, and
  fixtures cover equal-run folds and tamper/reorder/drop rejection.
- [x] 3.6 Full report projection and library measure. `model stats`,
  `model domains`, `model findings`, and `model ledger` prefer folded ledger
  projections and expose ledger IDs/events; model/manifest files are
  verified materialized caches; clean state has 13 domains, 111 shapes, 61
  candidates, 349 ledger events including domain+shape projections (5.36 MB),
  all source rows event-backed, repeated cached run skips all 29/36 sources
  with unchanged ledger id.

**Falsifier.** Equal training runs produce different ledger ids; dropping,
reordering, or editing an event leaves the derived model unchanged or passes
replay; replay needs source prose rather than spans/events; a subsystem writes
model state without a ledger event; cache skips source processing without a
ledger witness; or ledger events store prose.

## 4. Unified finding graph across form, domain, and library — BIG WIN 4 `[x]`

**Requirement.** One canonical `Finding` unit projects the global library, the
shape/form model, and the domain model into a single answer path. A finding is
`(form, key, spans, support, tier, status)`: `form` names the structural shape
or scheme (term, claim, rule, equation, definition, proof, function contract,
construction …), `key` is the canonical term/claim fingerprint/structural
signature, spans are exact ledger witnesses, and support/status are derived
from distinct sources, held-out evidence, conflicts, and retractions. Library
search becomes discovery of candidate findings, shape cues route extraction to
candidate spans, and the domain model consolidates canonical keys; none owns a
second answer path.

**Why super-intelligent.** The library stops being a bag of documents to
search and the learned models stop being side artifacts. Every query resolves
to findings backed by the same spans, every learned form is judged by whether
it improves finding extraction or cited answer accuracy, and unresolved
questions become the next learning curriculum. Prose and code share one
finding shape: a document claim and a code contract are the same object with
different forms and spans.

**Slices.**

- [x] 4.1 Finding projection. `rheo_host::finding::Finding` projects term
  findings (canonical name, aliases, kind, conflict status) and claim/rule/
  equation findings (normalized template) with content-addressed ids over
  `(form, key)`, support/sources/domains/tier/spans/conflict receipts.
  `DomainModel::findings`/`lookup_findings` and `model findings [QUERY]
  [--json]` expose them; fixtures cover query resolution, span provenance, and
  conflict status.
- [x] 4.2 Library span attachment. `finding::attach_library_spans` matches term
  aliases and claim identifiers against library documents with word boundaries
  and attaches one exact `(source, source_hash, line:N, domain_id=library)`
  witness per document (bounded, deduped, support recomputed); fixtures cover
  source/locator attachment and `model findings` spans.
- [x] 4.3 One resolver for `ask`. Domain answers resolve findings first with
  attached library spans, return finding-derived answers for non-term findings,
  refuse conflicting findings by name (`finding_conflict`), and fall back to
  shape-span discovery (`shape_span_derived`) for supported forms without
  weakening cues; `--model-only`/`--library-only`/default are explicit policies
  on the resolver. Fixtures cover shadowing, library spans, policy flags, and
  unknown refusal.
- [x] 4.4 Shape model as router/extractor prior. `route_shape_forms` selects
  supported forms by scheme/strong surface cues for span discovery;
  `form_efficacy` ranks forms over projected findings (`useful`/`router_only`/
  `witness_only`) and `form_passes_pareto` gates admission; `model findings`
  reports form efficacy; fixtures verify ranking/rejection.
- [x] 4.5 Learn from unresolved findings. Unmatched model questions emit
  text-free `Unresolved` ledger events (`query_key`, tokens, reason, model_id);
  `finding_curiosity`/`unresolved_curiosity` project low-support/conflict
  findings and unresolved questions into exploration curiosity; existing
  held-out/counterexample hypothesis gates and ablations record decisions in
  the ledger. CLI fixture verifies unresolved capture.
- [x] 4.6 One code/prose contract. `finding::code_findings` projects code
  operation/function-contract and documented-contract findings into the same
  `Finding` shape with exact line-range spans, `Observed` tier, and
  content-addressed ids; `model findings --code FILE` exposes them; code and
  prose findings share span/status shape and code-check projections remain
  line-narrowed.
- [x] 4.7 Library trial and simplification. Trial on 29 library docs + repo
  code: 1,542 findings (1,280 term / 248 claim / 14 rule; 1,521 admitted / 21
  conflict; 2,094 spans), query lookup exact (`clifford_algebra`), 34 code
  findings (31 operation / 3 contract, all admitted), form efficacy 1 useful /
  12 router-only / 4 witness-only, 21 conflicted terms refused by name;
  model-only is faster (~0.7-2.4 s vs ~2.9-3.2 s library), unknown/conflict
  refusals preserved, unresolved questions ledgered; shape/domain/ledger sizes
  0.67 / 3.38 / 5.36 MB; duplicate extraction and projector surfaces removed.

**Falsifier.** An answer has no finding span; the same question produces
different provenance shapes under model/library policy; a new form is kept
without held-out answer-level gain; unresolved questions do not enter the
curriculum; a second retrieval/answer authority remains; or prose enters the
ledger/models.

## User-testing findings (2026-12-15)

Tested CLI prose/code flows against the local library and a scratch model dir
(two theory books + one Rust file):

- **Fixed — duplicate extraction/noise candidate.** Shape-guided structured
  books were also extracted by `extract_guided`, creating a refused `domain`
  candidate per source and inflating candidate counts (e.g. alpha.md reported
  candidates=2 with one refused `domain`; beta likewise). Structured ingest is
  now tried first, with `extract_guided` as fallback only when it returns None.
  Regression fixture asserts 2 sources -> 2 candidates, 0 refused. Scratch CLI
  reports analyzed=2, promoted=1, covered_by=1, refused=0; clean library drops
  188 -> 61 candidates.
- **Fixed — blessed anchors must precede curiosity ordering.** Curiosity order
  processed high-curiosity library books before blessed packs, so `logic` and
  `constitution` promoted instead of linking `covered_by` to blessed
  `formal_logic`/`constitutional_law`, yielding 15 domains instead of 13.
  Blessed inputs are now processed first; library inputs remain curiosity
  ordered. Regression fixture checks the first SourceStarted key is `blessed:`;
  clean rebuild returns 13 domains and 5 covered_by.
- **Fixed — learned domain answers shadowed by library.** `rheo ask
  --model-only [--json]` now answers a bare question from `domain-model.rheom`
  even when library books exist; unmatched model queries return a named
  `model_unmatched` refusal (exit 1), and `--model-only` with a source path is
  refused. Fixture proves library-shadowed question still answers from library
  without the flag and from the model with it.
- **Fixed — bare `ask` positional parser with empty library.** Sentence-like
  single positionals now route as questions instead of becoming document names;
  `rheo ask --json "what is Zrel?"` with an empty library reports
  `no source named` rather than "`ask` requires a question".
- **Fixed — partial ledger recovery.** `ledger::repair_shape_manifest`
  reconstructs missing shape observation events from manifest rows and
  re-projects exchanges; `ledger::repair_domain_projection` migrates domain
  exchanges, clears stale domain source event ids for re-observation, and
  appends current conflict receipts. Domain training repairs shape projections;
  shape training/absorption repairs domain projections. Fixture covers a stale
  row on each side; both domain-only and shape-only recovery after ledger
  deletion pass `model verify`.
- **Fixed — code shape/application noise.** `function_line_range` in
  `rheo-code` powers line-narrowed model matches for `check <file>:<fn>`
  (file check still lists all lines); `operation` surface cues now include
  `fn`, `func`, `def`, `function`, and code extraction attaches cues from the
  declaration line. Scratch code model now records operation surface bindings;
  named check prints only the selected body's shape line.
- **Fixed — retraction of an evidence-overlap target failed verify.**
  `model retract <domain>` on a model with a `covered_by` witness of kind
  `evidence_overlap` failed because overlap recomputation excluded the now
  retracted target. `evidence_overlap` now derives target claims directly from
  the target domain/evidence, and retraction appends a `Retract` ledger event;
  `verify_domain_projection` checks retractions too. Fixture and scratch CLI
  retract now pass `model verify` (ledger gains `retract: 1`).
- **Fixed — weak shape cues hijacked unknown questions.** Shape-span discovery
  matched copula cues such as `is` in `what is missingtermxyz?`, returning a
  conditional span answer instead of `model_unmatched`; routing now ignores
  weak cues (`is`, `are`, `then`, `if`, `fn`, …) and requires a supported form
  name or strong cue. Unknown model-only queries refuse by name and record an
  `Unresolved` ledger event.
- **Verified good.** Tampered ledger fails `model verify` with exit 3
  (`ledger_id hash mismatch`); code `explain`/`audit`/`summarize` work; cached
  library rerun leaves ledger id unchanged; scratch training verifies clean and
  model answers include source digests without prose; `--model-only` human/JSON
  and named-check narrowing work.

## User-testing findings (2026-12-16): Rust CLI app

Scratch app `tmpagent/user-testing-2026-12-16/app` was built only through
Rheo's named-file action: hello-world Rust binary → `metadata [file]`
(size + last-modified time) → `--help`; `cargo` build/test, CLI edge cases,
and `rheo ask "audit <app>"` pass. Full evidence and proposal:
[`docs/plan-rust-user-testing.md`](./docs/plan-rust-user-testing.md).

- [x] **R1 Route-safe literal file actions.** `absolutize_documents` is
  quote-aware and resolves `--root` to an absolute path once;
  `writes_named_file` wins before spec/build/code-write routers
  (`spec.rs`, `code_prompts.rs::maybe_build`/`maybe_file_prompt`); `maybe_build`
  uses the effective root; multiline heredocs preserve an existing trailing
  newline. Tests: `crates/rheo-cli/tests/action_payload.rs` (relative root,
  payload containing `cli`/`match`/`for`/`using`, preview→write exact bytes,
  `write a file named`, fresh CWD, `create` program honors `--root`).
- [x] **R2 Learn program forms from corpus listings and prose.** Added
  `rheo-host::program` listing extraction (page-form `Filename:` and fenced
  blocks) with exact line maps and declared Rust API/effect cues paired to
  nearby prose spans. Listings feed the existing `extract_code`/CoreIR path;
  listing operation/construction shapes use LGG with verification and
  counterexample gates (`model.rs`). Rust domain induction learns
  `has_effect`/`provides_role`/`effect_role` facts and anchored laws instead
  of only heading `has_component` edges, and `normalize_document` preserves
  code lines/braces/labels instead of stripping them as page furniture.
  Measured on the local library: `model verify` ok; 245 shapes (110 operation,
  13 construction, 51 generalized), 13 active domains; Rust 269 concepts /
  269 relations / 9 facts / 3 laws with 9 `has_effect` witnesses (`env::args`,
  `env::var`, `read_to_string`, `File::open`, `println!`, `eprintln!`,
  `TcpListener`, `thread::spawn`, `ThreadPool`). Tests: `program.rs` unit
  tests, `domain_induct::rust_book_listings_learn_typed_effect_laws_with_spans`,
  `model::book_listings_learn_operation_and_construction_shapes_with_lgg`.
- [x] **R3 Hermetic dogfood fixture.** `crates/rheo-cli/tests/rust_cli_dogfood.rs`
  creates a fixture book and the Rust CLI only through Rheo's preview/write
  action gate, trains and verifies the shape/domain models from the fixture
  listings (asserting construction/operation shapes, `env::args` surface, and
  Rust `has_effect`/`provides_role` laws), then checks hello, metadata size
  against `stat`, `--help`, missing-file exit, `cargo test`, and `ask audit`.
  No source file is written directly by the test. Boundary: learned shapes
  are learned/verified but not yet a separate app generator; the literal-file
  action route is the current app writer.

## Guardrails

- `models/shape-model.rheom` and `models/domain-model.rheom` stay out of git
  (`/models/`, `*.rheom`). No source prose or verbatim definitions in models.
- One representation: reuse `Spec`/`Effect`/`Body`/proof/relation laws; no
  second inference engine, no embedding/LLM in the answer path.
- Observed never upgrades; learned shapes/domains are `Inferred`; unknown
  abstains; every answer carries span/source support.
- Auto-discovered examples stay witnesses; only explicitly normative source
  statements become rules. License is provenance only.

## User-testing findings (2026-12-16): generator routing and fresh apps

- [x] **Book-example prompts reach the attested planner.** `route::classify`
  keeps `make/create/write` sentences with the shell/code-example planner;
  `rheo-build` only claims sentences its grammar parses; `maybe_spec` yields
  to action sentences (no more `no document named 'a'` on "create a CLI that
  searches a file for a query"); `maybe_build` claims only the line-stream
  CLI family when a line predicate/count is named. Regression tests:
  `route::tests::{the_golden_route_table_is_stable,book_example_requests_route_to_the_action_planner}`,
  `code_prompts::tests::only_line_stream_cli_requests_take_the_lines_family`,
  `action_payload::book_search_cli_is_not_a_spec_document_or_line_counter`.
- [x] **Unnumbered headings and listing context.** `plugin-bash` recognizes
  title-case headings (with running-header filtering), tightens numbered
  headings, and keeps an outline word context so a subsection listing inherits
  its chapter's artifact words (`web server` finds the Rust server listing).
  Behavior matching uses inflected words (`serves` matches `Bun.serve`), and
  markup regions track balanced block roots across page breaks. Tests:
  `plugin-bash::tests::{title_headings_scope_unnumbered_rust_server_listings,inflected_behavior_selects_the_serve_listing,markup_block_preserves_nested_tags_across_a_page_break}`.
  Local prompt bank `cargo test -p rheo-host --test prompt_bank` is green
  (3/3), including web server, HTML form, shell loop, and Go/Rust examples.
- [x] **Fresh apps written only through Rheo's named-file gate.**
  - `tmpagent/user-testing-2026-12-16/rust-grep` — std-only minigrep CLI
    (`--ignore-case`, numbered hits, usage/missing-file errors). Verified with
    `cargo test` (4 passed), `cargo clippy --all-targets -- -D warnings`, and
    manual query/ignore-case/missing-file runs.
  - `tmpagent/user-testing-2026-12-16/html5-form` — two linked HTML5 pages
    (`index.html`, `confirmation.html`) with form/labels/input types, table,
    details, nav, and CSS. Verified with Python HTMLParser structure checks.
  - `tmpagent/user-testing-2026-12-16/bun-json-server` — `Bun.serve` JSON
    API (`server.js`): `/health`, `/api/items`, `/api/items/:id`,
    `POST /api/echo`, JSON 404/400. Verified live on Bun 1.4.4 with curl
    (JSON content-type/body and status codes).
- [x] **Bun JSON response composition.** `plugin-bash` extracts unlabelled,
  colon-introduced code snippets with balanced delimiters (`Bun.serve({ … })`)
  and the document's dominant source extension, so "serves JSON" selects the
  book's `JSON.stringify` + `Content-Type: application/json` server and
  "return JSON" substitutes the message literal. Tests:
  `plugin-bash::tests::unlabelled_json_server_snippet_is_attested`,
  `prompt_bank::bun_json_prompts_plan_a_json_response`.
- [x] **HTML markup selection and clipped extraction.** A predominantly
  markup corpus keeps only markup regions; clipped PDF lines with unclosed
  tags/attribute quotes are skipped; a requested markup object (`table`) with
  no attested region refuses instead of falling back to `html`; and
  `Host::plan` tries every library book whose name attests a request word
  (HTML5 Cookbook refuses a table, Pocket Reference supplies `<table>`).
  Tests:
  `plugin-bash::tests::{clipped_markup_attribute_lines_are_not_emitted,markup_object_without_an_attested_region_refuses,attested_table_markup_is_selected}`,
  `prompt_bank::a_table_page_uses_the_book_that_attests_table_markup`.
  Exact multi-route app files remain written through the named-file gate.


## User-testing findings (2026-12-16): live OpenAI service use

- [x] **Image attachments use Rheo image analysis.** `/v1/chat/completions`
  collects `image_url`/`input_image`/`image` and image `file`/`input_file`
  parts, saves bytes under `uploads/` (reusing identical bytes), and runs the
  same `rheo inspect-media --json` CLI path as `ask`/MCP. Text output keeps
  the CLI `advisory, not attested` header; JSON mode returns the assessment
  envelope; session follow-ups inherit the saved image after an advisory turn
  or an explicit image/attachment cue; `clear` is a barrier. Remote image URLs
  refuse by name. Tests:
  `serve::an_image_attachment_uses_the_advisory_vision_path`,
  `serve::an_image_file_part_is_inherited_for_a_follow_up`. Live probe:
  `Goat_Simulator_cover.jpg` returned `image: uploads/image.jpg (467x181)`,
  the advisory label, and box check; follow-up "What about the left side?"
  reused the saved image in the same session.
- **Observed good.** Live varied prompts: arithmetic (`17*23 = 391`), percent
  (`12.5% of 80`), unit conversion (`3 cups`), library definitions
  (`ownership in Rust`, `canvas element`), Rumi form retrieval, unknown
  refusal. Attached text documents stayed scoped to the session and answered
  definition/comparison questions; attached code/PDF paths unchanged.
- **Known reader boundary (not a service regression).** Natural prose event
  questions such as `What does the liver store?` on an attached note refuse
  with `no attested event kind for store`; the reader's clause grammar needs
  an attested predicate. Tracked as reader semantics work, not an attachment
  leak.

## User-testing findings (2026-12-16): service reader and catalog comparison

- [x] **Reader always available from the `rheo` build.** The `rheo-read` CLI
  implementation moved to `rheo_read::cli` with a thin `rheo-read` bin wrapper;
  `rheo` embeds the same entry and `reader_binary()` resolves to the running
  `rheo` binary when no explicit `RHEO_READ_BIN`/sibling binary is used.
  `cargo build -p rheo-cli` therefore builds a service whose prose reader works
  without a separately built `rheo-read`; `reader_contract` marks subprocess
  reader calls with `RHEO_READER_MODE=1`. Test:
  `action_payload::the_rheo_binary_runs_the_embedded_reader_cli`.
- [x] **Term comparisons fall back to the global catalog after attachments.**
  A conversation containing an unrelated attachment (e.g. `docs/brainstorming.md`)
  no longer scopes the liver/kidney comparison to that attachment: the service
  tries attached documents first, then the configured/global catalog scope;
  multi-document term comparisons render `passages: <left> / <right>` with both
  sides' attested definitions and the no-contrast-sentence note. Tests:
  `serve::a_term_comparison_falls_back_to_the_catalog_after_an_unrelated_attachment`,
  `rheo-read/tests/scope.rs::a_term_difference_is_not_a_document_comparison`.
