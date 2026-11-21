# Tasks

**Status (2026-11-21): v0.1 measured baseline (R0–R7; R4.2, R6.1, R2, R6.2 deterministic gate + model proposer, and R3.2 (lazy view + shared assumption pages) met; predicate-local rederive, sort-aware alias rejection, real-text HTML5 paraphrase, stratified negation with explicit closure, declared-sort validation, quoted constants, source-line schema errors, the 20-program R0 gold corpus, parser-refusal coverage, translator admission, scope composition, the argument corpus (engine + translator section split), the Dzogchen Introduction corpus (distinctions, continuum, two stages, outer/inner tantras, three inner tantras, Mengagde trainings, and the five paths; engine + translator page splits; lexicon ablation; withheld-vocabulary recovery), and the counterfactual audit demo met).** This is a separate project from
`dzog3d`. It consumes `../dzog3d/crates/rheo-algebra` by path, read-only. No
graphics file is touched.

A task is done only when its gate is measured and its evidence is recorded.
Planning targets are labelled as targets.

## Guardrails

- **Do not modify `../dzog3d`** — including `rheo-algebra`, `rheo-dzog`, the
  renderer, or the graphics tests — unless the user explicitly asks. The
  graphics engine has active work.
- The core is CPU-only: no `wgpu`, no `bevy`, no `rheo-dzog`.
- Corpora (PDFs, ZIM, extracted text, `.rheom`) are local and git-ignored.
- Engine crate: `rheo-reason`. Interface/CLI: `rheo-llm`. The repository
directory remains `rheo-llm`.
- Every gate runs in CI; a gate that needs a human eye is advisory.

## Current state

The scaffold is a vertical slice, not the R1 gate.

**Design docs**

- `docs/whitepaper.md` revised: status table, data model, translator contract,
  exact interval semantics, proof interval containment, tooling decisions, and
  a clearer current-vs-target split.
- `docs/decisions/0001-logic-and-tooling.md`: Datalog accepted; `egg` and
  Scryer are lab/oracle only; `rheo-algebra` is the one GA layer.
- `docs/decisions/0002-schema-and-lexicon.md`: predicates are schema-defined;
  definitions are rules/facts with spans; unknown/ambiguous terms refuse; no
  string-similarity fallback.
- `docs/decisions/0003-materialized-table.md`: the finite closure is the table;
  open queries are indexed table scans. R4.1 measured BM25/BFS/lazy; the table
  remains the only query path (`0007-retrieval-lazy-falsified.md`).
- `docs/demo.md`: the HTML5 `<a>` counterfactual audit and translator boundary.
- `training/README.md`: downloaded lexical resources (WordNet, Open English
  WordNet, VerbNet; FrameNet/SemLink manual). The reasoner is not trained.

**Implemented**

- `src/syntax.rs`: line parser for `sort`, `pred`, `fact`, `valid`, `rule`,
  `query`; span orders assigned on first appearance; mandatory `@src("...")` on
  facts, valid clauses, and rules; strong negation in facts; positive and
  stratified-negative bodies; positive range restriction; arity/schema
  validation; declared-sort validation; quoted constants with escapes; schema
  line tracking; comment stripping.
- `src/canonical.rs`: ground atoms, canonical keys, FNV-1a content hash.
- `src/complex.rs`: canonical fact set, tier join, support spans, interval list,
  `contains_at` / `contradiction_at`, term co-occurrence graph via
  `rheo_algebra::Adjacency`, state hash.
- `src/proof.rs`: proof DAG keyed by `(atom, interval)`, tree renderer,
  topological and interval-containment verification, proof hash.
- `src/reason.rs`: semi-naive delta closure, predicate/arity index, interval
  intersection on rule bodies, proof recording, `Proven` / `Unknown` /
  `Contradiction`, `answer_at`, elapsed timing.
- `src/bin/rheo-llm.rs`: `rheo-llm <file.rhl> -p "<query>"`, `--as-of <span>`,
  `--stats`, `audit <file>`, exit codes 0/1/2/3.
- `src/complex.rs` `contradictions()`: interval-overlap scan for audit.
- `src/compaction.rs`: alpha-rule canonicalization, body-order normalization,
  exact duplicate body-literal removal, exact rule dedup, all spans retained.
- `src/aliases.rs`: term-level alias union-find, lexicographic representative,
  constant substitution, alias provenance.
- `src/compaction.rs` `subsume_rules`: one-way head/body matching with a proven
  substitution; drops only subsumed rules and retains their spans.
- `src/complex.rs`: order-independent, source-label-based `state_hash`,
  boundary-collapsed `pointwise_hash`, predicate/argument index.
- `src/reason.rs`: `retract_atom` / `retract_span`, affected-predicate BFS,
  over-delete, rederive, `Retraction`, `BranchDelta`, `Knowledge::branch`,
  `fresh_span`, hypothesis/prediction propagation, delta-first join, and
  `Knowledge::query` open-table path.
- `src/bin/rheo-llm.rs`: `retract <file> --span <src>`, hypothesis/prediction counts in
  stats.
- `examples/sign.rhl`, `examples/contradiction.rhl`, `examples/temporal.rhl`,
  `examples/aliases.rhl`, `examples/subsumption.rhl`, `examples/branch.rhl`.
- `tests/gold/html5-a.rhl`: a hand-authored `<a>` element fragment with
  observed, inferred, and `Unknown` queries.
- `tests/scale.rs`: 10k shallow ingest/query gate, 1k and 10k two-body joins,
  open-query p95.
- `tests/compaction.rs`: paraphrase corpus with closure-hash equality and
  fact/rule/body/clause ratios.
- `tests/aliases.rs`: no-alias/self-alias identity, direct-program equivalence,
  merge-order independence, rule constants, audit provenance.
- `tests/subsumption.rs`: pointwise closure equality, exact interval divergence,
  span retention, and an incomparable-rule control.
- `tests/retraction.rs`: from-scratch hash equality, only-support removal, CLI
  span retraction, and 100 retractions on 10k.
- `tests/branch.rs`: branch-vs-rebuild equality, base immutability, Observed
  non-downgrade, branch retraction, and the HTML5 `<a>` nesting demo.
- `tests/query.rs`: open-query bindings, constant binding, negative atom, tier.
- `src/translator.rs` admission: candidates carry `Tier::Hypothesized` and a
  `ClauseBasis` (`Lexicon` or `Definitional { pred, constant, evidence }`);
  `admit` validates the clause and discharges the definitional gate before
  promoting to `Tier::Observed`. Direct `translate`/`translate_open` still
  return admitted `Translation::Clauses`. `tests/translator_admission.rs`.
- `tests/argument.rs` and `tests/argument_translator.rs`: 32-fact engine oracle
  and 37-record translator gold over claim, reason, scope, omission, and
  refutation; section split; end-to-end 21/21.
- `tests/dzogchen_introduction.rs` and `tests/dzogchen_translator.rs`: 39-fact
  engine oracle and 44-record translator gold from the Dzogchen Introduction,
  PDF pages 14–17; page split; end-to-end 21/21.
- `tests/dzogchen_continuum.rs` and `tests/dzogchen_continuum_translator.rs`:
  39-fact engine oracle and 44-record translator gold for tantra as continuum
  and the two stages, PDF pages 17–19; page split; end-to-end 22/22.
- `tests/dzogchen_outer_inner.rs` and
  `tests/dzogchen_outer_inner_translator.rs`: 40-fact engine oracle and
  45-record translator gold for the three outer tantras and outer/inner
  distinctions, PDF pages 19–23; page split; end-to-end 22/22.
- `tests/dzogchen_inner.rs` and `tests/dzogchen_inner_translator.rs`: 39-fact
  engine oracle and 44-record translator gold for the three inner tantras,
  PDF pages 23–26; page split; end-to-end 22/22.
- `tests/dzogchen_mengagde.rs` and `tests/dzogchen_mengagde_translator.rs`:
  33-fact engine oracle and 38-record translator gold for the two Mengagde
  trainings, PDF pages 45–46; page split; end-to-end 22/22.
- `tests/dzogchen_paths.rs` and `tests/dzogchen_paths_translator.rs`: 39-fact
  engine oracle and 44-record translator gold for Dzogpa Chenpo and the five
  paths, PDF pages 50–51; page split; end-to-end 22/22.
- `tests/dzogchen_composition.rs`: namespaced union of the argument seed and six
  Dzogchen slices; 300 declared facts, 439 total, 3 canonical rules, zero
  contradictions, zero scope leaks, zero orphaned holds; 2 framing claims remain
  unscoped and the 39 formerly missing claims are held.
- `tests/dzogchen_death.rs`: P1 gold oracle for death and attainment, PDF pages
  53–54; 63 facts, 3 rules, 20 queries; 9 observed, 6 inferred, 5 unknown,
  66/66 spans.
- `tests/p1_control.rs`: deterministic page-specific control over raw pp. 53–54;
  53/63 atoms, recall 0.8413, precision 1.0000, zero false positives; the 10
  misses are support and entailment edges.
- `tests/p1_model_gate.rs`: frozen Qwen3VL-8B proposals over raw pp. 53–54;
  28 proposals, 15 accepted, 15/63 atoms, recall 0.2381, precision 1.0000,
  zero false positives; 4/4 adversarial probes refused; `rheom` check ok.
- `tests/realize.rs`: deterministic proof-to-text; eight proven queries produce
  exact cited sentences, root equals the proof node, spans on the page; a
  missing phrase refuses; `Unknown` returns no sentence.
- `tests/dzogchen_death_temporal.rs`: P3 death boundary; 6 facts, 1 rule, 6
  queries; alive/body end at `dz:p54`, dissolves/liberated/intermediate begin;
  `freed` inferred over the liberation interval; certificate round-trip.
- `tests/common/gold.rs`: shared seven-column gold loader, argument/Dzogchen
  schema, scoring, basis/page checks, and query-answer checker. Used by the
  argument and Dzogchen translator tests and the ablation gate.
- `tests/dzogchen_ablation.rs`: remove five values from the outer/inner
  lexicon; 11 affected records refuse, 29 unaffected stay exact, restored
  baseline 45/45. Safety gate, not vocabulary recovery.
- `tests/dzogchen_withheld.rs`: five withheld values recover **5/5** through
  the source-attested gate; **4/4** unattested probes refuse; no-gate control
  refuses **5/5**; zero false accepts.
- 66 unit tests + 122 integration tests pass; the CLI demo prints a proof tree
  with the interval and tier that bound it.

**Not implemented yet (layer order in §Layer order)**

- **Dzogchen corpus (next):** Introduction pages 14–26 and Atiyoga pages
  45–51 are modeled and measured; the remaining chapters and the full 245-page
  OCR window are next. See §Dzogchen argument reconstruction.

## The ladder

| Phase | Deliverable | Gate | Status |
|---|---|---|---|
| **R0** | Fragment, schema, parser, validator, gold corpus | 100% round-trip; every invalid clause rejected with a diagnostic; every clause has a span | **Done** — 20-program gold corpus, **28** answers/tiers; **57** refusal cases over **53** error sites; schema lines tracked |
| **R1** | Flat exact reasoner: semi-naive closure, table query, proof DAG, certificates, conflict, CLI | Gold closure exact (P=1, R=1); 100% `Unknown` on queries whose only support is masked, with the missing atom named; every certificate checks; 10k clauses ingest <1 s, query p95 <10 ms, RAM <50 MB; two runs byte-identical | **Done** — closure/audit/10k/table/certificate; **47.7–48.1 MB** peak |
| **R2** | Canonical compaction + unit propagation: hash-consing, subsumption, entity merge, sort-aware aliases, ground observed guards | ≥2× join-node reduction on a rule-heavy fixture (join nodes and body literals reported separately); pointwise/state hashes unchanged; a proof step per propagated fact; no tier upgrade; query p95 ≤ R1 | **Done** — compaction ratios 2.50–3.33×; unit **9.10×** join-node reduction (19,283 → 2,119) on a 35-rule fixture; 67/67 proof steps; no tier upgrade; sort-aware aliases reject disjoint sorts; real-text HTML5 compaction state/pointwise equal |
| **R3** | Temporal intervals, retraction, branches | `--as-of` correct; a lawful update is not a contradiction; retract 100 clauses on 10k → state hash equals rebuild, p95 <50 ms; branch hash equals `rebuild(base+delta)`; `Observed` unchanged | **Done** — functional snapshot + lazy `BranchView`; predicate-local rederive **p95 23–27 ms across runs**; **R3.2b shared assumption pages**: 100 affected branches **1.946 GB → 0–16 KB** live, **90.41 ms → 0.109 µs** creation, hashes equal; retraction stays snapshot |
| **R4** | Query retrieval and scale: predicate/argument index, table query, BM25 expansion | On 10k clauses, Pareto-improves plain backward chaining on (p95, recall) with BM25 and BFS controls; no regression on the other axis; p50/p95/p99, cold/warm, RAM reported | **Done** — table default; R4.1 controls lab-only/lazy deleted; **R4.2 47.7–48.1 MB** |
| **R5** | Geometric stratum: PGA/Cl4 bridge (`inside`, `left_of`, `before`, `occludes`, `distance`) | Parity with numeric baseline; associative transport; no NaN; ≥2× faster or materially simpler | **Falsified — deleted; numeric wins** |
| **R6** | Translator contract and end-to-end error budget | Sentence-level translator P/R/F1; schema/definition matching; paraphrase invariance; definition sensitivity; refusal on undefined terms; end-to-end accuracy with oracle clauses vs. translated clauses; 0 clauses without a span; `training/` resources recorded in the manifest | **Done (R6.1)** — held-out 287-record split: P=R=F1=1.0000 on 70 covered atoms; 57/57 refusals; 70/70 spans; 15 paraphrase groups; engine 55/55; end-to-end 1.0000. **R6.2 deterministic gate + model proposer**: 12/12 uncovered records exact, 5/5 undefined refusals, gate P/R 1.0000; model proposals 12/12. **Translator admission**: candidates `Hypothesized`, admitted clauses `Observed`; 4/4 tests. **Argument corpus**: 37 records, 32/32 exact, held-out 13/13, end-to-end 21/21. **Dzogchen Introduction**: 51 records, 46/46 exact, page split 31/31 and 15/15, end-to-end 21/21. **Continuum/two stages**: 52 records, 47/47 exact, page split 35/35 and 12/12, end-to-end 22/22. **Outer/inner tantras**: 49 records, 44/44 exact, page split 10/10 and 34/34, end-to-end 22/22. **Three inner tantras**: 50 records, 45/45 exact, page split 42/42 and 3/3, end-to-end 22/22. **Mengagde trainings**: 44 records, 39/39 exact, page split 27/27 and 12/12, end-to-end 22/22. **Five paths**: 52 records, 47/47 exact, page split 39/39 and 8/8, end-to-end 22/22. **Scope composition**: 300 declared facts, 3 canonical rules, 0 contradictions, 70 false projections removed after P0.1 |
| **R7** | `.rheom` format, `audit`, `--json`, `--proof`, `check`, benchmark harness, ledger | Round-trip hash; reproducible benchmark on the reference machine; docs and `tasks.md` updated | **Done** — byte-identical snapshots; independent rule-step/hash check; JSON/proof; bench JSON |

**R0–R1 is the decision point.** If the flat reasoner does not pass its gates,
stop; the algebraic superstructure will not save it.

## Layer order (2026-11-21)

The argument is in
[`docs/brainstorming/2026-11-21-layer-plan.md`](./docs/brainstorming/2026-11-21-layer-plan.md).
The order follows measured need, not architectural taste.

| Order | Layer | Work | Gate |
|---|---|---|---|
| **1** | Encoding | **R4.2 compact relational encoding** | **Done** — 10k RSS **47.7–48.1 MB**; state/pointwise/proof hashes unchanged; `.rheom` byte-identical; query p95/recall unchanged; no entity registry |
| **2** | Evidence | **R6.1 held-out translator** | **Done** — dev/held-out element split; P=R=F1=1.0000; 57/57 refusals; 70/70 spans; 15 paraphrase groups; engine 55/55 |
| **2b** | Evidence | **R6.2 definitional gate + model proposer** | **Done** — 16 definitional constants; 12/12 uncovered records exact; 5/5 undefined refusals; gate P/R 1.0000. Model proposer **12/12** under the same gate |
| **3** | Form | **R2 unit propagation** | **Done** — 132 guards lifted; join nodes **19,283 → 2,119 (9.10×)**; body literals **165 → 33**; pointwise/state equal; 67/67 proof steps; no tier upgrade |
| **4** | Order | **R3.2 lazy branch view + shared pages** | **Done** — 100 held branches **1.84 GiB → 4 KB**; 0.18 µs/view; 100/100 unaffected queries. **R3.2b shared assumption pages**: 100 affected branches **1.946 GB → 0–16 KB** live, peak **1.99 GB → 49.3 MB (40.4×)**, creation **90.41 ms → 0.109 µs**, first affected query **5.632 µs**; state/pointwise/proof equal. **Predicate-local rederive** p95 **23–27 ms across runs**. Retraction and negation stay on the snapshot |

No new projection or retrieval path enters the default without a measured win.
The table remains the query path; the proof remains the ledger.

## R0 details

**Done in the scaffold**

- [x] Line parser and AST for the v0.1 fragment.
- [x] `@src` required on `fact` and `rule`; error otherwise.
- [x] Strong negation in facts (`!p(...)`).
- [x] Positive and stratified-negative rule bodies; positive range restriction.
- [x] Predicate declarations and arity checks.
- [x] Declared-sort validation: closed vocabulary when `sort` lines are present;
  constant and rule-variable single-sort consistency; negative bodies included.
  `tests/gold/sort-undeclared.rhl`, `sort-constant.rhl`, `sort-variable.rhl`,
  `sort-valid.rhl`; `tests/sorts.rs`.
- [x] Quoted constants with `\\`, `\"`, `\n`, `\r`, and `\t` escapes;
  canonical keys quote non-plain constants; `.rheom` tokenizes quoted atoms.
  `tests/gold/quoted-valid.rhl`, `quoted-unterminated.rhl`, `quoted-escape.rhl`,
  `quoted-empty.rhl`; `tests/quoted.rs`.
- [x] Source-line tracking for schema errors: predicate/arity/groundness on the
  clause line, predicate sort on the `pred` line, unsafe negation/rule range on
  the rule line, constant sort conflict on the first use, alias sort on the
  alias. `tests/gold/schema-line-*.rhl`; `tests/schema_lines.rs`.
- [x] R0 gold corpus: 20 programs in `tests/gold/r0/` with `.expected` rows;
  `tests/r0_gold.rs` checks query order, every answer/tier, and the aggregate
  **28 queries — 7 observed, 9 inferred, 1 hypothesized, 1 hypothetical, 9 unknown, 1 contradiction**.
- [x] Parser-refusal coverage: 57 cases over 53 `ParseError` sites, asserting
  the physical line and message for malformed clauses, spans, aliases, rules,
  groundness, range restriction, sorts, arity, and quoted constants.
  `tests/parse_refusals.rs`; a count tripwire fails when a new error site lacks
  a case.
- [x] Deterministic parsing order.
- [x] `valid ... @src(...) .. @src(...)` syntax with span orders and interval
  representation.
- [x] Unit tests for parse, span, unbound head, undeclared predicate, ground
  query, valid interval, inverted interval, half-open intersection.

**Open**

None; R0 is met.

**Gate.** 100% round-trip on the 20-program gold corpus with every expected
answer/tier; every invalid clause rejected with a diagnostic; every fact/rule
has a span. **Met**: 28/28 answers/tiers; 57/57 refusal cases; every fact, rule,
valid, and alias carries a span.

**Falsifier.** Any silently accepted invalid clause; any clause without a span;
any non-terminating program accepted by the fragment.

## R1 details

**Done in the scaffold**

- [x] Naive fixpoint closure with a proof DAG.
- [x] `Proven` / `Unknown` / `Contradiction` answers.
- [x] Five provenance labels (`Observed`, `Inferred`, `Predicted`, `Hypothesized`, `Hypothetical`), support spans.
- [x] Term co-occurrence graph via `rheo_algebra::Adjacency`.
- [x] Deterministic `state_hash` and `proof_hash`.
- [x] CLI `-p`, `--as-of`, `--stats`, exit codes.
- [x] Interval-aware answers and proof interval containment.
- [x] `audit` command: proof verify and interval-overlap contradiction scan.
- [x] Semi-naive delta closure with a predicate/arity index.
- [x] Stratified negation-as-failure in rule bodies: negative dependency-cycle
  rejection, safe-variable validation, lower-stratum evaluation, and `.rheom`
  absence checks. `tests/negation.rs` covers strata, retraction, branch, and
  certificate.
- [x] Explicit closure: `closed predicate/arity.` is required for every negative
  rule body; strong negative facts and negative queries are exempt; `.rheom` v3
  carries the closure set. `tests/closure.rs`; parser refusals cover malformed,
  undeclared, wrong-arity, and duplicate declarations.
- [x] Canonical proof roots: every distinct rule support is retained; the
  displayed root is highest tier, then lowest structural node hash; rule order
  and fact order cannot change state/proof hashes or the root signature.
  `tests/canonical_roots.rs`; `.rheom` round-trip preserves the root signature.
- [x] 10k shallow gate: parse 8 ms, closure 26 ms, query p95 0.6 µs (test profile).
- [x] Integration tests for the CLI and the examples.

**Open**

- [x] Open-query table path (R4); R4.1 measured BM25/BFS/lazy, table retained, lazy deleted.
- [x] Dense-join index: 1k two-body join 12–19 ms (R4).
- [x] `rheo-llm check <certificate>` independent verifier (R7).
- [x] Retraction: over-delete + rederive; state hash equality (R3).
- [x] `--json` output and `--proof` query rendering.
- [ ] Peak-RSS measurement for the 10k corpus.

**Gate.** Gold closure exact; 100% `Unknown` on queries whose only support is
masked; every certificate checks; 10k clauses ingest <1 s, query p95 <10 ms,
RAM <50 MB; two runs byte-identical.

**Falsifier.** Any unsound answer; any `Unknown` on an answerable query; any
panic; any non-deterministic output.

## R2 details

**Done — safe slice**

- [x] Alpha-renaming and canonical rule keys.
- [x] Body-order normalization and exact duplicate body-literal removal.
- [x] Exact canonical-rule dedup; all contributing spans retained in support.
- [x] Fact hash-consing (already the `Complex` set).
- [x] Order-independent `state_hash` for spans and intervals.
- [x] Paraphrase corpus: closure hash equal with compaction on/off; fact 2.50×,
  rule 3.00×, body 3.33×, clause 2.52×.
- [x] `tests/compaction.rs` and compaction unit tests.
- [x] Entity merge: term-level union-find, lexicographic representative,
  constant substitution, alias provenance, merge-order independence.
- [x] Alias parser rejects predicates, arities, variables, and negated atoms.
- [x] `tests/aliases.rs`: no-alias/self-alias identity, direct-program
  equivalence, order independence, rule constants, audit provenance.
- [x] General rule subsumption: one-way matching for `head(R)θ = head(S)` and
  `body(R)θ ⊆ body(S)`; drop only proven subsumed rules; retain all spans.
- [x] Pointwise closure hash with redundant boundary collapse; subsumption gate.
- [x] `tests/subsumption.rs`: pointwise equality, exact interval divergence,
  span retention, incomparable-rule control.
- [x] Subsumption fixture: raw 2 rules → 1 canonical; pointwise hashes equal;
  state hashes differ by design.
- [x] Unit propagation: ground `Observed` body literals become static guards;
  absent or `Inferred` ground literals stay in the join.
- [x] `tests/unit_propagation.rs`: 35-rule fixture, 132 guards, join nodes
  **19,283 → 2,119 (9.10×)**, body literals **165 → 33**, pointwise/state
  hashes equal, 67/67 proof steps, no tier upgrade.

- [x] Sort-aware alias rejection: a constant attested only in disjoint sorts is
  refused at parse time with the alias span; same-sort aliases merge.
  `tests/gold/alias-cross-sort.rhl` refuses; `alias-same-sort.rhl` merges.

- [x] Real-text HTML5 paraphrase corpus: `<a>` fields/rules restated with body
  order, alpha, duplicate literals/facts, and two subsumed specific rules.
  `tests/gold/html5-paraphrase.rhl`; `tests/html5_compaction.rs` asserts
  state/pointwise equality and reports **fact 1.38×, rule 2.67×, body 2.75×,
  clause 2.16×**, 2 subsumed rules.

**Open — remaining R2 items**

- None.

**Gate.** Compaction: closure hash unchanged on every gold fixture; paraphrase
ratios reported separately. Unit propagation: ≥2× join-node reduction on a
rule-heavy fixture; pointwise/state hashes unchanged; a proof step for every
propagated fact; no tier upgrade; query p95 no regression.

**Falsifier.** Any answer change; any fused opposite predicate; merge order
changes the result; a source span disappears from the support set; a propagated
fact without a proof step; a tier upgrade.

## R3 details

**Done — temporal, retraction, branches**

- [x] `valid ... .. ...`, span orders, `--as-of`, interval intersection, proof
  interval containment.
- [x] `retract_atom` / `retract_span`: remove observed support, BFS the affected
  predicates through the proof DAG, over-delete inferred facts in the slice,
  rederive from the remaining observed facts.
- [x] Source-label-based `state_hash`, `pointwise_hash`, and `proof_hash`;
  retraction and a fresh rebuild with renumbered spans compare equal.
- [x] CLI `retract <file> --span <src>`.
- [x] `tests/retraction.rs`: from-scratch equality, only-support removal, CLI,
  100 retractions on 10k.
- [x] **100 retractions on 10k: p95 36–41 ms across strict runs (latest 41.16 ms)** in the strict serial gate
  (`RHEO_LLM_STRICT_TIMING=1`), state hash equals rebuild.
- [x] `assume @src("branch") ...` Hypothesized seeds; `BranchDelta` and
  `Knowledge::branch` functional snapshot; base untouched.
- [x] Hypothesis/prediction propagation: any Hypothesized/Hypothetical premise yields a Hypothetical
  conclusion; Observed wins the join.
- [x] `tests/branch.rs`: branch-vs-rebuild equality, base immutability, Observed
  non-downgrade, branch retraction.

- [x] `BranchView`: base borrowed immutably, delta stored, affected-predicate
  closure, unaffected fast path. 100 held branches **1.84 GiB → 4 KB**; 100/100
  unaffected queries; state/proof hashes equal the snapshot.
- [x] **R3.2b shared pages**: positive assumption branches store only delta facts
  and proof nodes over the base. 100 affected branches **1.946 GB → 0–16 KB**
  live, peak **1.99 GB → 49.3 MB (40.4×)**, creation **90.41 ms → 0.109 µs**,
  first affected query **5.632 µs**; state/pointwise/proof equal a full rebuild.
  `tests/branch_shared.rs`; `docs/decisions/0024-shared-branch-pages.md`.
- [x] Shared branch boundary: retractions, negative assumptions, and stratified
  negation stay on the full snapshot path; the measured retract run remains
  **1.923 GB / 79.2 ms** per branch.

- [x] Predicate-local rederive: retain every unaffected fact/proof and run only
  affected-head rules. 100 retractions on 10k **p95 23–27 ms across runs** (was 36–41 ms);
  state/pointwise/proof hashes equal a full rebuild; local join nodes below full
  on the interleaved fixture.
- [x] Canonical structural `proof_hash` (insertion-order/node-id independent), so
  local and full proofs compare equal.

**Measured — R3.2b (2026-11-21)**

- [x] Affected-all benchmark, 100 branches, three runs, release build:
  `snapshot-affected` **1,946,080 KB** overhead, peak **1,992,108 KB**,
  creation p50 **90.41 ms**; shared `view-affected` **0–16 KB** overhead, peak
  **49,332 KB**, creation p50 **0.109 µs**, first affected query p50
  **5.632 µs**, **100/100** shared. Same state `cda4fa4be2fbf1b5`, proof
  `4b3fce4918b0e295`, 20,002 facts/nodes.

**Gate.** `--as-of` correct; lawful update is not a contradiction; 100
retractions on 10k equal a rebuild with p95 <50 ms; branch hash equals
`rebuild(base+delta)`; `Observed` unchanged.

**Falsifier.** A dependent fact survives; the state hash differs from the
rebuild; a retraction changes an unrelated predicate; a branch mutates the base
or upgrades a tier.

## R4 details

**Done — scale and table query**

- [x] Predicate/argument index in `Complex`; bound-variable candidates.
- [x] Delta-first join: the semi-naive delta atom drives the join, removing the
  delta × predicate cross-product.
- [x] `Knowledge::query` open-atom table path; materialized closure is the table.
- [x] **1k two-body join 12–19 ms; 10k two-body join 112–130 ms** (was 141 ms at 1k).
- [x] 10k shallow query p95 0.64 µs; open-query p95 0.42 µs.
- [x] Closure hash unchanged; `tests/query.rs`, `tests/scale.rs`.

**Completed — R4.1**

- [x] BM25 and term-graph BFS controls measured on 10k; both are dominated.
- [x] Lazy demand-driven slice measured; **deleted** (6–8× slower queries, ~3%
  lower RSS, no proofs).
- [x] Peak RSS below 50 MB: **47.7–48.1 MB** after R4.2.
- [ ] A dense-join hash index if the argument index stops scaling.

**Gate.** 1k/10k join latency measured and improved; open-query results match a
brute-force scan; closure hash unchanged; no query path re-derives the table
without a measured benefit.

**Falsifier.** A closure too large to materialize, a slower join, or a query
path that changes the closure.

## Completed — R0.1/R3 temporal intervals

**Result.** `valid ... @src("start") .. @src("end")`, span orders, interval-aware
answers, `--as-of`, derived interval intersection, and proof interval
containment are implemented. `examples/temporal.rhl` and `tests/temporal.rs`.

**Evidence.** Before `ch4:p21`, `unsigned(treaty)` is observed and `signed` is
unknown; at/after `ch4:p21`, `unsigned` is unknown and `signed` is observed;
`sign(bob, treaty)` is inferred only on `[ch1:p14, ch4:p21)`. The CLI exits 0
before the boundary and 1 after it. No contradiction is reported.

**Falsifier.** A lawful update produces a contradiction; a derived fact claims
validity outside a premise interval; `--as-of` resolves to the wrong span.

## Completed — R1 audit

**Result.** `rheo-llm audit <file>` re-verifies every proof node and scans
interval-overlap contradictions with `Complex::contradictions()`.

**Evidence.** `audit examples/temporal.rhl`: proof verify ok, `contradictions:
0`, exit 0. `audit examples/contradiction.rhl`: `contradictions: 1`, prints the
positive and negative intervals and both proofs, exit 2. 28 unit + 7 integration
tests pass.

**Falsifier.** Audit reports clean on a contradictory interval; audit misses a
broken proof edge; the exit code does not distinguish clean from contradiction.

## Completed — R1 semi-naive and 10k gate

**Result.** Semi-naive delta closure with a predicate/arity index, `elapsed_ms`
in stats, and `tests/scale.rs`.

**Evidence.** 10k shallow corpus: **parse 8 ms, closure 26 ms, 10,002 facts,
query p95 0.6 µs** in the optimized test profile. A 1k two-body join measures
**141 ms**; an argument/hash join is R4. 28 unit + 9 integration tests pass.

**Falsifier.** Any closure change on the gold fixtures; 10k ingest >1 s; query
p95 >10 ms.

## Completed — R2 safe canonical compaction

**Result.** `src/compaction.rs` alpha-canonicalizes rules, normalizes body order,
removes exact duplicate body literals, and merges exact canonical rules while
retaining every source span in the support set. `state_hash` now sorts spans and
intervals, so it is insertion-order independent.

**Evidence.** `tests/compaction.rs`: closure hash identical with compaction on
and off; **fact 2.50×, rule 3.00×, body 3.33×, clause 2.52×** on the paraphrase
corpus. 32 unit + 10 integration tests pass.

**Falsifier.** Any answer change; any fused opposite predicate; a source span
disappears from the support set.

## Completed — R2.1 entity merge

**Result.** `src/aliases.rs` builds a term-level union-find over ground
constants, picks the lexicographic-minimum representative, substitutes constants
in facts, valid facts, rules, and queries, and retains alias provenance for
`audit`. The parser rejects predicates, arities, variables, and negated atoms as
alias terms.

**Evidence.** No-alias and self-alias state hashes are unchanged; an aliased
program matches the directly canonical program; `a~b, b~c` gives the same state
in either declaration order; `audit` prints `alias: bob ~ robert [@src("x")]`.
40 unit + 15 integration tests pass.

**Falsifier.** An alias changes an unrelated answer; merge order changes the
result; an alias merges a predicate, an arity, a variable, or a negated atom.

## Completed — R2.2 general rule subsumption

**Result.** `subsume_rules` performs one-way matching for
`head(R)θ = head(S)` and `body(R)θ ⊆ body(S)`, drops only proven subsumed
rules, and moves their source spans to the subsumer. `pointwise_hash` collapses
redundant interval boundaries so the subsumption gate tests truth, not interval
bookkeeping; `state_hash` remains the exact interval-state hash.

**Evidence.** `examples/subsumption.rhl`: raw 2 rules, canonical 1, subsumed 1;
pointwise hashes equal; exact state hashes differ by design
(`e6ca1c53…` vs `5d975447…`); spans `r-general` and `s-specific` both retained;
`h(bob)` is proven at the later span. 45 unit + 17 integration tests pass.

**Falsifier.** Any answer change; a rule dropped without a valid substitution;
a source span disappears; a derived interval narrows incorrectly.

## Completed — R3 retraction

**Result.** `retract_atom` and `retract_span` remove observed support, compute
the affected predicates by forward BFS over the proof DAG, over-delete inferred
facts in the slice, and rederive from the remaining observed facts. Source-label
hashing makes a retraction and a fresh rebuild with renumbered spans compare
equal. The CLI exposes `retract <file> --span <src>`.

**Evidence.** `tests/retraction.rs`: from-scratch `state_hash` equality, only-
support removal, CLI span retraction, and **100 retractions on 10k: p95
36.41 ms** with `RHEO_LLM_STRICT_TIMING=1` and `--test-threads=1`. 46 unit + 21
integration tests pass.

**Falsifier.** A dependent fact survives; the hash differs from the rebuild; a
retraction changes an unrelated predicate.

## Completed — R3.1 counterfactual branches

**Result.** `assume @src("branch") ...` seeds a `Hypothesized` fact.
`BranchDelta` + `Knowledge::branch` clone seeds/rules, apply assumptions and
retractions, and derive a new snapshot; the base is untouched. A rule-derived
fact is `Hypothetical` when any premise is a hypothesis, `Predicted` when it
depends on a forecast, and `Observed` wins the join. Proof nodes carry the tier,
so the tree prints `hypothesized`/`hypothetical`/`inferred`/`observed`
consistently.

**Evidence.** `tests/branch.rs`: branch state/pointwise hashes equal a
from-scratch `assume` program; base hash unchanged; Observed is not downgraded;
branch retraction equals a rebuild. `examples/branch.rhl` reports
`observed 0, inferred 0, predicted 0, hypothesized 1, hypothetical 1` and the
proof prints `[hypothetical by rule #0]`.

**Falsifier.** The base mutates; a branch-only fact is labelled Observed; the
branch hash differs from the rebuild.

## Completed — R4 scale and table query

**Result.** The predicate/argument index and delta-first join cut the 1k
two-body join from 141 ms to **12–19 ms** and measure **112–130 ms at 10k**.
`Knowledge::query` resolves open atoms against the materialized closure; the
closure is the table, so an SLG solver is deferred until lazy/streaming ingest
(`docs/decisions/0003-materialized-table.md`).

**Evidence.** 10k shallow query p95 **0.64 µs**; open-query p95 **0.42 µs**;
closure hash unchanged; 64 unit + 94 integration tests pass.

**Falsifier.** Any closure change; a slower join; a query path that re-derives
the table without a measured benefit.

## Falsified — R5 geometric bridge

**What was tested.** A feature-gated PGA bridge for `inside`, `left_of`,
`before`, `occludes`, `distance`, using `rheo-algebra` `Pga3` rotors and
`Line3`; numeric baseline on the same inputs.

**Passed:** predicate parity, rotor/translator associativity, degenerate-input
refusal.

**Failed:** the speed/simplicity gate.

| Measurement | PGA | Numeric |
|---|---:|---:|
| `inside`, 100k points | **341 µs** | **158 µs** |
| transport, 20k planes | **10.70 ms** | **39.96 µs** |

The wrapper was not materially simpler. The feature was deleted; no default
path depended on it. Record:
`docs/decisions/0004-geometric-bridge-falsified.md`.

**Falsifier for any future attempt.** A geometric bridge that is slower and not
simpler is deleted, not kept as decoration.

## Completed — R6 translator/schema baseline

**Result.** A separate, lexicon-driven translator (`src/translator.rs`,
`corpora/lexicon/html5.lex`) maps labeled fields and exact paraphrase frames to
ground clauses, or refuses. `tests/gold/html5-translator.gold` has **300
records** from the 89 non-void HTML5 entries: 267 book fields, 20 paraphrases,
3 subject/value holdouts, and 10 undefined terms. There are 203 positive
records, 308 expected atoms, and 97 refusal records. 180 book fields translate;
87 refuse because the book's value has a qualifier the schema cannot represent.
No clause is emitted without a span; no term maps by similarity.

**Evidence.** `cargo test --test translator -- --nocapture`:

```text
R6 translator: records=300 positive=203 atoms=308 precision=1.0000 recall=1.0000 f1=1.0000 exact_positive=203/203 refusals: expected=97 correct=97 spurious=0 ambiguous=0 rate=0.3233 span=308/308 (1.0000) engine_oracle=285/285 end_to_end=1.0000
engine oracle: 285/285 clauses observed; interactive_element(a)=Inferred; unknown holdout=Unknown; accuracy=1.0000
```

The same surface `contained in` maps to `contains` under `direct` and
`descendant_contains` under `transitive`; the same query `violates(a,a)` is
`Unknown` under `direct` and `Inferred` under `transitive`. All **300/300**
basis quotes resolve on the cited page when the local source is present. **54
unit + 34 integration** pass.

**Caveat.** The 1.0 is a closed-lexicon baseline, not open-domain translation.
The book fields and the lexicon share the book's structure; the 20 paraphrases
and 3 holdouts test frame invariance only.

**Record.** `docs/decisions/0005-translator-gold.md`.

**Falsifier.** A clause without a span; an undefined or ambiguous term that
maps; a changed definition that leaves the schema/answer unchanged; a paraphrase
that changes the predicate; a silently dropped qualifier; any similarity
fallback.

## Completed — R7 certificate format and checker

**Result.** `.rheom` v3 is a deterministic line snapshot of spans, aliases,
seeds, canonical rules, facts, proof nodes, roots, tiers, and intervals. It does
not re-emit the source. `rheo-llm rheom` writes it; `rheo-llm check` verifies it
without re-running the closure. `--json` and `--proof` cover query, audit,
retract, rheom, and check output. `rheo-bench` emits machine, command, commit, hashes,
and p50/p95/p99 timings.

**Verifier.** `check` validates the topological DAG, interval containment, rule
head/body matching under one substitution with a premise bijection, fact-seed
tiers, rule-node tiers, root completeness, alias canonicality, and the declared
state/pointwise/proof hashes. A tampered rule, span, tier, or hash fails even
when the header is recomputed to match the tampered body; a different valid
proof with matching hashes is accepted as an alternate certificate.

**Evidence.**

- `tests/rheom.rs`: **12** tests — byte-identical round-trips for sign, aliases,
  temporal, subsumption, contradiction, a mixed Hypothesized/Hypothetical/Inferred branch, a
  retraction, duplicate supports, and a 1k-fact snapshot; loaded snapshots
  answer and query the same; tampered rule/span/tier/hash failures; malformed
  counts and missing `end`; CLI write/check.
- `tests/smoke.rs`: `--json` proven/unknown results, `--proof`, stats hashes.
- `tests/audit.rs`: clean and contradictory JSON audits.
- `tests/benchmark.rs`: machine/commit/hash/percentile fields; deterministic
  hashes across runs.
- Release 10k two-hop: **parse 6.1–9.1 ms, closure 100.6–119.0 ms, open p95
  359–474 ns, point p95 554–702 ns**; `state_hash d0b5182dc2fb997a`,
  `pointwise_hash d6cdff912df58a03`, `proof_hash 2421a08a6d488c0a`.
- `cargo test`: **58 unit + 50 integration** pass.

**Record.** `docs/decisions/0006-rheom-format.md`.

**Falsifier.** A round-trip that changes the hash or loses a span; a certificate
that cannot be checked; a tampered step that passes; a benchmark without the
machine, command, or hashes.

## Completed — R4.1 retrieval and lazy slice

**Result.** The materialized table remains the only engine query path. BM25 and
term-graph BFS are retained **only as lab controls** in `src/retrieval.rs` and
`rheo-retrieval`; the demand-driven lazy slice was measured, matched the table
on all test queries, and was **deleted** because it lost the query-latency test.

**Fixed workload.** 10k edges, `two_hop` rule, five queries (two selective open,
one broad open, one ground, one selective edge), 50 samples, top-k 256.

| Mode | Build | Peak RSS | Selective p95 | Broad p95 | Mean recall |
|---|---:|---:|---:|---:|---:|
| Table | **103–114 ms** | **87.6–89.9 MB** | **0.61–1.09 µs** | **9.3–12.0 ms** | **1.000** |
| Lazy (deleted) | 21.3 ms | 85.0 MB | 5.8–7.1 µs | 81.4 ms | 1.000 |
| BM25 (lab) | 130–150 ms | 87.4–89.7 MB | 2.0–3.5 ms | 2.1–2.6 ms (top-k) | 0.805 |
| BFS (lab) | 121–143 ms | 87.3–89.6 MB | 1.6–2.1 ms | 44 ns (empty) | 0.800 |

`peak_rss_kb` is `/proc/self/status` `VmHWM`; the MB column is kB/1000.

Table hashes: `state_hash d0b5182dc2fb997a`,
`proof_hash 2421a08a6d488c0a` (pre-R3.1; the structural hash is in 0015).

**Decision.** The table wins selective latency and recall. Lazy builds 5× faster
and uses ~3–5% less RSS, but is 6–8× slower per query and has no proof path; a 3–5%
memory win does not justify a second execution model. BM25/BFS are slower,
lower-recall controls with no reliable memory win; they never enter the default
path. The 50 MB RSS target was later met by R4.2 (**47.7–48.1 MB**).

**Evidence.** `scripts/retrieval-bench.sh 10000 50 256`;
`tests/retrieval.rs`; `src/retrieval.rs` unit tests. Historical lazy parity
tests covered recursive, repeated-variable, temporal, and alias queries before
the path was deleted.

**Record.** `docs/decisions/0007-retrieval-lazy-falsified.md`.

**Falsifier.** A lazy path that replaces the table without beating query p95;
BM25/BFS in the default path; a memory claim without `VmHWM` and the command;
a retrieval candidate treated as truth without unification.

## Completed — R4.2 compact relational encoding

**Result.** The 10k gate is met: memory-only peak **46.9–47.4 MB**, and the
table-with-broad-query/truth benchmark peaks at **47.7–48.1 MB** (was 87.6–89.9 MB).
State/proof hashes are unchanged across the encoding slices; the proof hash is
canonical as of R3.1 (`0015`), so its literal value differs from the pre-R3.1
record. `.rheom` round-trips are byte-identical; query p95/recall did not
regress.

**Slices.**

1. `Complex` indexes share `Arc<GroundAtom>` with the canonical fact map.
2. `ProofGraph` nodes/roots and `SeedFact` share the canonical atom; roots use
   a `RootEntry` one-or-many shape.
3. `evaluate_owned` moves the consumed `Program` strings into seeds; span
   sources are `Arc<str>` interned by the parser; root entries avoid a `Vec`
   allocation for the common single interval.

**Evidence.**

| Measurement | Before | After |
|---|---:|---:|
| 10k memory-only peak RSS | 87.6–89.9 MB | **46.9–47.4 MB** |
| 10k table + broad query/truth peak | 87.6–89.9 MB | **47.7–48.1 MB** |
| State hash | `d0b5182dc2fb997a` | same |
| Proof hash (canonical R3.1) | `387c52e8efbe18a6` | same |
| Table build | 103–114 ms | **82–96 ms** |
| Selective p95 | 0.61–1.09 µs | **0.36–1.15 µs** |
| Broad p95 | 9.3–12.0 ms | **8.7–10.0 ms** |
| Mean recall | 1.000 | 1.000 |

Commands: `cargo run --release --quiet --bin rheo-retrieval -- --mode memory --facts 10000`;
`scripts/retrieval-bench.sh 10000 50 256`.

**Record.** `docs/decisions/0008-compact-encoding.md`.

**Falsifier.** A hash/proof/`.rheom`/query regression; a memory win that changes
display atoms or semantics; a compact encoding that becomes an entity registry.

## Completed — R6.1 held-out translator

**Result.** The translator is now measured on a split that can fail:

- **Dev:** 58 of 89 non-void entries, 174 records; supplies **13**
  `(predicate, value)` constants. Element names are schema constants.
- **Held-out:** 31 entries, 113 records; 41 covered fields, 40 complex
  refusals, 12 uncovered fields, 15 paraphrases, 5 undefined terms.
- Withheld constants (held-out-only): `sectioning content`, `heading content`,
  `form-associated element`, `labelable element`, `metadata content`.
- Gold: 287 records; generator `scripts/build-html5-heldout.py`; split manifest
  `tests/gold/html5-heldout-elements.txt`; file
  `tests/gold/html5-heldout.gold`.

**Evidence.** `cargo test --test heldout_translator -- --nocapture`:

```text
R6.1 heldout: records=287 dev=174 heldout=113 covered=56 positive_atoms=70
precision=1.0000 recall=1.0000 f1=1.0000 exact=56/56
refusals: expected=57 correct=57 precision=1.0000 recall=1.0000
spurious=0 false_accepts=0 ambiguous=0 span=70/70 (1.0000)
R6.1 paraphrase invariance: 55 atoms, 15 groups with paraphrases
R6.1 definition sensitivity: direct=Unknown, transitive=Inferred
R6.1 engine oracle: 55/55 covered clauses observed;
interactive_element(details)=Inferred; unknown=Unknown;
accuracy=1.0000; end_to_end=1.0000
```

**Caveat.** The relation/constant mapping is still a closed lexicon; this tests
new elements and held-out vocabulary refusal, not arbitrary English. The
**R6.2 deterministic gate and model proposer** are measured; the next evidence
corpus is the parked Dzogchen text.

**Record.** `docs/decisions/0009-heldout-translator.md`.

**Falsifier.** A held-out score only on dev constants; a withheld constant
mapped by similarity; a clause without the record span; a definition change
that leaves the schema/answer unchanged; engine accuracy measured on translator
output instead of gold clauses.

## Completed — R2 unit propagation

**Result.** A ground body literal supported by an `Observed` fact is a guard.
The planner lifts it out of the join, carries its intervals and proof roots as
fixed premises, and joins only the residual literals. A fully guarded rule fires
once, before the delta loop. An absent or `Inferred` ground literal is **not**
lifted, because it may become true later. Guards are observed, so the head stays
`Inferred`.

**Evidence.** `cargo test --test unit_propagation -- --nocapture`:

```text
R2 unit: guards=132 join_literals=165->33 nodes=19283->2119 reduction=9.10x
         pointwise=ea60cf7d859e202b state=ff41488fab8d5c30 proof_equal=true
R2 proof steps: 67/67 derived facts checked
R2 certificate: 182947 bytes, independent check ok
```

Fixture: 35 rules, 72 observed facts (64 seeds + 8 gates), 67 derived facts.
Join body literals **165 → 33**; join nodes **19,283 → 2,119 (9.10×)**;
pointwise and state hashes equal; every derived fact carries a rule proof step
citing its guards; no derived fact is `Observed`. `Propagation::Off` is the
reference path for the gate. Premise order can differ on a partially guarded
rule, so `proof_hash` can differ while the certificate remains valid.

**Record.** `docs/decisions/0010-unit-propagation.md`.

**Falsifier.** A pointwise/state change; a propagated fact without a proof step;
a tier upgrade; an absent or inferred ground literal lifted from the join; a
node reduction measured on the writer's own body-width count rather than
materialized join states.

## R3.2 — lazy branch view (first slice)

**Result.** `BranchView<'a>` borrows an immutable base and stores a
`BranchDelta`. It computes the transitive affected-predicate closure of the
delta. An unaffected query answers from the base without allocating a branch
closure; an affected query materializes the full branch through
`Knowledge::branch`, once, and reuses it. State, pointwise, and proof hashes
materialize and match the snapshot exactly. The borrow makes the base the shared
present by construction.

**Evidence.** `scripts/branch-bench.sh 10000 assume "snapshot view"` on a
20,000-fact base (10k edges + 9,999 two-hop + one label):

| 100 branches, assume `edge(x_i, n0)` | Snapshot | View |
|---|---:|---:|
| live RSS overhead over base | **1,924,780 KB (1.836 GiB)** | **4 KB** |
| peak RSS | 1.97 GB | 66 MB |
| per held branch | 19,248 KB | 4 KB / 100 |
| branch creation p50 | 81.7 ms | **0.179 µs** |
| unaffected fast-path queries | — | **100/100** |
| materialized branches | 100 | 1 |
| one materialization | 81.7 ms | **20,552 KB / 90.9 ms** |
| last state hash | `cda4fa4be2fbf1b5` | same |
| last proof hash | `3f6c39850640f3bf` | same |

`tests/branch.rs` has **7** tests: assume/retract hash equality, an unaffected
ground and open query without materialization, an affected query preserves the
tier, a retraction masks the base, and a two-rule transitive chain marks every
downstream predicate affected. `tests/branch_shared.rs` adds **7** shared-page
tests; `tests/branch_random.rs` adds a randomized differential gate. `cargo test`: **64 unit + 94 integration**.

**Boundary.** Positive assumption branches share pages; retraction, negative
assumptions, and negative rules take the full snapshot. See
`docs/decisions/0024-shared-branch-pages.md`; the lazy-view record is
`docs/decisions/0011-lazy-branch-view.md`.

## R3.2b — shared branch pages (done for monotone assumptions)

**Design.** `BranchView` keeps the base's fact and proof pages and stores only
the assumptions' delta. The overlay has a delta `Complex`, appended proof nodes
with virtual ids, and a fixed-point matcher over `base + delta`. Answers,
queries, contradictions, and hashes merge base and delta; the base is borrowed
immutably. Retractions, negative assumptions, and negative rules stay on the
full snapshot path.

**Measured (three runs, 100 branches, 10k edges).**

| Mode | Live overhead | Peak RSS | Creation p50 | First affected query p50 | Shared |
|---|---:|---:|---:|---:|---:|
| `snapshot-affected` | 1,946,080 KB | 1,992,108 KB | 90.41 ms | 4.821 µs | 0 |
| `view-affected` | **0–16 KB** | **49,332 KB** | **0.109 µs** | **5.632 µs** | **100/100** |

All runs end on state `cda4fa4be2fbf1b5`, proof `4b3fce4918b0e295`,
**20,002** facts and proof nodes. Peak RSS falls **40.4×**; creation falls
**~829,000×**; time to an affected answer falls **~15,700×**. The warm affected
lookup is 17% slower (4.821 → 5.632 µs) because it resolves the delta first; it
removes the 90 ms materialization that dominated the pattern.

**Boundary.** Shared only for positive assumptions over positive rules. The
measured retract run remains **1,922,928 KB / 79.2 ms** per branch. A root from a
shared view must be rendered through `BranchView::render`; `.rheom` and the CLI
branch command still use the full snapshot.

**Gate.** State/pointwise/proof hashes equal `Knowledge::branch`; base
unchanged; shared certificate verifies; 100/100 affected branches shared; peak
RSS and time improve ≥2×. **Met.**

**Falsifier.** A hash mismatch; a base mutation; a shared proof root that does
not verify; a retraction or negative rule taking the shared path; a win below
2×.

**Record.** `docs/decisions/0024-shared-branch-pages.md`; the trigger baseline
is `docs/decisions/0014-affected-branch-benchmark.md`.

## R6.2 — definitional gate + model proposer

**Result.** The exact lexicon is consulted first. On a miss, a deterministic
proposer normalizes the surface value (`sectioning content` →
`sectioning_content`; `where metadata or phrasing content is expected` →
`metadata_or_phrasing_content_expected`). The proposal is accepted only when
the definitional gate attests the same `(predicate, constant)` in the source's
definitional fields. No embedding, similarity score, or model is used.

The gate artifact is `tests/gold/html5-definitional-vocab.tsv`, generated by
`scripts/build-html5-definitional-vocab.py` from the local HTML5 text. It has
**16** values: 12 categories and 4 contexts. Quoted/prose category fields and
conditional fragments (`then`, `unless`, ...) are excluded. The first slice
proposes **category and context only**; `content` remains closed because its
fields contain structural prose, not named constants.

**Evidence.** `cargo test --test open_translator -- --nocapture`:

```text
R6.2 open: constants=16 unknown_atoms=12 proposed=12 correct=12
           gate_accepts=12 gate_false=0 gate_precision=1.0000 gate_recall=1.0000
R6.2 uncovered: records=12 exact=12/12 precision=1.0000 recall=1.0000 f1=1.0000
R6.2 undefined: refused=5/5 false_accepts=0
R6.2 heldout: positives=68 exact=68/68 refusals=45/45
              false_accepts=0 spans=106/106
```

- The 12 unknown atoms propose the expected constant; the gate accepts all 12.
- The 12 previously uncovered records are exact; P = R = F1 = 1.0000.
- The 5 undefined sentences refuse; no false accept.
- The full held-out split is 68 positives (56 R6.1 + 12 R6.2) and 45 refusals
  (40 complex book fields + 5 undefined), all refused.
- Every emitted clause cites the record span.

**Model proposer.** A local `Qwen3VL-8B-Instruct-Q4_K_M` run (llama.cpp,
temperature 0, seed 42, prompt `html5-proposer-v2`) proposes the same 12
constants. The fixture `tests/gold/html5-model-proposals.tsv` freezes the run;
`cargo test` does not load the model. The model sees the definitional field and
the phrase, never the expected constant. `scripts/propose-html5-model.py`
regenerates the fixture; `translate_with_proposer` injects it.

```text
R6.2 model: Qwen3VL-8B-Instruct-Q4_K_M.gguf (html5-proposer-v2) proposals=12
            unknown_atoms=12 correct=12 recall=1.0000
R6.2 model gate: accepts=12 correct=12 false=0 precision=1.0000 recall=1.0000
R6.2 model uncovered: records=12 exact=12/12 precision=1.0000 recall=1.0000 f1=1.0000
R6.2 model heldout: positives=68 exact=68/68 refusals=45/45
                    false_accepts=0 spans=106/106
```

Proposal recall **12/12**; gate **12/12** accepted and correct, no false
accepts; end-to-end **12/12** and full held-out **68/68** positives,
**45/45** refusals. The deterministic proposer is the control. The model adds no
coverage on this split; its value is the measured interface for a harder corpus.

**Record.** `docs/decisions/0012-definitional-gate.md` and
`docs/decisions/0013-model-proposer.md`.

**Boundary.** The model is a proposer, not a truth source; every candidate
passes the definitional gate, and a rejected candidate refuses. `content`
values remain out of scope for this slice. The next model experiment must show
a proposal-recall gain over the deterministic control on a harder split, with
gate precision unchanged.

**Falsifier.** Any false accept on an undefined term; a proposal accepted
without a `(predicate, constant)` row in the gate; a gain from the dev split,
the expected clauses, the full lexicon, or the model's prompt rather than the
definitional text; a content value accepted from structural prose; a model gain
that disappears when the gate is removed.

## Completed — Translator admission (2026-11-21)

**Result.** A clause now carries its admission provenance. Candidate translation
helpers (`translate_candidates`, `translate_open_candidates`,
`translate_with_proposer_candidates`) return `Translation::Candidates`, every
clause `Tier::Hypothesized`, with `ClauseBasis::Lexicon` or
`ClauseBasis::Definitional { pred, constant, evidence }`. `admit` validates the
clause against the schema/lexicon and discharges the gate: a `Definitional`
candidate is accepted only when the gate attests the same `(predicate, constant)`
and evidence is non-empty; otherwise it refuses with
`RefusalReason::GateRefused` at the clause span. Accepted clauses become
`Tier::Observed`. Direct `translate`/`translate_open`/`translate_with_proposer`
compose translation and admission, so they still return `Translation::Clauses`.

**Evidence.** `cargo test --test translator_admission`:

```text
test exact_lexicon_candidate_is_hypothesized_until_admitted ... ok
test proposal_is_a_candidate_and_the_gate_admits_it ... ok
test an_unsupported_proposal_is_refused_at_admission ... ok
test direct_translation_still_returns_admitted_observed_clauses ... ok
```

The exact lexicon candidate is `Hypothesized`/`Lexicon`; `admit` returns
`Observed`/`Lexicon`. The `category(canvas, embedded_content)` candidate cites
`html5:p34:canvas:Categories`, is gate-admitted, and becomes `Observed`. The same
candidate against a gate without the row refuses `GateRefused` at `html5:p34`.
The full suite is **66 unit + 122 integration = 188 tests**; `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, and `cargo test` are green.

**Record.** `docs/decisions/0030-translator-admission.md`.

**Falsifier.** A candidate labelled `Observed` before admission; a
`Definitional` clause admitted without a gate row or evidence; an unsupported
proposal that still returns a clause; a direct translation that returns
`Candidates`; an admitted clause with no span or basis.

## Next semantic gates (proposed 2026-11-21)

The review [`docs/brainstorming/2026-11-21-logic-llm-review.md`](./docs/brainstorming/2026-11-21-logic-llm-review.md)
names the collapsed distinctions and the next evidence step.

- [x] **Explicit closure.** `closed predicate/arity.` is required for NAF;
  undeclared absence refuses at the rule line. Strong negative facts are exempt;
  `.rheom` v3 carries the closure set and rejects a negative rule without it.
- [x] **Hypothesis is not prediction.** Branch assumptions are `Hypothesized`;
  rule consequences under them are `Hypothetical`; `Predicted` is reserved for a
  forecast of the actual world. The total-order query projection is preserved.
- [x] **Canonical root.** Every distinct rule support is kept; the answer root is
  chosen by highest tier, then lowest structural node hash. Reversing rule order
  leaves state, pointwise, proof hash, and root signature equal; fact order is
  the discourse clock and is held fixed.
- [x] **Translator admission.** A candidate clause is `Hypothesized` with its
  span and basis; the definitional gate is its proof obligation; only accepted
  clauses enter as `Observed`. `tests/translator_admission.rs`; 4/4;
  `docs/decisions/0030-translator-admission.md`.
- [x] **Small argument corpus.** Engine **32 facts + 3 rules + 21 queries** and
  translator gold **37 records** over claim, reason, scope, omission, and
  refutation. `tests/argument.rs`, `tests/argument_translator.rs`; dev/held-out
  section split; see `docs/decisions/0031-argument-corpus.md`.

**Gate.** An open predicate with a missing fact cannot produce a
negative-derived `Inferred` answer; a branch assertion is never labelled
`Predicted`; reversing clause order leaves state, pointwise, proof hash, and
answer root equal. **Closure, canonical-root, hypothesis,
translator-admission, and argument-corpus gates met.** The next evidence gate is
Introduction pages 19–26 and the remaining chapters in §Dzogchen argument
reconstruction.

**Falsifier.** `allowed(?x) :- user(?x), !blocked(?x)` with no `blocked` fact
returns `allowed(alice)` as `Inferred` without a `closed blocked/1` declaration;
or a two-support atom changes its answer root when rule order changes.

## Completed — small argument corpus (30–50 records)

This gate is smaller than the Dzogchen OCR window: one explicit argument,
hand-authored, with the distinctions the engine now has but the HTML5 corpus
does not exercise. It tests scope, omission, and refutation before a 245-page
scan can hide a schema error in OCR noise.

**Corpus shape.** 30–50 records; each record is one of:

- **claim:** what the argument asserts, with a section/span;
- **reason:** the premise that supports a claim, with the entailment edge;
- **scope:** provisional versus definitive, modelled as
  `holds(scope, claim)` rather than a global mode;
- **omission:** an explicit absence or unstated premise, not a silent negation;
- **refutation:** prasaṅga or direct refutation, modelled as
  `refutes(argument, thesis)`, not `!thesis`.

**Tasks**

- [x] Fix the engine schema and sorts for the seed: `claim`, `argument`,
  `thesis`, `scope`, `ground`, `path`, `fruit`, `room`; predicates `asserts`,
  `supports`, `entails`, `refutes`, `thesis_claim`, `scopes`, `holds`,
  `obscures`, `manifests`, `grounds`, `paths`, `empty`.
- [x] Hand-author the engine oracle: **32 facts + 3 rules** over one explicit
  argument, every record span-cited; **21** queries. `tests/gold/argument.rhl`,
  `tests/gold/argument.expected`, `tests/argument.rs`.
- [x] Build the translator lexicon and sentence-level gold over the same
  argument: surface forms map to `asserts`, `supports`, `entails`, `refutes`,
  `scopes`, `holds`, and the omission/refusal records. Every record cites a
  section span. `corpora/lexicon/argument.lex`,
  `tests/gold/argument-translator.gold`.
- [x] Split dev/held-out by section: `arg:s1`–`arg:s3` dev, `arg:s4`–`arg:s5`
  held-out.
- [x] Run the translator through the admission path: every positive clause is
  `Observed` with `Lexicon` basis; refusals carry the record span.
- [x] Measure clause P/R/F1, span coverage, refusal precision/recall, and
  argument-edge fidelity separately from engine oracle accuracy.
- [x] Gate: dev exact **1.0000**; held-out F1 **1.0000** (≥0.90) with zero false
  accepts; **100%** of emitted clauses span-cited; every authored
  entailment/refutation edge reproduced.
- [x] Record the result and the next decision in `tasks.md`; the Dzogchen OCR
  window is the next evidence gate.

**Engine seed evidence.** `cargo test --test argument -- --nocapture`:

```text
argument seed: facts=32 rules=3 queries=21 observed=8 inferred=5 unknown=8
               contradictions=0 spans=34/34
```

The seed proves the five distinctions the engine already has: a claim is
asserted; a reason is a `supports`/`entails` edge; provisional and definitive
scope do not collide; an omitted room is `Unknown` for both `empty(room)` and
`!empty(room)`; prasaṅga is `refutes(argument, thesis)`, not `!claim`; and
retracting one `refutes` edge removes only the dependent `refuted_claim`, not
the independent scope fact.

**Translator evidence.** `cargo test --test argument_translator -- --nocapture`:

```text
R6.3 argument translator: records=37 positive=32 refusals=5 precision=1.0000
  recall=1.0000 f1=1.0000 exact=32/32 refusals_ok=5/5 false_accepts=0
  spans=32/32
R6.3 argument split: dev records=22 exact=19/19 f1=1.0000 refusals=3/3;
  heldout records=15 exact=13/13 f1=1.0000 refusals=2/2 false_accepts=0
  spans=13/13
R6.3 argument engine: clauses=32 answers=21/21 unknown=8
```

The split is by **section**, with the lexicon as schema; it is not a withheld-
vocabulary holdout. R6.1 remains the vocabulary holdout. The end-to-end check
rebuilds the engine program from the 31 admitted clauses and recovers all 21
answers, including `refuted_claim` and `supported_claim`.

**Record.** `docs/decisions/0031-argument-corpus.md`.

**Falsifier.** A contradiction that only disappears by confusing provisional and
definitive scope; a claim accepted from undefined vocabulary; a clause without a
span; an argument edge the engine cannot explain; a score that measures agreement
with the lexicon author's wording rather than the text.

**Status.** Met for the seed: engine and translator gold, section split, and
end-to-end oracle. The Dzogchen Introduction followed in `0032` and the
continuum/two-stages slice in `0033`.

## Engineering review follow-ups (2026-11-21)

Method: [`docs/brainstorming.md`](./docs/brainstorming.md). Advisory review:
[`docs/brainstorming/2026-11-21-engine-review.md`](./docs/brainstorming/2026-11-21-engine-review.md).
One join, one candidate, one ledger.

- [x] **P1 — Candidate vs admitted clause.** `Clause.tier` and `Clause.basis`
  are private; `Clause::admitted` is the trusted constructor; `candidate` is
  module-private; `admit` is the only path to `Observed`; accessors are
  read-only. No answer or hash change; 171 tests green at that slice.
- [x] **P0 — One join kernel.** `Match`, `Guard`, `extend_match`, and `unify`
  live in `src/join.rs`; `join::match_body` is the one loop over a
  `MatchView`. `overlay.rs` implements the view and no longer has a duplicate
  `match_rule`. Gate: all state/pointwise/proof hashes equal; the 60-program,
  **1,732**-answer differential stays green. (The `.rheom` verifier keeps its
  independent rule check; a verifier is not an execution path.)
- [x] **P2 — Typed errors and invariants.** `src/error.rs` defines
  `EngineError` (`NoObservedSupport`, `NoObservedSpan`, `NegativeCycle`,
  `ClosureDidNotConverge`, `NotGround`, `NoProofRoot`, `Branch`, `Query`,
  `Internal`). Evaluation, retraction, query, branch, and `strata` return it;
  `join`/`overlay` use it; the CLI converts with `From<EngineError> for String`;
  the parser remains `ParseError`. Production `expect`s were audited: the
  remaining ones are ledger invariants (support key, answer roots, indexed
  BaseView fact, alias component), not user-input paths. 188 tests.
- [x] **P3 — Shared gold/test harness.** `tests/common/gold.rs` owns the
  seven-column `Record`/`load_gold`, the argument/Dzogchen `schema`, `Score` +
  `score_records`, `check_basis`, and `check_queries`. The argument and three
  Dzogchen translator tests plus the ablation gate use it. `tasks.md` is the
  single current-count ledger; `docs/testing.md` links rather than repeating
  the count.
- [x] **P4 — 100k benchmark before interning.** Measured at 100k: **199,999**
  complex facts, peak RSS **477,252 KB**, parse **144.8 ms**, closure
  **960.8 ms**; open p50/p95/p99 **238/249/747 ns**, point
  **395/426/955 ns** (100 samples, release). State `f630d4300c7e4be3`,
  pointwise `0dd7f17c25639b08`, proof `1a421a32ddec78bb`. No interning.
- [x] **P4b — pointwise hash scale.** `Complex::pointwise_hash` now sweeps
  interval boundaries with a commutative multiset digest (two atom hashes plus
  active count) instead of scanning every fact at every boundary. Compaction
  fixtures still agree; `pointwise_hash_changes_when_a_region_changes` checks a
  deliberate truth change. The pointwise literal changed from
  `5b408d7f141c3a12` to `ea60cf7d859e202b` on the unit fixture and from
  `d6cdff912df58a03` to `cfc528da67da32c6` at 10k.
- [x] **Dzogchen withheld-vocabulary gate.** Five source-only values removed
  from every predicate role; a deterministic role-prefix proposer supplies
  candidates and `tests/gold/dzogchen-withheld-gate.tsv` attests only the
  source-backed pairs. **5/5** recovered as `Definitional`/`Observed`, **4/4**
  unattested probes `GateRefused`, **0** false accepts; without the gate the
  same candidates refuse **5/5**. `tests/dzogchen_withheld.rs`; recovery and
  refusal are reported separately.
- [x] **Role projection (audited, deferred).** No current query or test needs
  roles that the total-order `Tier` erases: the support set already preserves
  multiple supports and the canonical root. No `RoleMask` or five-role bilattice
  was added. Revisit only with a failing query that names the lost role.

## Dzogchen argument reconstruction (Introduction done; full window next)

**Why.** The HTML5 corpus tests a technical lexicon. A Dzogchen text tests a
harder provenance problem: doctrinal terms are ambiguous, claims are scoped
(provisional versus definitive), and refutation is often prasaṅga rather than
classical negation. The target is a reconstruction of a stated argument, not an
adjudication of spiritual truth.

**Source.** `~/Downloads/books/the-practice-of-dzogchen.pdf` — 245 pages,
image-only scan, no text layer. It stays local and git-ignored.

**OCR decision (2026-11-21).** `scripts/pdf-to-text.sh`; Tesseract 5.5 at
300 DPI, `--psm 3`, `eng`, `preserve_interword_spaces=1`, page markers. Sample
pages 30–31 read the left column then the right, preserving Tibetan
transliteration and inline citations well enough to correct against the page
image. EasyOCR is the optional GPU path. PaddleOCR-VL-1.6 (0.9B, Apache-2.0) is
the layout fallback if a section defeats Tesseract. GLM-OCR was not selected:
its strength is structured/JSON extraction, not plain running text, and its
Arch install is less certain. Evidence: OmniDocBench v1.6,
[`paddleocr.dev/compare`](https://paddleocr.dev/compare), and the 2026
local-OCR comparison at [`vdf.ai`](https://vdf.ai/blog/best-local-ocr-models/).

**OCR probe (2026-11-21).** Front matter pages 1–12 and Introduction pages
14–26 (printed pages 4–16) were OCR'd to
`/mnt/storage/opencode/rheo-llm/dzogchen/` (local, git-ignored):

```text
front.txt          29,126 bytes   23 s   pages 1–12
introduction.txt   48,010 bytes   33 s   pages 14–26
```

The TOC identifies Part I / Introduction at PDF page 12 (printed page 1); the
chapter text begins at PDF page 14 (printed page 4). The column order,
transliteration, and inline citations are legible enough to correct against the
page image. This is an OCR probe, not a gold corpus.

**Tasks**

- [x] OCR one coherent section with page markers: Introduction, PDF pages
  14–26.
- [x] Choose one explicit argument in the OCR (the four distinctions between
  sutra and tantra) and hand-author a 30–50 record gold: claims, reasons,
  refutations, and scope. Every record cites a page. **39 facts + 3 rules + 21
  queries**, `tests/gold/dzogchen-introduction.rhl`.
- [x] Closed lexicon: sorts `claim`, `argument`, `thesis`, `scope`, `ground`,
  `path`, `fruit`; predicates `asserts`, `supports`, `entails`, `refutes`,
  `thesis_claim`, `scopes`, `holds`, `obscures`, `manifests`, `grounds`,
  `paths`. Scope qualifies the claim: `scopes(argument, scope)` is coverage,
  `holds(scope, claim)` is truth, and the projection joins both. It is not a
  global mode and not an argument property. Prasaṅga is
  `refutes(argument, thesis)`, not `!thesis`.
  `corpora/lexicon/dzogchen.lex`.
- [x] Split dev/held-out by page: `dz:p14`–`dz:p15` dev, `dz:p16`–`dz:p17`
  held-out. `tests/gold/dzogchen-introduction-translator.gold`.
- [x] Run the translator through the admission path: every positive clause is
  `Observed` with `Lexicon` basis; refusals carry page spans.
- [x] Measure clause P/R/F1, span coverage, refusal precision/recall, and
  argument-edge fidelity separately from engine oracle accuracy.
- [x] Gate: dev exact **1.0000**; held-out F1 **1.0000** (≥0.90) with zero false
  accepts; **100%** of emitted clauses page-cited; every authored
  entailment/refutation edge reproduced.
- [x] Record the OCR/gold decision and the next window in `tasks.md`:
  `docs/decisions/0032-dzogchen-introduction.md`.

**Evidence.** `cargo test --test dzogchen_introduction -- --nocapture`:

```text
dzogchen introduction: facts=39 rules=3 queries=21 observed=10 inferred=6
  unknown=5 contradictions=0 spans=42/42
```

`cargo test --test dzogchen_translator -- --nocapture`:

```text
R6.4 dzogchen translator: records=44 positive=39 refusals=5 precision=1.0000
  recall=1.0000 f1=1.0000 exact=39/39 refusals_ok=5/5 false_accepts=0
  spans=39/39
R6.4 dzogchen basis: 39/39 resolve on their cited page
R6.4 dzogchen split: dev records=27 exact=25/25 f1=1.0000 refusals=2/2;
  heldout records=17 exact=14/14 f1=1.0000 refusals=3/3 false_accepts=0
  spans=14/14
R6.4 dzogchen engine: clauses=39 answers=21/21 unknown=5
```

**Second slice — continuum and the two stages (pages 17–19).** The next
explicit argument is tantra as continuum: basis, path, result; the two stages
essential to every tantra; the lower tantras lack the perfection stage and the
union of the two stages. Engine **39 facts + 3 rules + 22 queries**; translator
**44 records** (39 positive, 5 refusals). `tests/gold/dzogchen-continuum.rhl`,
`corpora/lexicon/dzogchen-continuum.lex`,
`tests/gold/dzogchen-continuum-translator.gold`.

```text
dzogchen continuum: facts=39 rules=3 queries=22 observed=11 inferred=5
  unknown=6 contradictions=0 spans=42/42
R6.5 dzogchen continuum translator: records=44 positive=39 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=39/39 refusals_ok=5/5
  false_accepts=0 spans=39/39
R6.5 dzogchen continuum basis: 39/39 resolve on their cited page
R6.5 dzogchen continuum split: dev records=28 exact=27/27 f1=1.0000
  refusals=1/1; heldout records=16 exact=12/12 f1=1.0000 refusals=4/4
  false_accepts=0 spans=12/12
R6.5 dzogchen continuum engine: clauses=39 answers=22/22 unknown=6
```

The page split is `dz:p17`–`dz:p18` dev, `dz:p19` held-out. Every positive
clause is `Observed` with `Lexicon` basis; the basis check is **36/36** when the
local OCR is present. Record: `docs/decisions/0033-dzogchen-continuum.md`.

**Third slice — three outer tantras and outer/inner distinctions (pages
19–23).** Kriyayoga, Caryayoga, and Yogatantra are the three outer tantras.
Outer tantras view the two truths separately and meditate the two stages
separately; inner tantras view the two truths as union and meditate the two
stages in union. Engine **40 facts + 3 rules + 22 queries**; translator **45
records** (40 positive, 5 refusals).
`tests/gold/dzogchen-outer-inner.rhl`,
`corpora/lexicon/dzogchen-outer-inner.lex`,
`tests/gold/dzogchen-outer-inner-translator.gold`.

```text
dzogchen outer/inner: facts=40 rules=3 queries=22 observed=9 inferred=6
  unknown=7 contradictions=0 spans=43/43
R6.6 dzogchen outer/inner translator: records=45 positive=40 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=40/40 refusals_ok=5/5
  false_accepts=0 spans=40/40
R6.6 dzogchen outer/inner basis: 40/40 resolve on their cited page
R6.6 dzogchen outer/inner split: dev records=10 exact=6/6 f1=1.0000
  refusals=4/4; heldout records=35 exact=34/34 f1=1.0000 refusals=1/1
  false_accepts=0 spans=34/34
R6.6 dzogchen outer/inner engine: clauses=40 answers=22/22 unknown=7
```

The page split is `dz:p19`–`dz:p21` dev, `dz:p22` held-out. Record:
`docs/decisions/0034-dzogchen-outer-inner.md`.

**Lexicon ablation (safety gate).** Removing five values from every predicate
role refuses the 11 affected records; 29 unaffected stay exact; the 5 original
refusals still refuse; restoring the lexicon returns 45/45.

```text
R6.7 dzogchen ablation: ablated=5 affected=11 refused=16 unaffected=29
  exact=29 spans=29 restored=45/45
```

This proves a missing value refuses instead of guessing. It is not a
held-out-vocabulary recovery gate; the checked-in `0037` gate is the recovery
evidence. Record: `docs/decisions/0035-dzogchen-lexicon-ablation.md`.

**Fourth slice — three inner tantras (pages 23–26).** Mahayoga, Anuyoga, and
Atiyoga; the development/perfection/view emphases; all three train on the two
stages; the nine subdivisions; Atiyoga has no gradual visualization; the three
are not identical. Engine **39 facts + 3 rules + 22 queries**; translator **44
records** (39 positive, 5 refusals).
`tests/gold/dzogchen-inner.rhl`,
`corpora/lexicon/dzogchen-inner.lex`,
`tests/gold/dzogchen-inner-translator.gold`.

```text
dzogchen inner: facts=39 rules=3 queries=22 observed=11 inferred=5
  unknown=6 contradictions=0 spans=42/42
R6.9 dzogchen inner translator: records=44 positive=39 refusals=5
  precision=1.0000 recall=1.0000 f1=1.0000 exact=39/39 refusals_ok=5/5
  false_accepts=0 spans=39/39
R6.9 dzogchen inner basis: 39/39 resolve on their cited page
R6.9 dzogchen inner split: dev records=39 exact=36/36 f1=1.0000
  refusals=3/3; heldout records=5 exact=3/3 f1=1.0000 refusals=2/2
  false_accepts=0 spans=3/3
R6.9 dzogchen inner engine: clauses=39 answers=22/22 unknown=6
```

The page split is `dz:p23`–`dz:p25` dev, `dz:p26` held-out. Record:
`docs/decisions/0038-dzogchen-inner-tantras.md`.

**Falsifier.** A contradiction that only disappears by confusing provisional
and definitive scope; a claim accepted from undefined vocabulary; a clause
without a page span; a graph edge the engine cannot explain; a score that
measures agreement with the lexicon author's wording rather than the text.

**Status.** Introduction pages 14–26, Atiyoga pages 45–51, and the
scope-composition gate are modeled and gated at the argument level. The
remaining work is the full 245-page OCR, later chapters, and scope coverage.

**Composition gate.** `tests/dzogchen_composition.rs` namespaces each fixture's
local argument constant and merges the argument seed with the six Dzogchen
slices into one complex:

```text
composition: declared_facts=300 facts=439 observed=300 inferred=139
  raw_rules=21 canonical_rules=3 contradictions=0 scope_leaks=0
  orphaned_holds=0 unscoped=2/80 framing=2 scoped=39 missing=0
```

The old `asserts ∧ scopes` projection produces **509** facts (209 inferred);
the strict `asserts ∧ scopes ∧ holds` projection produces **439** (139
inferred), removing **70** false projections. P0.1 filled the 39 missing holds;
at classification the old rule leaked **109**. The argument seed and continuum
gold each had one false expectation; the introduction had a wrong `s_absolute` span and two
orphaned holds. All are corrected. Record:
`docs/decisions/0041-scope-composition.md`.

**Scope classification.** `tests/gold/scope-coverage.tsv` records all **41**
claims that were unscoped at classification:

- **2 framing**: the argument seed's support-region requirement and the
  fluency-hides-a-missing-premise diagnosis; deliberately unscoped.
- **39 scoped by P0.1**: doctrinal claims whose slice already declares the
  scope. Per slice: intro 7, continuum 8, outer/inner 4, inner 6, Mengagde 6,
  paths 8. Each now has one `holds` fact and one translator record.

`unscoped` is **2/80**; the composition test pins the per-slice partition and
requires every scoped claim to be held and projected.

## Next course (brainstorm 2026-11-21)

The engine is exact; the corpus is broad enough to test composition. The next
work should make the **grounded-LLM claim** measurable, not add another
homogeneous slice. A deterministic realizer over a closed proof would be
grounded by construction; it proves formatting, not grounding. The existential
risk is where evidence comes from.

**P0 — Classify scope coverage (done).** The 41 unscoped claims are classified
in `tests/gold/scope-coverage.tsv`: **2 framing** (deliberately unscoped) and
**39 missing** a `holds` fact, pinned per slice. Do not blanket-fill: a framing
claim has no scope to fabricate. Keep the composition invariant: zero leaks,
zero orphaned holds, exact partition, per-slice counts. P0.1 filled the 39
missing facts.

**P0.1 — Fill the 39 missing `holds` facts (done).** One `holds(scope, claim)`
and one translator `Holds:` record per row, reusing the existing claim surface.
Gate met: `unscoped` fell from **41 to 2**, composition stayed clean
(**300 declared facts, 439 total, 0 contradictions, 0 leaks, 0 orphaned
holds**), and every translator gold stayed exact (P=R=F1=1.0000).

**P1 — Model-proposed clause admission on unseen raw OCR.** This is the next
major gate; the protocol is fixed in
[`docs/brainstorming/2026-11-21-p1-model-admission.md`](./docs/brainstorming/2026-11-21-p1-model-admission.md).
Selected slice: Atiyoga pp. 53–55, the signs of attainment and the death
process (basis/result refutation, Thregchod/Thodgal scope, four dissolutions).

- [x] Select an unseen contiguous slice and fix the protocol.
- [x] Author the independent gold oracle and expected answers (pp. 53–54).
  `tests/gold/dzogchen-death.rhl`, `tests/dzogchen_death.rs`: **63 facts + 3
  rules + 20 queries**, **9 observed / 6 inferred / 5 unknown**, **66/66**
  spans; `docs/decisions/0042-dzogchen-death.md`.
- [x] Build the deterministic control; record recall. `scripts/p1-control.py`
  and `tests/p1_control.rs`: **53/63 atoms**, recall **0.8413**, precision
  **1.0000**, zero false positives; missing **7 supports + 3 entails**.
- [x] Run the frozen proposer on raw OCR; freeze the proposal TSV:
  `tests/gold/dzogchen-death-model-proposals.tsv`.
- [x] Run both arms through the gate with unattested, wrong-page, scope-swap,
  and polarity-flip probes: **4/4 refused**.
- [x] Measure proposal recall, exact clauses, zero false accepts, and
  `rheom check`: **15/63** atoms (recall **0.2381**, precision **1.0000**,
  zero false positives) versus control **53/63**; certificate ok.

No hand-authored per-page constant TSV in the model arm. The model proposes; it
never admits. Result: **no recall gain over the control** (15/63 vs 53/63), so
the frozen model does **not** enter the default path. The control remains the
baseline; the model arm is evidence, not a dependency. Falsifiers held: zero
probe false accepts, `rheom check` passed.

**P2 — Proof-to-text realizer (done).** `src/realize.rs` projects a proven atom,
a lexicon phrase, and the proof node's span into one sentence. Missing phrase or
span refuses; `Unknown` and contradiction are silent. CLI:
`rheo-llm <file> --say --lexicon <path> -p "<query>"`.

```text
In dzogpa chenpo, the text asserts that the five paths are completed in the
instant realization of intrinsic awareness.  [@src("dz:p50"), inferred]
```

`tests/realize.rs` covers eight proven queries and the missing-phrase/Unknown
gates. Record: `docs/decisions/0043-proof-to-text.md`.

**P3 — Temporal slice (done).** `tests/gold/dzogchen-death-temporal.rhl`
models the death boundary: `alive`/`mortal_body` hold `dz:p53..dz:p54`;
`dissolves` holds at `dz:p54`; `liberated`/`intermediate` hold
`dz:p54..dz:p55`; `freed` inherits the liberation interval by rule.

```text
alive(yogi) @ dz:p53  observed
alive(yogi) @ dz:p54  unknown
freed(yogi) @ dz:p54  inferred, valid dz:p54..dz:p55
```

State change is not contradiction; the certificate carries the derived interval.
Record: `docs/decisions/0044-death-boundary.md`.

**Order.** P0 done, P0.1 done, P1 done (model rejected), P2 done (voice), P3
done (time). The task list is complete. Do not add a
retrieval path, a second algebra, or a free-form generator. The model is a
proposer; the proof is the authority.

## Demo target — counterfactual compliance audit

Full contract: [`docs/demo.md`](./docs/demo.md).

**Corpus.** `tests/gold/html5-a.rhl` — the `<a>` entry from the HTML5 Pocket
Reference, pages 14–16.

**Session.**

1. `link_element(a)` and `interactive_element(a)` prove with page citations.
2. Branch: assume `contains(a, a)`; `violates(a, a)` becomes `Hypothetical`,
   while the base remains `Unknown`; `interactive_element(a)` stays `Inferred`.
3. Retract a misparsed attribute fact by span; rederive; audit the proof.
4. `audit` reports zero contradictions and resolves every span.

**Why it matters.** A real technical reference with exact, checkable facts and
page citations; the branch/retract/audit sequence is the thing an LLM+RAG stack
cannot do reliably. It exercises parser, aliases, compaction, subsumption,
intervals, retraction, branches, provenance, and audit in one session.

**Status.** Implemented. `./demo.sh` is the guided tour (HTML, Dzogchen,
branch, retraction, certificate). `scripts/demo-audit.sh` and
`tests/demo_audit.rs` run
the full CLI sequence; the retraction state hash equals a from-scratch rebuild
without the p15 facts. Measured: `link_element(a)` inferred at `html5:p15`;
`interactive_element(a)` inferred at `html5:p15`; `violates(a,a)` unknown;
branch `violates(a,a)` hypothetical with `@src("branch")`; retraction removes 7
facts, proof verify ok, contradictions 0; certificate ok; tampered state hash
exits 3.

**Gate.** Base answers unchanged after the branch; branch-only answers are
`Hypothetical`/`Unknown`; the retraction rederives; audit is clean; every citation
resolves to a real span.

**Translator material.** The reasoner is not trained. The demo uses a
hand-authored oracle fragment. A separate 1B–3B local translator, if used, is
evaluated on a 100–300 sentence-to-`.rhl` gold set from the HTML5 reference;
WordNet/Open English WordNet/VerbNet provide candidate senses, frames, and verb
classes (`training/README.md`); FrameNet and SemLink are manual. The Kiwix ZIM
is for later scale, and the two scanned books need OCR first. Predicates are
schema-defined: “contain” maps to the book's defined relation, not an English
similarity search. See [`docs/demo.md`](./docs/demo.md) and
[`docs/decisions/0002-schema-and-lexicon.md`](./docs/decisions/0002-schema-and-lexicon.md).

## Tooling decisions

The full evaluation is
[`docs/decisions/0001-logic-and-tooling.md`](./docs/decisions/0001-logic-and-tooling.md).

- **Accepted:** the `.rhl` fragment is Datalog-shaped (function-free,
  range-restricted, span-tagged, proof DAG). The engine is ours; no Prolog
  runtime and no e-graph in the default path.
- **Accepted:** `rheo-algebra` is the one GA layer. No second `clifford` or
  `nalgebra` stack. Missing operations are proposed upstream in `dzog3d` first.
- **Lab only:** `egg` may be tested for term canonicalization (E1) and geometric
  identities (E3); it does not enter the reasoner unless it beats the hand-written
  compaction with an unchanged closure hash.
- **Oracle only:** Scryer Prolog may cross-check small function-free closures
  (E2); it is not a dependency.
- **Deferred:** ASP (clingo) if defaults become central (E4); presheaf/sheaf
  semantics if contextual reasoning becomes a measured need. Hiley's 2012 paper
  does not formalize a presheaf logic; do not attribute it to him.
- **Accepted:** PDF corpus prep is `scripts/pdf-to-text.sh`: use the text layer
  when present, otherwise Tesseract 5 at 300 DPI with page markers. EasyOCR is
  the optional GPU path; PaddleOCR-VL-1.6 is the layout fallback;
  `scripts/ocr-books.sh` is the two-book wrapper.

| ID | Experiment | Gate | Status |
|---|---|---|---|
| E1 | `egg` vs. hand-written hash-consing/subsumption on 10k clauses | Closure hash unchanged; node reduction or time improves | Planned |
| E2 | Scryer vs. our closure on 20 small function-free programs | Ground closure matches | Planned |
| E3 | `rheo-algebra` PGA vs. numeric baseline | Parity and associativity passed; speed failed | **Falsified (R5)** |
| E4 | ASP (clingo) vs. our fragment on a defaults fixture | Expresses the case without losing provenance/determinism | Deferred |

## Testing

The corpus and gate plan is [`docs/testing.md`](./docs/testing.md). The short
version:

1. **Synthetic** `.rhl` programs with known closures (now).
2. **Hand-authored gold fragments** for the HTML5 Pocket Reference. The
   Dzogchen scan is OCR-ready through `scripts/pdf-to-text.sh`; its argument
   corpus stays parked until the next evidence window.
3. **Kiwix ZIM** `wikipedia_en_top_nopic` (about **2.75 GB**) for scale and
   translator robustness, not truth gold.
4. **Baselines**: flat Datalog (this engine), BM25, graph BFS; an LLM only as an
   accuracy ceiling.

## Evidence log

| Date | Evidence |
|---|---|
| 2026-11-21 | P3 death boundary: **6 facts + 1 rule + 6 queries**; `alive`/`mortal_body` end at `dz:p54`, `dissolves`/`liberated`/`intermediate` begin, `freed` inferred over `dz:p54..dz:p55`; **0 contradictions**; certificate **6 facts / 6 proof nodes**, interval verifies after round-trip. `tests/gold/dzogchen-death-temporal.rhl`, `tests/dzogchen_death_temporal.rs`; **188 tests** (66 unit + 122 integration). `docs/decisions/0044-death-boundary.md`. |
| 2026-11-21 | P2 proof-to-text: `src/realize.rs` emits one cited sentence from a proven atom, a lexicon phrase, and the proof span; missing phrase/span refuses, `Unknown` is silent; CLI `--say --lexicon`; `tests/realize.rs` **2/2** (eight exact sentences, root equals proof node, missing phrase `MissingPhrase`, Unknown `None`). **186 tests** (66 unit + 120 integration). `docs/decisions/0043-proof-to-text.md`. |
| 2026-11-21 | P0.1 scope coverage: added **39** `holds(scope, claim)` facts and **39** translator `Holds:` records; `unscoped` **41 → 2** (both framing). Composition **300 declared facts, 439 total, 300 observed, 139 inferred, 0 contradictions, 0 leaks, 0 orphaned holds**; old-rule leak **109 → 70**. Translator golds: intro **51/46**, continuum **52/47**, outer/inner **49/44**, inner **50/45**, Mengagde **44/39**, paths **52/47**, all P=R=F1=1.0000; ablation **49/49 restored**. **184 tests** (66 unit + 118 integration). |
| 2026-11-21 | P1 model gate (raw pp. 53–54): frozen Qwen3VL-8B proposed **28** clauses; gate accepted **15**, rejected **13** (6 claim term absent, 2 wrong page, 5 unknown claim); **15/63** gold atoms, recall **0.2381**, precision **1.0000**, zero false positives; **4/4** adversarial probes refused; accepted program **15 facts / 15 proof nodes**, `rheom check` ok. No recall gain over the **53/63** deterministic control; model not default. `tests/gold/dzogchen-death-model-proposals.tsv`, `tests/p1_model_gate.rs`; **184 tests** (66 unit + 118 integration). |
| 2026-11-21 | P1 deterministic control (raw pp. 53–54): **53/63 atoms**, recall **0.8413**, precision **1.0000**, zero false positives; every claim, hold, scope, ground, path, refutation, and manifestation matched; **0/7 supports** and **0/3 entails** remain. `scripts/p1-control.py`, `tests/gold/dzogchen-death-control.tsv`, `tests/p1_control.rs`; **183 tests** (66 unit + 117 integration). |
| 2026-11-21 | P1 gold oracle (death and attainment): **63 facts + 3 rules + 20 queries**, **9 observed / 6 inferred / 5 unknown / 0 contradictions**, **66/66** page spans; scope split `s_thregchod`/`s_thodgal`, refuted basis/result identity, polarity probe; `tests/gold/dzogchen-death.rhl`, `tests/dzogchen_death.rs`; **182 tests** (66 unit + 116 integration). `docs/decisions/0042-dzogchen-death.md`. |
| 2026-11-21 | Scope-coverage classification: **2 framing / 39 missing** out of **41** unscoped claims, pinned per slice (intro 7, continuum 8, outer/inner 4, inner 6, Mengagde 6, paths 8); `tests/gold/scope-coverage.tsv`, `tests/dzogchen_composition.rs`; composition stays **261 declared facts, 343 total, 0 contradictions, 0 leaks, 0 orphaned holds**. **181 tests** (66 unit + 115 integration). |
| 2026-11-21 | Scope composition: the seven fixtures merge into **261 declared facts, 21 raw rules, 3 canonical rules, 0 contradictions**; the strict `asserts ∧ scopes ∧ holds` projection yields **343** facts (**261 observed, 82 inferred**) versus **452** (191 inferred) under `asserts ∧ scopes`, removing **109** false projections. `tests/dzogchen_composition.rs`; argument seed corrected to **32 facts** / **37 translator records**, introduction to **39 facts** / **44 records**, and continuum to **39 facts** / **44 records**; **181 tests** (66 unit + 115 integration). `docs/decisions/0041-scope-composition.md`. |
| 2026-11-21 | Dzogchen five paths: engine **39 facts + 3 rules + 22 queries**, **11 observed / 5 inferred / 6 unknown / 0 contradictions**, **42/42** page spans; translator gold **44 records** (39 positive, 5 refusals), P=R=F1=**1.0000**, exact **39/39**, refusals **5/5**, false accepts **0**, spans **39/39**, basis **39/39**; page split dev **31/31** + 3/3, held-out **8/8** + 2/2, F1 **1.0000**; end-to-end **22/22**. `tests/dzogchen_paths.rs`, `tests/dzogchen_paths_translator.rs`; **180 tests** (66 unit + 114 integration). |
| 2026-11-21 | Dzogchen Mengagde trainings: engine **33 facts + 3 rules + 22 queries**, **11 observed / 5 inferred / 6 unknown / 0 contradictions**, **36/36** page spans; translator gold **38 records** (33 positive, 5 refusals), P=R=F1=**1.0000**, exact **33/33**, refusals **5/5**, false accepts **0**, spans **33/33**, basis **33/33**; page split dev **22/22** + 4/4, held-out **11/11** + 1/1, F1 **1.0000**; end-to-end **22/22**. `tests/dzogchen_mengagde.rs`, `tests/dzogchen_mengagde_translator.rs`; **178 tests** (66 unit + 112 integration). |
| 2026-11-21 | Dzogchen three inner tantras: engine **39 facts + 3 rules + 22 queries**, **11 observed / 5 inferred / 6 unknown / 0 contradictions**, **42/42** page spans; translator gold **44 records** (39 positive, 5 refusals), P=R=F1=**1.0000**, exact **39/39**, refusals **5/5**, false accepts **0**, spans **39/39**, basis **39/39**; page split dev **36/36** + 3/3, held-out **3/3** + 2/2, F1 **1.0000**; end-to-end **22/22**. `tests/dzogchen_inner.rs`, `tests/dzogchen_inner_translator.rs`; **176 tests** (66 unit + 110 integration). |
| 2026-11-21 | Dzogchen withheld-vocabulary gate: five values removed from every predicate role (**11** constant entries); role-prefix proposer + source-attested gate; **5/5** recovered as `Definitional`/`Observed`, **5/5** gate accepts, **4/4** unattested probes `GateRefused`, **0** false accepts, **5/5** no-gate controls refused, **5/5** spans. `tests/dzogchen_withheld.rs`, `tests/gold/dzogchen-withheld-gate.tsv`; **174 tests** (66 unit + 108 integration). |
| 2026-11-21 | P4b streaming pointwise hash: boundary sweep + commutative multiset digest replaces the per-boundary fact scan. 100k bench completes: **199,999** complex facts, parse **144.8 ms**, closure **960.8 ms**, open p50/p95/p99 **238/249/747 ns**, point **395/426/955 ns** (100 samples, release); state `f630d4300c7e4be3`, pointwise `0dd7f17c25639b08`, proof `1a421a32ddec78bb`; peak RSS **477,252 KB**. Unit fixture pointwise `ea60cf7d859e202b`; 10k `cfc528da67da32c6`. `complex::pointwise_hash_changes_when_a_region_changes`; **173 tests**. |
| 2026-11-21 | P0 one join kernel: `src/join.rs` owns `Match`, `Guard`, `extend_match`, `unify`, and `match_body`; `BaseView` and `OverlayView` are the only fact/proof views; overlay's duplicate `match_rule` is deleted. `tests/branch_random.rs`: **60 trials, 24 shared views, 1,732 ground answers**; `tests/branch_shared.rs` 7/7; 1k join **11.98 ms**, 10k join **98.72 ms**, open p95 **395 ns**; full suite **171**. |
| 2026-11-21 | Dzogchen lexicon ablation: remove five values (`c_outer_purity`, `c_inner_equalness`, `c_outer_vase_empowerment`, `c_inner_secret_empowerment`, `f_five_families`) from every predicate role; **11 affected records refuse**, **29 unaffected stay exact**, **5 original refusals** still refuse, **0 false accepts**, spans **29/29**; restored baseline **45/45**. `tests/dzogchen_ablation.rs`; **171 tests** (64 unit + 107 integration). Safety gate, not vocabulary recovery. |
| 2026-11-21 | Dzogchen outer/inner tantras: engine **40 facts + 3 rules + 22 queries**, **9 observed / 6 inferred / 7 unknown / 0 contradictions**, **43/43** page spans; translator gold **45 records** (40 positive, 5 refusals), P=R=F1=**1.0000**, exact **40/40**, refusals **5/5**, false accepts **0**, spans **40/40**, basis **40/40** on the cited page; page split dev **6/6** + 4/4, held-out **34/34** + 1/1, F1 **1.0000**; end-to-end **22/22**. `tests/dzogchen_outer_inner.rs`, `tests/dzogchen_outer_inner_translator.rs`; **170 tests** (64 unit + 106 integration). |
| 2026-11-21 | Dzogchen continuum / two stages: engine **36 facts + 3 rules + 22 queries**, **11 observed / 5 inferred / 6 unknown / 0 contradictions**, **39/39** page spans; translator gold **41 records** (36 positive, 5 refusals), P=R=F1=**1.0000**, exact **36/36**, refusals **5/5**, false accepts **0**, spans **36/36**, basis **36/36** on the cited page; page split dev **25/25** + 1/1, held-out **11/11** + 4/4, F1 **1.0000**; end-to-end **22/22**. `tests/dzogchen_continuum.rs`, `tests/dzogchen_continuum_translator.rs`; **168 tests** (64 unit + 104 integration). |
| 2026-11-21 | Dzogchen Introduction corpus: engine **37 facts + 3 rules + 21 queries**, **10 observed / 6 inferred / 5 unknown / 0 contradictions**, **40/40** page spans; translator gold **42 records** (37 positive, 5 refusals), P=R=F1=**1.0000**, exact **37/37**, refusals **5/5**, false accepts **0**, spans **37/37**, basis **37/37** on the cited page; page split dev **25/25** + 2/2, held-out **12/12** + 3/3, F1 **1.0000**; end-to-end **21/21**. `tests/dzogchen_introduction.rs`, `tests/dzogchen_translator.rs`; **166 tests** (64 unit + 102 integration). |
| 2026-11-21 | Dzogchen OCR probe: front matter pages 1–12 (**29,126 bytes, 23 s**) and Introduction pages 14–26 (**48,010 bytes, 33 s**) to `/mnt/storage/opencode/rheo-llm/dzogchen/` (local, git-ignored). TOC places Part I / Introduction at PDF p12 (printed p1); column order, transliteration, and citations legible. Gold, lexicon, and split pending. |
| 2026-11-21 | Argument corpus (translator + engine): `tests/gold/argument-translator.gold` **36 records** (31 positive, 5 refusals), exact **31/31**, P=R=F1=**1.0000**, refusals **5/5**, false accepts **0**, spans **31/31**; section split dev **18/18**, held-out **13/13**, F1 **1.0000**; end-to-end engine **21/21** answers from the 31 admitted clauses. `tests/argument_translator.rs`; **164 tests** (64 unit + 100 integration). |
| 2026-11-21 | Argument seed (engine oracle): `tests/gold/argument.rhl` **31 facts + 3 rules + 21 queries** over claim, reason, scope, omission, and refutation; **8 observed, 5 inferred, 8 unknown, 0 contradictions, 34/34 spans**; `tests/argument.rs`. Provisional/definitive scope do not collide; `empty(room)` and `!empty(room)` both `Unknown`; prasaṅga is `refutes`, not `!claim`. **163 tests** (64 unit + 99 integration); translator gold followed in the next row. |
| 2026-11-21 | Translator admission: candidates `Hypothesized` with `ClauseBasis` (`Lexicon`/`Definitional`); `admit` validates the clause and discharges the definitional gate; unsupported proposals refuse `GateRefused`; accepted clauses are `Observed`; direct translation still returns `Clauses`. `tests/translator_admission.rs` **4/4**; **162 tests** (64 unit + 98 integration); fmt/clippy/test green. |
| 2026-11-20 | Path dependency compiles `rheo-algebra v0.2.0` from `../dzog3d/crates/rheo-algebra`. |
| 2026-11-20 | `cargo test`: **20 unit + 4 integration** pass (pre-temporal). |
| 2026-11-20 | CLI demo: `sign(bob,treaty)` inferred with a two-premise proof; unknown exits 1; contradiction exits 2. |
| 2026-11-20 | Temporal intervals landed: `valid`, span orders, `--as-of`, derived interval intersection, proof containment. `cargo test`: **27 unit + 6 integration** pass. CLI: `unsigned` observed before `ch4:p21`, unknown after; `sign` inferred before, unknown after; `signed` observed after; no contradiction. |
| 2026-11-20 | `audit` landed: `audit examples/temporal.rhl` → proof verify ok, `contradictions: 0`, exit 0; `audit examples/contradiction.rhl` → `contradictions: 1`, both intervals/proofs, exit 2. `cargo test`: **28 unit + 7 integration** pass. |
| 2026-11-20 | Semi-naive + predicate index landed. 10k shallow gate: **parse 8 ms, closure 26 ms, 10,002 facts, query p95 0.6 µs** (optimized test profile). 1k two-body join: **141 ms**; dense-join index is R4. `cargo test`: **28 unit + 9 integration** pass. |
| 2026-11-20 | R2 safe compaction landed: alpha rules, body order, exact duplicate body literals, exact rule dedup, all spans retained; `state_hash` order-independent. Paraphrase closure equal; **fact 2.50×, rule 3.00×, body 3.33×, clause 2.52×**. `cargo test`: **32 unit + 10 integration** pass. |
| 2026-11-20 | R2.1 entity merge landed: term aliases, lexicographic union-find, constant substitution in facts/valids/rules/queries, alias provenance in audit. No-alias/self-alias state hashes unchanged; alias programs match the direct canonical program; merge order independent. `cargo test`: **40 unit + 15 integration** pass. |
| 2026-11-20 | R2.2 general rule subsumption landed: one-way `head(R)θ = head(S)` and `body(R)θ ⊆ body(S)` matching; only proven subsumed rules dropped; all spans retained. `examples/subsumption.rhl`: raw 2 → canonical 1; pointwise hash equal; exact state hashes differ by design. `cargo test`: **45 unit + 17 integration** pass. |
| 2026-11-20 | R3 retraction landed: observed-support removal, affected-predicate BFS, over-delete, full inferred rederive, source-label hashes, CLI `retract --span`. **100 retractions on 10k: p95 41.16 ms latest strict run (36–41 ms across runs)**; state hash equals rebuild. `cargo test`: **46 unit + 21 integration** pass. |
| 2026-11-20 | R3.1 branches landed: `assume` Predicted seeds, `BranchDelta`/`Knowledge::branch` functional snapshot, Predicted tier propagation, proof-node tiers. Branch state/pointwise hashes equal a from-scratch `assume` program; base hash unchanged; Observed never downgrades. `cargo test`: **47 unit + 25 integration** pass. |
| 2026-11-20 | R4 scale/table landed: predicate/argument index, delta-first join, `Knowledge::query` open table. **1k join 12–19 ms; 10k join 112–130 ms; open-query p95 0.42–0.50 µs**; closure hash unchanged. `cargo test`: **47 unit + 27 integration** pass. |
| 2026-11-20 | R5 geometric bridge **falsified and deleted**: parity and rotor/translator associativity passed; `inside` 100k **341 µs PGA vs 158 µs numeric**; transport 20k **10.70 ms vs 39.96 µs**; wrapper not simpler. Default suite unchanged at **47 unit + 27 integration**. |
| 2026-11-20 | R6 translator/schema baseline landed: **300 records** (267 book fields, 20 paraphrases, 3 holdouts, 10 undefined), **203 positive / 308 atoms / 97 refusals**. Closed lexicon **P=R=F1=1.0000**; 97/97 refusals; 308/308 spans; engine **285/285** oracle clauses `Observed`, derived rule `Inferred`, unknown holdout `Unknown`. Definition sensitivity: `violates(a,a)` is `Unknown` under `direct`, `Inferred` under `transitive`. `cargo test`: **54 unit + 34 integration** pass. |
| 2026-11-21 | R7 certificate format landed: `.rheom` v3 byte-identical round-trips; independent rule-step/interval/tier/alias/root/hash checker; `check`, `rheom`, `--json`, `--proof`, and `rheo-bench`. Tampered rule/span/tier/hash fail even with recomputed headers. Release 10k: **parse 6.1–9.1 ms, closure 100.6–119.0 ms, open p95 359–474 ns, point p95 554–702 ns**. `cargo test`: **58 unit + 50 integration** pass. |
| 2026-11-21 | R4.1 measured: **table default** (selective p95 **0.61–1.09 µs**, broad **9.3–12.0 ms**, recall **1.000**, peak RSS **87.6–89.9 MB**); **lazy deleted** (build **21.3 ms**, RSS **85.0 MB**, selective **5.8–7.1 µs**, broad **81.4 ms**); BM25/BFS **lab-only** (mean recall **0.805/0.800**). 50 MB RSS target open. `cargo test`: **61 unit + 52 integration**. |
| 2026-11-21 | R4.2 first slice: `Complex` indexes share `Arc<GroundAtom>` with the canonical map. 10k peak RSS **69.4–71.4 MB** (was 87.6–89.9 MB); state/proof hashes unchanged; `.rheom` tests pass; selective p95 **0.52–0.95 µs**, broad **9.58 ms**. 50 MB gate still open. `cargo test`: **61 unit + 52 integration**. |
| 2026-11-21 | R4.2 second slice: `ProofGraph` nodes/roots and `SeedFact` share the canonical `Arc<GroundAtom>`; roots use a flat `Vec` per atom. 10k peak RSS **62.8–64.7 MB** (from 69.4–71.4 MB); state/proof hashes unchanged; `.rheom` tests pass; selective p95 **0.42–1.00 µs**, broad **9.5–10.0 ms**. 50 MB gate open. `cargo test`: **61 unit + 52 integration**. |
| 2026-11-21 | R4.2 gate met: indexed/proof/root/seed atoms share `Arc<GroundAtom>`; `evaluate_owned` moves Program strings; span sources are `Arc<str>`; `RootEntry` avoids per-root Vecs. 10k memory-only peak **46.9–47.4 MB**, table+broad-query **47.7–48.1 MB**; state/proof hashes unchanged; `.rheom` tests pass; selective p95 **0.36–1.15 µs**, broad **8.7–10.0 ms**. `cargo test`: **61 unit + 53 integration**. |
| 2026-11-21 | Hypothesis vs prediction: branch assumptions `Hypothesized`, consequences `Hypothetical`; `Predicted` reserved for forecasts. Stats/JSON/`.rheom` v3 labels; R0 `14-assume` now 1 hypothesized + 1 hypothetical. `tests/hypothesis.rs`; **158 tests** (64 unit + 94 integration). |
| 2026-11-21 | Canonical proof roots: every distinct rule support retained; roots sorted by highest tier then lowest structural node hash; canonical rule order. Reversing rule order keeps state/pointwise/proof hashes and root signature equal; `.rheom` round-trip. `tests/canonical_roots.rs`; **154 tests** (64 unit + 90 integration). |
| 2026-11-21 | Explicit closure: NAF requires `closed predicate/arity.`; strong negative facts/queries exempt; `.rheom` v3 carries closures and rejects a negative rule without one. Parser refusals **57 cases / 53 sites / 51 templates**; `tests/closure.rs`; **151 tests** (64 unit + 87 integration). |
| 2026-11-21 | Randomized branch differential gate: 60 generated programs, **1,732** ground answers; 24 shared, 36 fallback. Found and fixed non-topological proof upgrades and root corruption; alternate roots + rule-tier normalization; `.rheom` reachability check. **147 tests** (64 unit + 83 integration). Design review: explicit closure, hypothesis/prediction split, canonical roots. |
| 2026-11-21 | R3.2b shared branch pages: positive assumption branches store delta facts/proofs over the base. 100 affected branches **1.946 GB → 0–16 KB** live, peak **1.99 GB → 49.3 MB (40.4×)**, creation **90.41 ms → 0.109 µs**, first affected query **5.632 µs**; state/pointwise/proof equal. `tests/branch_shared.rs`; retraction/negation stay snapshot. `cargo test`: **64 unit + 83 integration**. |
| 2026-11-21 | Parser-refusal coverage: 51 cases over 47 `ParseError` sites, line and message asserted; count tripwire; R0 met. `cargo test`: **64 unit + 75 integration**. |
| 2026-11-21 | R0 gold corpus: 20 programs, 28 queries; 7 observed, 9 inferred, 2 predicted, 9 unknown, 1 contradiction; `.expected` format and `tests/r0_gold.rs` query-order/tier runner. `cargo test`: **64 unit + 73 integration**. |
| 2026-11-21 | Source-line schema errors: `PredDecl`/`Fact`/`ValidFact`/`Alias`/`Rule` and query lines; undeclared predicate/sort, arity, unsafe negation now report physical lines. Fixtures `schema-line-predicate/sort/arity/negation`; `tests/schema_lines.rs`; 136 tests. |
| 2026-11-21 | Quoted constants with escapes: `"Ada Lovelace"`, `"back\\slash"`, `"quote\"inside"`; escaped, canonical keys; quoted aliases; `.rheom` quoted-atom tokenizer. Valid/invalid fixtures; `tests/quoted.rs`; 135 tests. |
| 2026-11-21 | Declared-sort validation: optional closed vocabulary when `sort` lines are present; constants and rule variables must stay in one sort; negative bodies included. Invalid fixtures `sort-undeclared`, `sort-constant`, `sort-variable`; valid fixture `sort-valid`; `tests/sorts.rs`. HTML5 category/content overlap modeled with a shared `value` sort. `cargo test`: **64 unit + 70 integration**. |
| 2026-11-21 | Stratified negation-as-failure: rule bodies accept `!p(...)` when the predicate graph has no negative cycle; safe negative variables must be positive-bound; evaluation runs strata in order and NAF reads only completed lower strata. `tests/negation.rs` covers closure, lower strata, cycle rejection, unsafe variables, retraction, branch, and `.rheom` absence checks. `cargo test`: **64 unit + 69 integration**. |
| 2026-11-21 | Real-text HTML5 paraphrase corpus: `<a>` pp. 14–16 with body-order/alpha/duplicate variants and two subsumed rules. Compaction state/pointwise equal to raw and to the base model; **fact 1.38×, rule 2.67×, body 2.75×, clause 2.16×**; 2 subsumed. `cargo test`: **64 unit + 63 integration**. |
| 2026-11-21 | Sort-aware alias rejection: parser infers constant sorts from model atoms; disjoint-sort aliases fail with the alias span; same-sort aliases merge. Fixtures `alias-cross-sort.rhl` / `alias-same-sort.rhl`; `tests/aliases.rs` gate. `cargo test`: **64 unit + 62 integration**. |
| 2026-11-21 | Predicate-local retraction: unaffected facts/proofs retained; only affected-head rules run; canonical structural `proof_hash` (sorted node/premise hashes). 100 retractions on 10k **p95 23–27 ms across runs** (was 36–41 ms); state/pointwise/proof hashes equal a from-scratch rebuild; local join nodes below full. `cargo test`: **64 unit + 61 integration**. |
| 2026-11-21 | Counterfactual audit demo implemented end-to-end: CLI `branch --assume`, `retract --audit -p`, base/audit/check/tamper sequence; `scripts/demo-audit.sh` and `tests/demo_audit.rs`. Base `link_element`/`interactive_element` inferred at `html5:p15`; `violates(a,a)` unknown; branch predicted; retract 7 facts, proof verify ok, contradictions 0; tamper exits 3; retraction state hash equals a from-scratch rebuild. `cargo test`: **61 unit + 61 integration**. |
| 2026-11-21 | R3.2b affected-branch benchmark: 100 held branches, affected query on each. Snapshot **1,924,780 KB**; view-affected **1,924,912 KB** (+0.007%), query p50 **84.1 ms** vs **6.8 µs** on the snapshot. Unaffected view stays **4 KB**. Same state/proof hashes. Decision: **full page sharing deferred**; the one-at-a-time audit does not need it. `cargo test`: **121**. |
| 2026-11-21 | R6.2 model proposer: Qwen3VL-8B-Instruct-Q4_K_M (llama.cpp, temp 0, seed 42, prompt v2) proposes the 12 definitional constants; frozen fixture `html5-model-proposals.tsv`; `translate_with_proposer` keeps the gate authoritative. **12/12** proposals; **12/12** gate accepts, **0** false; 12/12 exact; full held-out **68/68** positives, **45/45** refusals, **106/106** spans. Deterministic control remains default. `cargo test`: **61 unit + 60 integration**. |
| 2026-11-21 | R6.2 deterministic definitional gate: `propose_constant` normalizes category/context values; a 16-row source-attested gate decides. **12/12** unknown atoms proposed and accepted; **12/12** uncovered records exact (P=R=F1=1.0000); **5/5** undefined refusals; **45/45** held-out refusals; **106/106** spans; gate precision/recall **1.0000**. Model proposer open. `cargo test`: **61 unit + 59 integration**. |
| 2026-11-21 | R3.2 first slice: lazy `BranchView` borrows the base and stores a delta; affected-predicate closure; 100 held branches on 20k facts **1.84 GiB → 4 KB**, creation **81.7 ms → 0.179 µs**, 100/100 unaffected queries, one materialization **20,552 KB / 90.9 ms**, state/proof hashes equal the snapshot. R3.2b full sharing conditional; R6.2 next. `cargo test`: **61 unit + 58 integration**. |
| 2026-11-21 | R2 unit propagation landed: ground observed guards lifted from the join; 35-rule fixture, 132 guards, body literals **165→33**, join nodes **19,283→2,119 (9.10×)**; pointwise/state equal; 67/67 proof steps; no tier upgrade. `Propagation::Off` reference retained. `cargo test`: **61 unit + 55 integration**. |
| 2026-11-21 | R6.1 held-out translator split: 58 dev / 31 held-out elements; 287 records; 13 dev constants; **P=R=F1=1.0000** on 70 covered atoms; **57/57** refusals; **70/70** spans; **15** paraphrase groups; definition direct/transitive; engine **55/55**; end-to-end **1.0000**. R6.2 open-domain induction open. `cargo test`: **61 unit + 54 integration**. |
| 2026-11-21 | PDF OCR tool added (`scripts/pdf-to-text.sh`): text layer via `pdftotext`, else Tesseract 5.5 at 300 DPI (`--psm 3`, page markers); EasyOCR optional. Probe: Dzogchen scan (245 image-only pages), pages 30–31 in 4 s; column order correct; transliteration/citations legible. Argument corpus parked. |
| 2026-11-20 | `pdftotext` reads the HTML5 Pocket Reference (261 KB, 184 pages); the other two PDFs are image scans (245 and 407 pages) and need OCR. |
| 2026-11-20 | Kiwix latest `wikipedia_en_top_nopic_2026-09.zim` is **2,745,850,723 bytes**. |

## Open decisions

1. **Name (resolved).** Engine `rheo-reason`; interface `rheo-llm`. The Cargo
   package is `rheo-reason`; the `rheo-llm` CLI and translator remain the
   interface. The translator shares the crate until a measured dependency
   boundary justifies a split. See `docs/decisions/0026-naming.md`.
2. **`Origin`.** Move `Origin`/provenance into `rheo-algebra`? This requires a
   coordinated change in `dzog3d`; do it only with the graphics gates green.
3. **Corpora.** The HTML5 reference remains the first gold corpus. The
   Dzogchen scan now has an OCR path; its argument reconstruction is parked
   until the next evidence window. OCR any other scanned book only when a task needs it.
4. **ZIM.** Download the full 2.75 GB top_nopic, or start with a small topical
   ZIM? Recommended: no download until the synthetic and book gates are green.
5. **Format.** `.rheom` v3 is a deterministic line protocol, not `serde` JSON;
   mmap and BLAKE3 wait for a measured need.

## Do not

- Do not edit `../dzog3d` to make this project compile.
- Do not commit PDFs, ZIM files, extracted text, or `.rheom` models.
- Do not add `wgpu`, `bevy`, or `rheo-dzog` to the core dependencies.
- Do not add a second GA stack; `rheo-algebra` is the one algebra.
- Do not put `egg` or Scryer in the default path; they are an experiment and an
  oracle.
- Do not put a Clifford type on the default reasoning path.
- Do not call spider fusion on propositions, a groupoid on entailment, or PGA
  meet/join on syntactic unification.
