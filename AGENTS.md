# Agent wisdom — rheo-llm

**Before starting work, read every file below in full. Not a skim, not a grep,
not "the relevant sections".**

- [`tasks.md`](./tasks.md) — the construction ladder and current status.
- [`README.md`](./README.md)
- [`docs/whitepaper.md`](./docs/whitepaper.md) — the authoritative design.
- [`docs/philosophy.md`](./docs/philosophy.md) — the inherited ontology.
- [`docs/testing.md`](./docs/testing.md) — the corpus and gate plan.
- [`docs/demo.md`](./docs/demo.md) — the counterfactual compliance demo and translator boundary.
- [`training/README.md`](./training/README.md) — downloaded lexical resources; not reasoner training.
- [`docs/decisions/0001-logic-and-tooling.md`](./docs/decisions/0001-logic-and-tooling.md) — why Datalog, and why `egg`/Scryer are not the engine.
- [`docs/decisions/0002-schema-and-lexicon.md`](./docs/decisions/0002-schema-and-lexicon.md) — predicates are schema-defined; unknown terms refuse.
- [`docs/decisions/0003-materialized-table.md`](./docs/decisions/0003-materialized-table.md) — the finite closure is the table; SLG is deferred.
- [`docs/decisions/0004-geometric-bridge-falsified.md`](./docs/decisions/0004-geometric-bridge-falsified.md) — R5 measured and deleted; do not revive without a win.
- [`docs/decisions/0005-translator-gold.md`](./docs/decisions/0005-translator-gold.md) — the translator is exact, lexicon-driven, and measured on a 300-record gold; unknown terms refuse.
- [`docs/decisions/0006-rheom-format.md`](./docs/decisions/0006-rheom-format.md) — `.rheom` v1, the independent checker, and the tamper model.
- [`docs/decisions/0007-retrieval-lazy-falsified.md`](./docs/decisions/0007-retrieval-lazy-falsified.md) — R4.1: the table wins; lazy deleted; BM25/BFS are lab-only.
- [`docs/brainstorming.md`](./docs/brainstorming.md) — the dialectical brainstorming method and the Carmack/Hiley profiles.
- [`docs/brainstorming/2026-11-21-layer-plan.md`](./docs/brainstorming/2026-11-21-layer-plan.md) — the layer order: R4.2 encoding (met), then R6.1 evidence; R2/R3.2 conditional.
- [`docs/brainstorming/2026-11-21-engine-review.md`](./docs/brainstorming/2026-11-21-engine-review.md) — engineering review complete: P0–P4 and withheld vocabulary met; role projection deferred with no consumer.
- [`docs/decisions/0008-compact-encoding.md`](./docs/decisions/0008-compact-encoding.md) — the atom/string encoding that met the 50 MB gate.
- [`docs/decisions/0009-heldout-translator.md`](./docs/decisions/0009-heldout-translator.md) — the held-out translator split, metrics, and R6.2 boundary.
- [`docs/decisions/0010-unit-propagation.md`](./docs/decisions/0010-unit-propagation.md) — the ground-guard join plan, its 9.10× node gate, and the `Propagation::Off` reference.
- [`docs/decisions/0011-lazy-branch-view.md`](./docs/decisions/0011-lazy-branch-view.md) — the lazy branch view: affected-predicate closure and 1.84 GiB → 4 KB held-branch memory; 0024 adds shared assumption pages.
- [`docs/decisions/0012-definitional-gate.md`](./docs/decisions/0012-definitional-gate.md) — the R6.2 deterministic proposer + source-attested gate and its 12/12 / 5-of-5 evidence.
- [`docs/decisions/0013-model-proposer.md`](./docs/decisions/0013-model-proposer.md) — the frozen Qwen3VL-8B proposer, 12/12 proposal recall, and the gate boundary.
- [`docs/decisions/0014-affected-branch-benchmark.md`](./docs/decisions/0014-affected-branch-benchmark.md) — the affected-all baseline: 1.925 GB/100 branches, 84 ms/query; 0024 later beats it with shared assumption pages.
- [`docs/decisions/0015-predicate-local-rederive.md`](./docs/decisions/0015-predicate-local-rederive.md) — predicate-local retraction, the canonical structural proof hash, and the 23–27 ms p95.
- [`docs/decisions/0016-sort-aware-aliases.md`](./docs/decisions/0016-sort-aware-aliases.md) — the parser gate against disjoint-sort alias merges and its fixtures.
- [`docs/decisions/0017-html5-paraphrase.md`](./docs/decisions/0017-html5-paraphrase.md) — the real-text HTML5 paraphrase corpus and its state/pointwise compaction gate.
- [`docs/decisions/0018-stratified-negation.md`](./docs/decisions/0018-stratified-negation.md) — stratified negation-as-failure, strata validation, and the certificate absence check.
- [`docs/decisions/0019-sort-validation.md`](./docs/decisions/0019-sort-validation.md) — declared-sort validation, the optional closed vocabulary, and the shared HTML5 value sort.
- [`docs/decisions/0020-quoted-constants.md`](./docs/decisions/0020-quoted-constants.md) — quoted constants, escapes, canonical keys, and the `.rheom` quoted-atom tokenizer.
- [`docs/decisions/0021-schema-lines.md`](./docs/decisions/0021-schema-lines.md) — physical source lines for undeclared predicate/sort, arity, and unsafe negation.
- [`docs/decisions/0022-r0-gold.md`](./docs/decisions/0022-r0-gold.md) — the 20-program R0 gold corpus, `.expected` format, and 28-query runner.
- [`docs/decisions/0023-parser-refusals.md`](./docs/decisions/0023-parser-refusals.md) — 51 refusal cases over 47 `ParseError` sites, with a count tripwire.
- [`docs/decisions/0024-shared-branch-pages.md`](./docs/decisions/0024-shared-branch-pages.md) — R3.2b shared assumption pages: 1.946 GB → 0–16 KB, 40.5× peak, exact hashes.
- [`docs/decisions/0025-proof-upgrade-roots.md`](./docs/decisions/0025-proof-upgrade-roots.md) — alternate proof roots, tier normalization, and reachability after a proof upgrade.
- [`docs/decisions/0026-naming.md`](./docs/decisions/0026-naming.md) — `rheo-reason` engine, `rheo-llm` interface; package rename and CLI boundary.
- [`docs/decisions/0027-explicit-closure.md`](./docs/decisions/0027-explicit-closure.md) — `closed predicate/arity.` for NAF; strong negative facts exempt; `.rheom` v2 closure check.
- [`docs/decisions/0028-canonical-proof-roots.md`](./docs/decisions/0028-canonical-proof-roots.md) — all rule supports kept; canonical root by tier then structural hash; rule-order gate.
- [`docs/decisions/0029-hypothesis-labels.md`](./docs/decisions/0029-hypothesis-labels.md) — branch assumptions `Hypothesized`, consequences `Hypothetical`; `Predicted` reserved for forecasts; `.rheom` v3.
- [`docs/decisions/0030-translator-admission.md`](./docs/decisions/0030-translator-admission.md) — candidates are `Hypothesized` with a basis; the definitional gate is the proof obligation; admitted clauses are `Observed`.
- [`docs/decisions/0031-argument-corpus.md`](./docs/decisions/0031-argument-corpus.md) — 31-fact engine oracle and 36-record translator gold for claim, reason, scope, omission, and refutation.
- [`docs/decisions/0032-dzogchen-introduction.md`](./docs/decisions/0032-dzogchen-introduction.md) — 37-fact engine oracle and 42-record translator gold from the Dzogchen Introduction, PDF pp. 14–17.
- [`docs/decisions/0033-dzogchen-continuum.md`](./docs/decisions/0033-dzogchen-continuum.md) — 36-fact engine oracle and 41-record translator gold for tantra as continuum and the two stages, PDF pp. 17–19.
- [`docs/decisions/0034-dzogchen-outer-inner.md`](./docs/decisions/0034-dzogchen-outer-inner.md) — 40-fact engine oracle and 45-record translator gold for the three outer tantras and the outer/inner distinctions, PDF pp. 19–23.
- [`docs/decisions/0035-dzogchen-lexicon-ablation.md`](./docs/decisions/0035-dzogchen-lexicon-ablation.md) — removing five values refuses the 11 affected records; 29 unaffected stay exact; restored baseline 45/45.
- [`docs/decisions/0036-streaming-pointwise-hash.md`](./docs/decisions/0036-streaming-pointwise-hash.md) — streaming region digest; quadratic per-boundary scan removed; 100k percentiles recorded.
- [`docs/decisions/0037-dzogchen-withheld-vocabulary.md`](./docs/decisions/0037-dzogchen-withheld-vocabulary.md) — five withheld values recover 5/5 through an attested gate; 4/4 unattested probes refuse; zero false accepts.
- [`docs/decisions/0038-dzogchen-inner-tantras.md`](./docs/decisions/0038-dzogchen-inner-tantras.md) — 39-fact engine oracle and 44-record translator gold for the three inner tantras, PDF pp. 23–26.
- [`docs/decisions/0039-dzogchen-mengagde-trainings.md`](./docs/decisions/0039-dzogchen-mengagde-trainings.md) — 33-fact engine oracle and 38-record translator gold for the two Mengagde trainings, PDF pp. 45–46.
- [`docs/decisions/0040-dzogchen-paths.md`](./docs/decisions/0040-dzogchen-paths.md) — 39-fact engine oracle and 44-record translator gold for Dzogpa Chenpo and the five paths, PDF pp. 50–51.
- [`docs/decisions/0041-scope-composition.md`](./docs/decisions/0041-scope-composition.md) — scope is held, not ranged over; the composition gate removes 70 false projections after P0.1; 2 framing claims remain unscoped and 39 formerly missing claims are held.
- [`docs/decisions/0042-dzogchen-death.md`](./docs/decisions/0042-dzogchen-death.md) — 63-fact P1 gold oracle for death and attainment, PDF pp. 53–54; frozen model 15/63 versus 53/63 control, 4/4 probes refused, no default.
- [`docs/decisions/0043-proof-to-text.md`](./docs/decisions/0043-proof-to-text.md) — deterministic cited sentences from proven atoms; missing phrase or span refuses, `Unknown` is silent.
- [`docs/decisions/0044-death-boundary.md`](./docs/decisions/0044-death-boundary.md) — the death process as a half-open interval; state change is not contradiction; certificate keeps the derived interval.
- [`docs/decisions/0045-rust-ownership-probe.md`](./docs/decisions/0045-rust-ownership-probe.md) — 31-fact/8-rule Rust ownership probe; 13/13 rustc agreement, 7/7 cited rejections, no per-snippet rules.
- [`docs/decisions/0046-two-domain-composition.md`](./docs/decisions/0046-two-domain-composition.md) — Rust and Dzogchen share one complex: 331 declared facts, 11 canonical rules, 0 contradictions, 0 cross-derivations.
- [`docs/decisions/0047-rust-boundary.md`](./docs/decisions/0047-rust-boundary.md) — seven adversarial snippets; one new general rule covers move-while-borrowed, 7/7 rustc agreement, 9 rules, 29/29 spans.
- [`docs/decisions/0048-voice-coverage.md`](./docs/decisions/0048-voice-coverage.md) — every public proven answer speaks (95/95) and every unknown is silent (36/36) across six slices.
- [`docs/decisions/0049-rust-lowering-deferred.md`](./docs/decisions/0049-rust-lowering-deferred.md) — the hand-lowered Rust fragment stops before a parser; revisit on a real user snippet.
- [`docs/decisions/0050-fizzbuzz.md`](./docs/decisions/0050-fizzbuzz.md) — naive FizzBuzz has a dead 15 branch; flat reorder costs 47 checks, nested costs 30, both correct.
- [`docs/decisions/0051-decision-table-optimizer.md`](./docs/decisions/0051-decision-table-optimizer.md) — proof-carrying table optimizer; FizzBuzz 30 checks with proof, access 30 checks on 4 conditions, bounded search.
- [`docs/decisions/0052-fold-unfold-projection.md`](./docs/decisions/0052-fold-unfold-projection.md) — read-only FoldView and cut; 8 folds/21 rule nodes, 3.28× smaller render, 10k fold in 1.8 ms.
- [`docs/decisions/0053-agent-system.md`](./docs/decisions/0053-agent-system.md) — first working agent loop: cited plan, sandbox execution, observed effects, trace fold, held-out 3/3; git and Rust slices.
- [`docs/decisions/0054-learned-action.md`](./docs/decisions/0054-learned-action.md) — learned `venv_py` and HTML5 `write_video` laws admitted into catalogs and FoldView; held-out 1/1 and 4/4; plans validate.
- [`docs/decisions/0055-environment-grounding.md`](./docs/decisions/0055-environment-grounding.md) — probes ground the initial state; empty root plans `cargo new`, occupied root plans `cargo init`; trace records probes; one bounded replan after failure; unknown kinds and absent tools refuse.
- [`docs/decisions/0056-execution-boundary.md`](./docs/decisions/0056-execution-boundary.md) — read-only host, writable workspace, private `/dev`/`/proc`, no network; `cwd` is an observed effect; workspace-relative paths and safe tool probes.
- [`docs/decisions/0057-checked-admission.md`](./docs/decisions/0057-checked-admission.md) — admission refuses existing actions, builds the candidate, and optionally plans `--goal`; duplicate command/observe/probe keys refuse.
- [`docs/decisions/0058-cli.md`](./docs/decisions/0058-cli.md) — root `./rheo-llm` wrapper, grouped help/version, repeatable `-p`, and `pdf` extraction through `scripts/pdf-to-text.sh`.
- [`docs/decisions/0059-end-user-ask.md`](./docs/decisions/0059-end-user-ask.md) — `rheo-llm ask`: profile-driven entity/event rows, candidate gate, Dune scenes/end scope, and Hiley claims; no hard-coded domain flags.
- [`docs/decisions/0060-wordnet-verbnet-reader.md`](./docs/decisions/0060-wordnet-verbnet-reader.md) — K1 `rheo-read`: WordNet/VerbNet cue expansion, Hiley held-out 11/11 recall, admission precision 1.0, spans 12/12.
- [`docs/decisions/0061-dune-narrative-corpus.md`](./docs/decisions/0061-dune-narrative-corpus.md) — full Dune `.rhl` narrative corpus: 17 entities, 63 scenes, 6 events, coverage; ask validates against it including page/scene scope. Extended by 0062 to 18/63/7.
- [`docs/decisions/0062-role-aware-questions.md`](./docs/decisions/0062-role-aware-questions.md) — role-aware events and profile relations; possession patient/agent questions and intersections; Alia p79, 327-fact corpus.
- [`docs/decisions/0063-dynamic-reader.md`](./docs/decisions/0063-dynamic-reader.md) — K2.0 held-out questions 31/31; sense-indexed cues 43/3358; K3 pattern gold 20/20; K5 review → profile → ask; K2/K4 deferred.
- [`docs/decisions/0064-dynamic-book-ask.md`](./docs/decisions/0064-dynamic-book-ask.md) — no-profile document ledger: 18/18 Dune entities, 666 events/513 admitted, possession/kill answers, counts/most, cache; roster optional, no-roster target passes.
- [`docs/decisions/0065-nlp-library-boundary.md`](./docs/decisions/0065-nlp-library-boundary.md) — no hand-written English parser; `anno` with default features off, no ONNX; deterministic fallback and exact gate.
- [`docs/decisions/0066-robust-identity-events.md`](./docs/decisions/0066-robust-identity-events.md) — evidence-gated identity, 200-mention and 100-event golds, stable IDs, ambiguity, `--discover`, ledger cache, JSON/explain.
- [`docs/decisions/0067-daily-path.md`](./docs/decisions/0067-daily-path.md) — zero-flag `ask`, lexicon resolution, deterministic refusal hints, `--overview`, answers-only cache, OCR progress.
- [`docs/decisions/0068-closed-class-tokens.md`](./docs/decisions/0068-closed-class-tokens.md) — closed-class vocabulary as data; UAX #29 tokens; the binary ledger removed after measurement.
- [`docs/decisions/0069-anno-removed.md`](./docs/decisions/0069-anno-removed.md) — the anno comparison was a strawman; as a surface source it changes no gate, so it is removed; restore recipe recorded.
- [`docs/decisions/0070-ask-lexicon-cache.md`](./docs/decisions/0070-ask-lexicon-cache.md) — ask loads lemma membership only; 1147 ms → 49–53 ms with a flat artifact keyed by the lexicon directory.
- [`docs/decisions/0071-daily-cache.md`](./docs/decisions/0071-daily-cache.md) — cache keyed by path and size, written atomically, capped at 1 GiB oldest-first; 25/25 trial including a 407-page scan.
- [`docs/decisions/0072-agent-json.md`](./docs/decisions/0072-agent-json.md) — `ask --json` rows are fields (`page`, `quote`, `id`, `proof`), `reason` for failures, empty rows otherwise; `./rheo` alias.
- [`docs/decisions/0073-document-structure.md`](./docs/decisions/0073-document-structure.md) — explicit `Chapter N` headings become ledger scopes; `--chapter`/`--pages` filter the graph and the reply carries the scope; no structure refuses.
- [`docs/decisions/0074-yes-no-slots.md`](./docs/decisions/0074-yes-no-slots.md) — a yes/no claim compares slots, not names; the reverse of a true claim is `unknown`.
- [`docs/decisions/0075-scope-and-comparison.md`](./docs/decisions/0075-scope-and-comparison.md) — scope parsed from the question (page/chapter/section, flags as override), sections in the ledger, and same/differs across two scopes by canonical set difference.
- [`docs/decisions/0076-kind-admission.md`](./docs/decisions/0076-kind-admission.md) — event kinds are declared, not every WordNet verb; `RHEO_KINDS` extends; Dune 640 kinds → 71.
- [`docs/decisions/0077-answer-qualifications.md`](./docs/decisions/0077-answer-qualifications.md) — answers carry closure, later activity, and a derived temporal caveat; `remain` is not a comparison without two scopes.
- [`docs/decisions/0078-qa-pass.md`](./docs/decisions/0078-qa-pass.md) — a 28-query QA ledger over four documents; copula definitions, passages, document self-reference, and profile first/threshold.
- [`docs/decisions/0079-discocirc-review.md`](./docs/decisions/0079-discocirc-review.md) — DisCoCirc measured: pronoun resolution 0.45 precision (dropped), narrative projection 192× overview (dropped), normal form already satisfied by HTML5 compaction.
- [`docs/decisions/0080-profile-interval-state.md`](./docs/decisions/0080-profile-interval-state.md) — profile `state` relations and `--as-of`: latest state per entity, derived intervals, a synthetic return corpus, and a tie as unknown.
- [`docs/decisions/0081-dune-role-gold.md`](./docs/decisions/0081-dune-role-gold.md) — 48-row Dune relation/role gold; deterministic NP/clause parser: patient 0.08 → 0.98, exact 0.06 → 0.96; 2 structural rows residual.
- [`docs/decisions/0082-bohm-scientific-qa.md`](./docs/decisions/0082-bohm-scientific-qa.md) — 22 scientific/philosophical questions on *The Undivided Universe*; contents/index passages filtered, term questions and “what does X say about” handled.
- [`docs/decisions/0083-reader-certificate.md`](./docs/decisions/0083-reader-certificate.md) — `reader 1` observed-fact certificates; `--cert`/`check-reader`; every answer row has an event id or `src:` proof; tamper gate; Dune 166 KB/204 ms, Bohm 40 KB/52 ms.
- [`docs/decisions/0084-reader-certificate-authenticity.md`](./docs/decisions/0084-reader-certificate-authenticity.md) — `check-reader --rebuild` re-runs the profile/reader extraction; a resealed role swap fails; Dune 4.49 s rebuild, profile 31 ms.
- [`docs/decisions/0085-prompt-clause-rules.md`](./docs/decisions/0085-prompt-clause-rules.md) — last interrogative, matrix verb (relative/control), possessive head, coordinated entities; 30-prompt Dune gold 30/30 exact, 0 false answers; no model parser.
- [`docs/decisions/0086-heldout-generalization.md`](./docs/decisions/0086-heldout-generalization.md) — 46-prompt held-out gold on Atiyoga + HTML5: 31/46 (0.67), 0 false answers, target 0.90 not met; residual is evidence/identity/morphology; two-tier `auto` proposer (UDPipe first, no ONNX) is P2 after the deterministic fixes.
- [`docs/decisions/0087-consensus-question-form.md`](./docs/decisions/0087-consensus-question-form.md) — consensus gate: top-score kinds + primary/opposite entity; answer only when non-empty readings agree; 3 ambiguous prompts abstain, 4 controls correct; Dune 30/30 and held-out 31/46 unchanged at the time (34/46 after `0088`).
- [`docs/decisions/0088-definition-selector-attempt.md`](./docs/decisions/0088-definition-selector-attempt.md) — first definition-claim selector: 31/46 → 29/46, reverted; hyphen normalization kept 31/46 → 34/46 (0.74), 0 false; next is a blind third-document gold and a cue-only claim extractor.
- [`docs/decisions/0089-definition-cue-extractor.md`](./docs/decisions/0089-definition-cue-extractor.md) — blind Rust definition gold 7/20 (0.35), 0 false; cue-only extractor 9/20 but 46 34→32, reverted; superseded by `0090`.
- [`docs/decisions/0090-no-replacement-definition.md`](./docs/decisions/0090-no-replacement-definition.md) — additive definition claim: `Verdict::Definition` carries evidence; blind Rust 16/20 (0.80), held-out 36/46 (0.78) before P1.4; P1.4 and the role bridge reach 43/46; `0093` reaches blind 19/20; `0094` reaches 46/46 and blind 20/20; the claim is added, never substituted.
- [`docs/decisions/0091-short-name-identity.md`](./docs/decisions/0091-short-name-identity.md) — unique two-token first names resolve (`Gurney`, `Mipham`, `Duncan`); titles/ties/modifiers do not (`Paul`, `Baron`, `Bohr`); one-mention candidates are labelled mentions; held-out 43/46 after P1.4 and the role bridge (46/46 after `0094`); 0 false merges.
- [`docs/decisions/0092-event-set-consensus.md`](./docs/decisions/0092-event-set-consensus.md) — first/aggregate compare event sets; yes/no and comparison refuse a top-kind tie; blind 20/20 after `0094`; 378 tests.
- [`docs/decisions/0093-definition-sentence-boundary.md`](./docs/decisions/0093-definition-sentence-boundary.md) — heading-aware definition sentences, macro bangs, predicate naming, singular-conditional window; blind 15/20 → 19/20, held-out 43/46; `0094` closes both (46/46, 20/20).
- [`docs/decisions/0094-field-report.md`](./docs/decisions/0094-field-report.md) — derived whole-document field per region: roster, kinds, claims, definition sites; definition scope rank, phrase grouping, parenthetical transparency, possessive order; held-out 46/46 (1.00), blind 20/20 (1.00), 0 false, 374 tests.
- [`docs/decisions/0095-what-if.md`](./docs/decisions/0095-what-if.md) — checked counterfactuals: `<event-or-claim-id>=false` and `if`/`suppose`/`had`/`what if`/`without` prompts; retracted row, before/after, FNV-1a branch certificate; 12/12 changed, 0 unsupported; 378 tests.
- [`docs/decisions/0096-math-crate.md`](./docs/decisions/0096-math-crate.md) — `rheo-math`: exact `BigRational` arithmetic and optional `good_lp`+`microlp` MILP (MIT + Apache-2.0, pure Rust); `default-features=false` avoids `coin_cbc`; 9 math tests, 387 workspace; wired by `0097`.
- [`docs/decisions/0097-engine-math-wiring.md`](./docs/decisions/0097-engine-math-wiring.md) — exact calculation in `rheo-read` (`Verdict::Calculated`, 20/20 gold) and `rheo-agent solve <model.json>` (10/10 LP gold, transport CLI, certificate); 396 tests.
- [`docs/decisions/0098-make-plan-lp.md`](./docs/decisions/0098-make-plan-lp.md) — catalog `cost`/`consumes`/`produces`/`integer`/`supply`/`capacity`/`demand`; `rheo-agent make` builds an LP, checks demands/supplies/capacities, and certifies counts; three-goal gold 37/21/36; 397 tests.
- [`docs/decisions/0099-book-measurement-lp.md`](./docs/decisions/0099-book-measurement-lp.md) — `Verdict::Measurement` (span-attested number+unit; 6/6 guide gold) and `make --param` binding; first book+LP gold 119/18 board feet → cost 27, 2 tables/3 chairs; 401 tests.
- [`docs/decisions/0100-abstract-prompt-lp.md`](./docs/decisions/0100-abstract-prompt-lp.md) — exact-rational unit algebra (`units.rs`), robust interval `Spec` (`spec.rs`), domain-free prompt optimization (`optimize.rs`, 20/20 gold + document-grounded cutting), unit calculations, and `rheo-agent study`; 419 tests, 0 false.
- [`docs/decisions/0101-prompt-document-routing.md`](./docs/decisions/0101-prompt-document-routing.md) — the default command routes a positional reader document or an in-prompt `Use the file:` / bare path to `ask`; the clause is removed, `~` and `\ ` resolve, `.rhl` stays a program; 424 tests.
- [`docs/decisions/0102-procedural-how-to.md`](./docs/decisions/0102-procedural-how-to.md) — `Shape::HowTo` routes `how do/can/... i/you` and `how to` prompts to scoped, exact-tier passages (`passages, not a procedure`), checks quoted literals honestly, and abstains on unattested topics; `READER_VERSION = 19`, 425 tests.
- [`docs/decisions/0103-suggest.md`](./docs/decisions/0103-suggest.md) — opt-in `ask --suggest`: S1 verified ledger queries (`FieldReport`/`IndexReport`/`GraphReport` checked via `reply_with_text`) and S2 instantiated how-to templates from cited passages with explicit `basis` and `substitutions` (`suggested, not observed`); S3 permanently on hold; 425 tests.
- [`docs/decisions/0104-global-library.md`](./docs/decisions/0104-global-library.md) — library stays pure content (copied files + folder symlinks); a BM25 ledger caches embeddings keyed by relative path and `(size, mtime_ns)`; corpus `avgdl`, deterministic ranking, `--top N`; `rm` unlinks only.
- [`docs/decisions/0105-agent-plugin.md`](./docs/decisions/0105-agent-plugin.md) — the default `agent` plugin: action detection, numbered bash plan, approval, `bwrap` execution, and postcondition checks; `bash-help` merged in; `--agent` removed.
- [`docs/decisions/0106-rheo-lp.md`](./docs/decisions/0106-rheo-lp.md) — `rheo-lp` owns prompt arithmetic, units, and LP; `rheo-read` keeps the `Reply` adapter; CLI `math-lp` is a real pre-ledger plugin before `agent`; `--no-math-lp` removed.
- [`docs/decisions/0107-plugin-calc.md`](./docs/decisions/0107-plugin-calc.md) — `plugin-calc` owns exact arithmetic/units, registered before `math-lp`; `plugin-lp` is LP-only; `rheo plugins` is `calc, math-lp, agent`.
- [`docs/decisions/0108-plugin-bash.md`](./docs/decisions/0108-plugin-bash.md) — the bash grammar/executor moves from `rheo-reason` into `crates/plugin-bash`; `plan_action` is the plugin seam; the engine stays domain-free.
- [`docs/decisions/0109-single-cli.md`](./docs/decisions/0109-single-cli.md) — the separate `rheo-agent` CLI is removed; the only CLI is `rheo-llm`/`rheo` with the `agent` plugin; the catalog/LP/learn/study tools are historical.
- [`docs/decisions/0110-library-code-example.md`](./docs/decisions/0110-library-code-example.md) — an attested `Filename:` block in the selected library document seeds a heredoc write plus the page’s commands; approval required; no prompt-specific templates.
- [`docs/decisions/0111-counterfactual-shape.md`](./docs/decisions/0111-counterfactual-shape.md) — one shared counterfactual grammar (`rheo-reason::whatif_shape`): hypothesis before or after the question, trailing `if … had not …` / `without`, `could` as yes/no, positive conditionals refused; 447 tests.
- [`docs/decisions/0112-plan-resolution.md`](./docs/decisions/0112-plan-resolution.md) — one clause grammar for detection and planning; one-command steps; operands vs modifiers; stemmed set-cover flag resolution with documented values and subcommand help; attested-or-absent basis; lazy evidence; global `--root` lifted before routing.
- [`docs/decisions/0113-lsp-plugin.md`](./docs/decisions/0113-lsp-plugin.md) — `plugin-lsp`: rust-analyzer over stdio; symbols with signatures and docs; literal function location with file, line range, docs, and source; workspace rename and formatting; staged in-root edits; heterogeneous `Shell`/`Edit`/`Located`/`Report` plans composed in prompt order; toolchain homes in the sandbox.
- [`docs/decisions/0114-manner-context.md`](./docs/decisions/0114-manner-context.md) — `How did …?` keeps the event row and adds up to two preceding same-paragraph sentences that share a participant or a causal connective; labelled context, not an assertion; the earliest non-participant known entity is the origin (Gurney Halleck); relation-agnostic.
- [`docs/decisions/0115-typo-and-conjunction.md`](./docs/decisions/0115-typo-and-conjunction.md) — conjoined questions split at `and`/`then` before a question opener; an adjacent transposition (`Narmi`/`Namri`) is a suggestion, not a merge; `in <document title>` is a scope cue; `PlanRefusal::unknown`.
- [`docs/decisions/0116-concise-answer.md`](./docs/decisions/0116-concise-answer.md) — text answers open with a concise `answer:` block (single row with relation/quote/origin, or a count plus six rows) before the detailed ledger projection; JSON unchanged; 500 tests.
- [`docs/decisions/0117-post-edit-verification.md`](./docs/decisions/0117-post-edit-verification.md) — post-edit `cargo check --message-format=json` gate; rustc machine-applicable/help suggestions, then standard LSP quick fixes, become a previewed repair plan, at most two rounds; no fix stops with errors; `--no-verify` skips.
- [`docs/decisions/0118-plugin-foundation.md`](./docs/decisions/0118-plugin-foundation.md) — whole-engine review; capability-separated plugins (pre, normalize, fallback, help, action), neutral `plugin-api` contexts, typed `PlanFailure`; roadmap for open plan steps, one clause composer, verifier and language-profile capabilities.
- [`docs/decisions/0119-plan-and-services.md`](./docs/decisions/0119-plan-and-services.md) — open `StepKind` plans with a `StepHost`, one host clause composer with `Claim`, a `Verifier` service (`CargoVerifier`), `LanguageProfile`, and one `plugin-api` contract for CLI and reader answers.
- [`docs/decisions/0120-composition-root-and-sandbox.md`](./docs/decisions/0120-composition-root-and-sandbox.md) — `rheo-cli` is the composition root; `rheo-reason` is plugin-free; `SandboxPolicy::{Bwrap, None}` refuses a missing sandbox and is reported in text and JSON.
- [`docs/decisions/0121-local-service.md`](./docs/decisions/0121-local-service.md) — `rheo-llm serve` exposes OpenAI chat/tool calling and MCP tools/resources on loopback; exact requests or refusal, no model, no shell.
- [`docs/decisions/0122-host-facade.md`](./docs/decisions/0122-host-facade.md) — `rheo-host` owns shared query/document/resource/certificate policy; the CLI and service are adapters; the engine stays plugin-free.
- [`docs/brainstorming/2026-11-22-two-tier-proposer.md`](./docs/brainstorming/2026-11-22-two-tier-proposer.md) — two-tier design: deterministic fallback, `auto` default (opt-out when the pinned sidecar is installed and gated), base install model-free, gate manifest, certificate parser hash; P1 evidence/identity, P2 parser, P3 multilingual plan only, P4 coreference.
- [`docs/brainstorming/2026-11-22-consensus-question-form.md`](./docs/brainstorming/2026-11-22-consensus-question-form.md) — answer only when the plausible `QuestionForm`s agree; `unknown` on disagreement, binding in the answer, language packs as data, model as tie-breaker; P1.0 before the parser.
- [`docs/brainstorming/2026-11-22-next-task.md`](./docs/brainstorming/2026-11-22-next-task.md) — next phase P1.1: a definition is a source-attested claim, not the longest passage; blind third-document gold, head/possessive/relative rules; identity P1.3 next; model parser P2; event-set consensus deferred.
- [`docs/brainstorming/2026-11-22-proof-carrying-reader.md`](./docs/brainstorming/2026-11-22-proof-carrying-reader.md) — the meeting that chose the reader certificate; `proof: null` and the readable trace are the losers.
- [`docs/brainstorming/2026-11-22-whole-document-field.md`](./docs/brainstorming/2026-11-22-whole-document-field.md) — the next layer is a derived whole-document field (definition scope, phrase grouping) and a checked `--what-if` surface; both are in (`0094`, `0095`); the P2 parser is deferred; hologram/enfoldment pp. 353–355, 392–393.
- [`docs/brainstorming/2026-11-22-generic-lp.md`](./docs/brainstorming/2026-11-22-generic-lp.md) — robustness is a generic declarative `Spec` plus cited bindings, exact units, and robust intervals (`0100`); `make` is a flow template; no per-domain Rust; the model proposer is deferred.
- [`docs/brainstorming/2026-11-22-robustness-next-phase.md`](./docs/brainstorming/2026-11-22-robustness-next-phase.md) — next phase P0: a blind held-out prompt gold on Bohm and HTML5; short-name identity gate conditional on the residual; prefix merge, model parser, and cross-sentence pronoun resolution deferred.
- [`../implicatemodel/docs/testingtips.md`](../implicatemodel/docs/testingtips.md) — read before writing, running, or judging any test. Metrics certify a reconstruction, not a scene.
- [`skills.md`](./skills.md) — second-opinion and search tools.

<TIP>
Remember the project motto:

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains.
</TIP>

## Project boundary

This is a separate Cargo project at
`~/github/jadbox/implicate_order/rheo-llm`. It consumes
`../dzog3d/crates/rheo-algebra` by path.

- **Never modify `../dzog3d`** — including `rheo-algebra`, `rheo-dzog`, the
  renderer, the shaders, or the graphics tests — unless the user explicitly
  asks. The graphics engine has active work; a change here must not break it.
- `rheo-algebra` is read-only. If a change is genuinely needed, propose it,
  measure it in dzog3d first, and keep the graphics gates green. Do not edit it
  from this project as a shortcut.
- The core is CPU-only: no `wgpu`, no `bevy`, no `rheo-dzog`.
- Corpora (PDFs, ZIM, extracted text, `.rheom` files) are local and git-ignored.
  Never commit them.
- `rheo-llm` is the working name; `rheo-reason` is an open rename. Do not
  rename without a decision recorded in `tasks.md`.

## Values

Use your own judgement, within these values.

**Avoid Cartesian atomism.** Do not bolt a Prolog engine onto an embedding
store. Build one discourse complex where facts, rules, proofs, time, and
provenance share one law. If two subsystems need a manual sync hook, the design
is split.

**Identity is provenance, not type.** The reasoner may carry ids for indexing
and debug, but it must not branch on entity names, game genres, or document
types. It branches on schema, relation, interval, and provenance.

**Form, not magnitude.** Repeating a claim five hundred times is one atom with
five hundred spans, not a stronger truth. A confidence score never overrides an
observed contradiction.

**Soundness before features.** A smaller fragment that is exact beats a larger
one that guesses. When in doubt, refuse the clause and return `Unknown` with the
missing link.

## Reasoning rules

This section is the standing review rule for every reasoner change.

1. **The symbolic stratum is the engine.** The geometric Clifford bridge was
   measured and deleted (R5); reintroduce it only with a measured win. A
   symbolic rule never needs a blade.
2. **The translator is a separate, measured stage.** It maps surface text to
   `.rhl` only through the explicit lexicon. No string similarity, stemming, or
   embedding fallback. An unmapped or ambiguous term refuses; every clause
   carries a span. Never hide translator error inside an end-to-end score.
3. **Spiders live on terms, not truth.** Copy/merge entity wires; compact
   propositions by canonical identity and subsumption, with a proof obligation.
4. **Entailment is a category, not a groupoid.** Proofs are a DAG/free category.
   Groupoids are for alias renamings and world-event deltas.
5. **Unification is syntactic.** PGA meet/join is for geometric constraints,
   not for rule matching.
6. **Function-free v0.1.** Constants and variables only; reify events. No nested
   terms, no equality axioms, no aggregates.
7. **State change is not contradiction.** Facts carry validity intervals over
   the discourse span order. `--as-of` decides the state.
8. **Provenance is traceability, not veracity.** Every clause has a span. A
   misparse is still `Observed`; the guarantee is attribution and a checkable
   proof, not correct English understanding.
9. **Every gate is measured.** No "sub-millisecond", "tiny", or "instant"
   without a machine, corpus size, percentile, and falsifier.
10. **One logic, one algebra.** The fragment is Datalog-shaped; Prolog/Scryer is
   an oracle, `egg` is a lab experiment, and `rheo-algebra` is the one GA layer.
   Do not add a second execution model or a second algebra.
11. **A certificate is checked, not trusted.** `.rheom` carries the closed
   model and its hashes. `check` verifies every rule step, support, tier,
   interval, root, and hash without re-running the closure. A tampered step
   must fail even when the header is recomputed.
12. **The table is the query path.** R4.1 measured BM25, BFS, and a lazy slice;
   all lost on selective p95 or recall. BM25/BFS remain lab-only controls; the
   lazy path was deleted. Do not put a retrieval control in the default engine
   without a measured Pareto win and a proof story.

## Working method

> Tip: If you get stuck, stop and consider the hardest cases. Critique your
> assumptions. Then self-validate critically and update the docs. Confirmed
> design belongs in `docs/whitepaper.md`; status and new work belong in
> `tasks.md`.

> Tip: Work with elegance and clear-mindedness. Write code like a zen master:
> minimal conditionals, no magic numbers. If stuck, hold a brainstorming
> session between John Carmack (smallest thing that ships and can be measured)
> and Prof. Basil Hiley (the whole is prior to its parts). Record the losers.

> Tip: Reflect on the current state, then design the next step with zen clarity.
> Avoid Cartesian atomism; seek one law with many lawful projections. Use
> counterfactuals to test the design, then continue.

> Side note: for a second opinion on difficult math, ask Hydrogen (see
> `skills.md`). It is expensive and fallible. Give it the whitepaper,
> `docs/philosophy.md`, and the relevant note. Be critical of its answers.

> **Stuck on a hard bug or no ready solution?** Ask Neon (`skills.md`):
> `agy -p "..." --model gemini-4-neon --mode plan`. Only after a genuine
> attempt. It is advisory; verify against the source or a measured gate.

> **Iteration hygiene.** Commit a green baseline before a risky refactor, so one
> `git checkout -- <paths>` restores a known state. Keep the core dependency-free
> enough to test in seconds. Reserve the full corpus runs for a gate.
>
> **Build the workspace, not the root package.** `rheo-read` is a separate
> package. `[workspace] default-members` includes it, so a bare `cargo build`
> and `cargo test` at the root cover all three members. If you ever add a
> package, add it to `default-members` too: a stale `rheo-read` will answer from
> an old ledger, which is how the reader version bump was missed once.
>
> **A gate run is strict.** Gold tests skip when a corpus or lexicon is absent,
> so a green `cargo test` can mean nothing ran. Run
> `RHEO_REQUIRE_INPUTS=1 cargo test --workspace` to turn a missing input into a
> failure.
>
> **Do not run `cargo fmt --all` here.** It follows the `rheo-algebra` path
> dependency into `../dzog3d` and tries to parse that workspace's in-progress
> files. Format this workspace by name:
> `cargo fmt -p rheo-reason -p rheo-host -p rheo-cli -p rheo-read -p plugin-api -p plugin-bash -p plugin-calc -p plugin-lp -p plugin-lsp -p rheo-math -p rheo-library`.

## Documentation: the whitepaper is the source of truth

`docs/whitepaper.md` is the single authoritative statement of the design. Any
high-level change — a new fragment rule, a proof/retraction law, a provenance
tier, a geometric bridge, or a measured constraint — must land in the
whitepaper in the same work. `tasks.md` carries status and measured evidence.
If code and the whitepaper disagree, fix the whitepaper first (or label the code
an unconfirmed experiment). Never let the whitepaper lag the code.

## Storage

Heavy corpora live under `/mnt/storage/opencode/rheo-llm` or another local data
directory, never under `/tmp/opencode`. `/tmp` is tmpfs and has wedged the
machine before.

- The Kiwix `wikipedia_en_top_nopic` ZIM is about **2.75 GB**; keep it out of
  the repository.
- Extracted book text and OCR output live under `corpora/text/` (git-ignored).
- Keep `/mnt/storage/opencode` under **10 GB**; prune failed windows whose
  verdict is already recorded.
- A single dense run may exceed the budget transiently; prune it before the
  next window.

## Delegation

**Always run subagents in the background.** Do not stop work to wait for one;
continue on non-overlapping files and integrate their reports when they arrive.
Launch independent read-only investigations freely; keep edit subagents on
disjoint files. Foreground only when a subagent's result genuinely gates the
next edit.

Delegate in small chunks. Include the context and the limits of what to touch.
Review the work and connect it to the active task.

## Review questions

- What is the closure? Is it exact on the gold set?
- What is the proof? Does the certificate check independently?
- What is observed, what is inferred, what is unknown?
- What happens on retraction? Does the state hash match a from-scratch rebuild?
- Does the abstraction beat the flat baseline on a measured metric?
- Is this a general law, or a script for one book?
