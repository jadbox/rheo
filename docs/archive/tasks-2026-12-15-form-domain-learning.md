# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-15.** The completed shape/domain-learning ledger is
> archived at
> [`docs/archive/tasks-2026-12-15.md`](./docs/archive/tasks-2026-12-15.md).
> The design notes remain in [`docs/plan-learning.md`](./docs/plan-learning.md).
>
> **Current focus: expand auto-discovery carefully.** Add readers for
> structured books only when their evidence is held-out valid, replayable,
> text-free, and precision-gated. More active domains are not the goal by
> themselves; every admitted domain must earn its place.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier. A claim is not done because it prints a proposal; it is done when
> a cited witness, a gated write, and an oracle agree.

## Starting point (evidence, not tasks)

- Library v19 (`domain-extractor/v19`): **36 analyzed** (29 books + 7 blessed),
  **11 active domains**, **5 auto candidates / 4 admitted / 1 quarantined**
  (`tour-of-wgsl` `duplicate_domain`), held-out 290/290 (schema-kind check),
  26 scoped `invokes_command` contributions to `bash`, 1.8 MB domain model,
  280 KB / 67 shapes / 221 sections shape model; `model verify` passes.
- Auto-admitted: `html5` (markup recipes), `bash` (shell prompts), `rust` and
  `go` (page-form language declarations). Only these four structural surfaces
  have readers today.
- The other library sources are mostly prose/narrative/poetry/dictionary or
  unsupported theory outlines (OpenLogic, Calculus, Business Law, Spinoza,
  Constitution, Blackstone, Bun TypeScript, HTML5 Pocket Reference).
- Broad `function`/`const` detection was tried and rejected: HTML5 Cookbook
  contains JavaScript examples and Calculus contains `function f(x)` notation,
  so raw keyword matching misclassifies them. Code context must be segmented
  first.
- Pre-existing unrelated failure: `proposal::tests::the_real_changelog_is_zero_delete_update_with_named_refusals`
  also fails at clean `HEAD`.

## 1. True leave-one-section-out validation — `[x]`

**Requirement.** Validate every candidate by holding out whole sections before
extraction, deriving schema roles/types only from training sections, then
predicting and replaying held-out normative blocks. The existing schema-kind
check remains a cheap pre-gate, not the final evidence. Report precision and
recall separately from replay.

**Slices.**

- [x] 1.1 Pre-scan structural section sets (markdown headings, recipe titles,
  page headings, shell chapters) before extraction and choose held-out sections
  deterministically. Numbered outlines now reuse the same selector through
  `DocumentOutline.numbered_headings` in §2.
- [x] 1.2 Training-only kind/role map from non-held-out units (concept names,
  unit-kind bucket, syntax lead token from the source line) predicts held-out
  unit kinds; missing evidence abstains rather than matching. Term fallback
  uses the declared heading cue on section+name only when that kind is present
  in the training map.
- [x] 1.3 Store `held_out_precision_bps` and `held_out_recall_bps` in
  `AdmissionEvidence`, verify/gate both, and include them in the content hash
  only when nonzero so older evidence hashes still verify.
- [x] 1.4 Calibrate on fixtures and library v20 (`domain-extractor/v20`):
  292 held-out blocks / 290 matched overall; admitted auto domains all
  10000 bps precision and recall (`html5` 95/95, `go` 66/66, `bash` 33/33,
  `rust` 67/67); `tour-of-wgsl` duplicate evidence 29/31 (9354 bps) and still
  quarantines `duplicate_domain`; 11 active domains, 26 contributions,
  1.8 MB model, `model verify` passes, library training ~15 s; domain_induct
  13 tests. Fixtures enriched with repeated kinds so a held-out section's
  kind is genuinely learnable from training sections.

**Falsifier.** A held-out section contributes concepts/signatures/types to the
predictor; held-out precision or recall below threshold still admits; an
abstention counts as a match; or old evidence stops verifying.

## 2. Page-outline theory adapter — `[x]`

**Requirement.** Extend the shared `DocumentOutline` and structured induction
with numbered heading/chapter/article/section and
definition/axiom/theorem/proposition/proof/summary blocks for `logic`,
`mathematics`, `law`, and `system` schemas. Extract typed terms, roles,
relations, and explicit claim units without storing source prose. Calibrate on
OpenLogic, Calculus, Spinoza, US Constitution, Business Law, and Blackstone.

**Slices.**

- [x] 2.1 Extended `doc_outline` with `NumberedHeading` and `TheoryBlock`
  spans (definition/axiom/theorem/lemma/proposition/corollary/rule/proof/
  summary/article/section/chapter/part), filtering TOC dot leaders, page
  numbers, prose markers, duplicate page headers, and trailing Project
  Gutenberg license boilerplate. Detection scoring and theory extraction read
  the same outline.
- [x] 2.2 `extract_outline_theory_book` lowers headings and explicit theory
  claims into typed concepts/relations/units with replayable `line:start-end`
  spans, proof support units, explicit `AdmissionEvidence.claims`, and
  structural concepts/relations reserved past extraction caps. Theorems are
  never counted as recipes.
- [x] 2.3 Theory admission requires explicit claims >=3, structural headings
  >=2, theory density >=10 bps, typed relations, replay, true held-out
  precision/recall, consistency, and router expectation. Duplicate domain
  collisions (exact or salient-prefix names, e.g. `constitution` vs
  `constitutional_law`) quarantine as `duplicate_domain` without overwriting
  blessed or active domains.
- [x] 2.4 Library v21 (`domain-extractor/v21`): 36 analyzed, **12 active
  domains** (7 blessed + auto `html5`, `bash`, `go`, `rust`, `ethics`),
  **8 auto candidates / 5 admitted / 3 quarantined** (`calculus`,
  `constitution`, `wgsl` all `duplicate_domain`); held-out **523/535** overall
  (admitted auto: html5 95/95, go 66/66, bash 33/33, rust 67/67, ethics
  140/150 at 9333 bps precision/recall; duplicates: calculus 88/88,
  constitution 5/5, wgsl 29/31); 26 contributions, 185 candidates, 14
  expectations, 18 plans, 2.3 MB domain model; shape model 280 KB / 67 shapes
  / 221 sections; `model verify` passes; library training ~16 s. OpenLogic
  (headings/proofs but no explicit claim blocks), Business Law, Blackstone,
  poetry, and dictionary sources stay refused/not structured; the legacy
  OpenLogic prose candidate remains `unanchored_theory`. Tests: doc_outline 3,
  domain_induct 16, host domain 14, schema 2, model 11, learn 6, CLI
  domain_learning 9, CLI train 10; clippy clean.

**Falsifier.** Heading/TOC text becomes a concept; a theorem/definition is
counted as a recipe; a prose book passes on heading count alone; or a duplicate
overwrites a blessed domain.

## 3. Code-region-aware language detection — `[x]`

**Requirement.** Detect JS/TS and similar declaration forms only inside
recognized code regions (fenced blocks, indented code, page-form code blocks,
or explicit declaration syntax with code punctuation), not raw keyword matches.
Use the shared outline so math notation (`function f(x)`) and embedded example
scripts do not misroute a book.

**Slices.**

- [x] 3.1 `DocumentOutline.code_regions` carries fenced and page-form code
  blocks (`CodeRegion`); `line_in_code_region`/`line_in_recipe` are shared by
  structural counts and page-language extraction.
- [x] 3.2 Added strict JS/TS `function`/`const`/`let`/`var` detection only
  inside code regions and outside recipe examples; functions become
  signatures, variables become component terms, while Rust/Go declarations
  use the same code-region guard.
- [x] 3.3 Fixtures cover Bun TypeScript code, HTML5 Cookbook JavaScript inside
  recipes (must stay markup), and Calculus `function f(x)` prose (must not be
  a declaration); outline code-region tests added.
- [x] 3.4 Library v22 (`domain-extractor/v22`): 36 analyzed, **13 active
  domains** (7 blessed + auto `html5`, `bash`, `go`, `rust`, `ethics`, `bun`),
  **9 auto candidates / 6 admitted / 3 quarantined** (calculus, constitution,
  wgsl all `duplicate_domain`); held-out **561/573** (admitted auto: bun 42/42,
  ethics 140/150 at 9333 bps, html5 95/95, go 68/68, rust 61/61, bash 33/33;
  duplicates calculus 88/88, constitution 5/5, wgsl 29/31); 26 contributions,
  2.3 MB domain model, `model verify` passes; HTML5 Cookbook stays markup and
  HTML5 Pocket Reference's lone JS example no longer becomes a language
  candidate.

**Falsifier.** A prose line, math expression, or HTML example becomes a
language declaration; an HTML/cookbook source flips to language; or Bun code is
accepted without code-region evidence.

## 4. Blessed duplicate `covered_by` resolution — `[x]`

**Requirement.** Convert compatible duplicate auto candidates (for example
`tour-of-wgsl` vs blessed `wgsl`) into scoped `covered_by` links/evidence
contributions. Preserve blessed gold text, allow evidence merging, and promote
a successor only through the normal stronger gate.

**Slices.**

- [x] 4.1 Reused the content-addressed `Contribution` ledger with an optional
  `evidence` candidate id; `covered_by` rows carry source, source hash,
  target domain id, candidate evidence id, and an evidence-unit locator.
- [x] 4.2 Verification checks evidence admission/source/hash, locator replay
  in evidence units, matching candidate, target existence, and name-family
  compatibility; tampered/dangling links fail. `active_contributions()` filters
  links whose target is retracted, preserving audit history.
- [x] 4.3 Duplicate auto candidates now become `covered_by` candidates and
  links (`covered_by_added`, no auto_quarantine increment); candidates remain
  in the model with `status: covered_by` and `cause: covered_by:<target>`.
- [x] 4.4 Fixture: a second WGSL candidate covers the existing WGSL domain
  without changing the target pack text; retraction/retraction-inheritance and
  tampered/dangling link checks pass.

**Falsifier.** A duplicate silently overwrites gold theory; a covered_by row
has no evidence/span; or retracting the target leaves a live dangling link.

## 5. Per-book reporting and progress — `[x]`

**Requirement.** Make every library run explain the denominator per book:
admitted, duplicate/covered_by, quarantined with cause, refused with cause, or
no structured surface. Stream progress without polluting `--json` stdout.

**Slices.**

- [x] 5.1 Manifest `DomainTrainedSource` rows now carry `status`
  (`admitted`/`covered_by`/`quarantined`/`refused`/`no_structured_surface`),
  candidate/promoted/quarantined/refused/covered_by counts,
  `quarantine_causes`, `refused_causes`, and held-out counters; the train
  report adds `covered_by_added` and `quarantined_causes`.
- [x] 5.2 `rheo model domains --json` now includes `sources`, `source_status`,
  `domain_sources`, `covered_by`, `conflicts`, and a `summary` denominator
  while keeping the existing domains/candidates/contributions/evidence fields.
- [x] 5.3 Progress events emit candidates, auto-accepted, covered_by, and
  auto-quarantined lines plus per-source `candidates/covered_by` counts;
  `--json` stdout remains clean.
- [x] 5.4 CLI tests assert candidate/source progress and the per-book
  admitted/covered_by partition and summary. Library v24
  (`domain-extractor/v24`): 36 analyzed, **13 active domains** (7 blessed +
  auto `html5`, `bash`, `go`, `rust`, `ethics`, `bun`), **9 auto candidates /
  6 admitted / 3 covered_by / 0 auto-quarantined**, held-out **561/573**,
  26 scoped plus 3 covered_by contributions (29 total), 186 candidates, 14
  expectations, 20 plans, 2.5 MB domain model, 280 KB / 67 shapes / 221
  sections shape model; `model verify` passes; library training ~17 s.
  Per-book library statuses: 6 admitted, 3 covered_by, 11 quarantined, 9
  refused; tests: doc_outline 4, domain_induct 18, host domain 14, schema 2,
  model 11, learn 6, CLI domain_learning 10, CLI train 10; clippy clean.

**Falsifier.** A source is invisible in the report; a quarantine cause is
dropped; or progress text corrupts JSON output.

## 6. Markup reference adapter and PDF head/title fix — `[x]`

**Requirement.** Support reference-style markup books (element/attribute
entries with examples) without recipes, and derive a stable title from PDF
front matter rather than a URL/bracket suffix. HTML5 Pocket Reference should
link as `covered_by` `html5` (or admit a reference domain only if distinct
and gated); cookbook recipe routing must not regress.

**Slices.**

- [x] 6.1 `derive_head` skips URL/edition/bracket artifacts and prefers
  meaningful front-matter tokens (`HTML5 Pocket Reference` head -> `html5`,
  not `a4`/`fifth`).
- [x] 6.2 Added `extract_markup_reference_book`: bare element headings whose
  next line begins `<tag` yield element concepts/units, attribute definition
  lines yield attribute concepts/relations/units, no source prose stored.
- [x] 6.3 Detection records `reference_entries`; markup support accepts
  recipes or >=6 reference entries, `AdmissionEvidence.references` counts them
  separately from recipes, and the normal replay/held-out/consistency gate
  applies. Compatible head `html5` links as `covered_by html5`.
- [x] 6.4 Library v25 (`domain-extractor/v25`): 36 analyzed, 13 active domains
  (7 blessed + auto html5/bash/go/rust/ethics/bun), 10 auto candidates /
  6 admitted / 4 covered_by (calculus, constitution, wgsl, HTML5 Pocket
  Reference -> html5) / 0 auto-quarantined; held-out 598/610; HTML5 reference
  evidence refs 174, recipes 0, replay 174/174, held-out 37/37 at 10000 bps;
  HTML5 Cookbook still routes markup recipes 95/95. 30 contributions total
  (26 scoped + 4 covered_by), 187 candidates, 14 expectations, 20 plans, 2.6 MB
  domain model, `model verify` passes.

**Falsifier.** A reference entry has no source line replay; a recipe cookbook
flips routing; a URL/bracket token becomes a domain head; or a reference
overwrites the active `html5` domain.

## 7. OpenLogic proof/definition claim reader — `[x]`

**Requirement.** Extract explicit inline definition/lemma/theorem statements
and proof supports from formal-logic prose when they have unambiguous cue
shape and replayable spans. OpenLogic must either produce a gated
`formal_logic` candidate or stay refused with a named cause; no invented
claims.

**Slices.**

- [x] 7.1 Extended `doc_outline` with named theorem/lemma/proposition/
  corollary/definition/axiom lines (`Soundness Theorem. ...`) while rejecting
  prose references and TOC/page furniture; `Proof.` supports parse separately.
- [x] 7.2 Typed claims/proofs emit replayable spans; theory-block fallback to
  schema template kinds uses only kinds present in the training map. OpenLogic
  now produces 5 claims + proof supports, replay 199/199, held-out 52/57
  (9122 bps), and links as `covered_by formal_logic` rather than a new
  near-duplicate.
- [x] 7.3 Added inline-claim outline fixture; prose-only/non-claim books remain
  refused or no-structured-surface. No invented claims.

**Falsifier.** A metalinguistic mention becomes a claim; proof support counts as
a claim; a prose sentence passes on cue words alone; or OpenLogic fails replay.

## 8. Real theory laws from explicit blocks — `[x]`

**Requirement.** Turn explicit theory blocks into canonical `DomainLaw` rows
or typed relations when a deterministic template is provable. Do not invent
formulas from prose; generic `uses_component` remains the fallback only when
no explicit template applies.

**Slices.**

- [x] 8.1 Added the deterministic explicit-claim template: claim blocks emit
  `asserts(head, claim)` relations with source spans and an `asserted_claim`
  law (`asserted_claim(?x, ?y) :- asserts(?x, ?y).`); ambiguous prose does not
  synthesize laws.
- [x] 8.2 Theory packs carry the anchored `uses_component` fallback plus
  `asserted_claim`; pack derivation and verification tests pass
  (`pack.derives("asserted_claim", ...)`).
- [x] 8.3 Theory fixture verifies two rules and derivation; library v26
  evidence rules count is 2 for admitted/covered theory books. Richer
  implication/equivalence templates remain future work.

**Falsifier.** A law is synthesized from prose without an exact template/span;
an ambiguous sentence becomes a universal law; or a generic fallback is
misreported as a learned law.

## 9. Cross-domain contribution extensions — `[x]`

**Requirement.** Extend the contribution ledger beyond `invokes_command` and
`covered_by` with source-attested `uses_term`, `example_instance`, and
`implements_contract` rows. Contributions stay scoped, replayable, verified
against target role/kind, and never enter target packs as axioms.

**Slices.**

- [x] 9.1 Page-language code blocks emit `uses_term` for shell option flags
  and recipe blocks emit `example_instance` for element tags; pending
  contributions resolve only a unique active target domain, excluding the
  same source, and reject ambiguous targets.
- [x] 9.2 Function signatures emit `implements_contract` with signature scope
  and function kind; target schema/kind checks apply.
- [x] 9.3 Fixtures verify `uses_term`, `example_instance`, and
  `implements_contract` links, target pack non-pollution, and retraction
  inheritance. Library v26 has 58 contributions (26 `invokes_command`, 27
  `uses_term`, 5 `covered_by`); cross-domain example/signature links are
  emitted only when a unique target exists.

**Falsifier.** An example becomes a universal fact/rule; a contribution has no
span replay/target-kind check; or a contribution retracts nothing when its
target/origin retracts.

## 10. Report hygiene for prose-only sources — `[x]`

**Requirement.** Distinguish legacy prose-candidate quarantine (`no_laws`) from
a source with no structured surface so the per-book denominator is accurate.

**Slices.**

- [x] 10.1 Training tracks whether a structured extraction occurred; sources
  without one report `no_structured_surface` while legacy quarantined/refused
  counts and causes remain persisted.
- [x] 10.2 CLI tests assert the three-way partition (admitted, covered_by,
  no_structured_surface) and the manifest/JSON summary; JSON stdout stays
  clean. Library v26 per-book: 6 admitted, 5 covered_by, 18
  no_structured_surface; final library v26 (`domain-extractor/v26`): 36
  analyzed, 13 active domains, 11 auto candidates / 6 admitted / 5 covered_by /
  0 auto-quarantined, held-out 650/667, 58 contributions (53 added + 5
  covered_by), 188 candidates, 14 expectations, 20 plans, 2.8 MB domain model,
  `model verify` passes, training ~19 s; tests: doc_outline 4, domain_induct
  20, host domain 14, schema 2, model 11, learn 6, CLI domain_learning 10,
  CLI train 10; clippy clean.

**Falsifier.** A novel/poetry source is reported as a failed structured domain;
a refusal cause is lost; or a structured candidate is mislabelled prose-only.

## 11. Shared form and domain exploration in training — `[x]`

**Requirement.** Make the form/shape learner and the domain learner share
exploration in one training pipeline: the shape model's text-free section/form
hints guide structured domain induction, and domain evidence records the form
hints it consumed. Keep the shape model domain-neutral and keep all domain
gates unchanged.

**Slices.**

- [x] 11.1 Added `ingest_book_with_proposals_and_shape`; domain training
  selects shape-model sections matching the source key and content hash and
  passes them into structured induction (empty hints elsewhere, so standalone
  domain training is unchanged).
- [x] 11.2 Schema projections record `shape_forms` counts from matching shape
  sections; theory extraction scans shape-marked conditional/rule/law spans not
  already covered by a theory block, emitting text-free claim units with exact
  line spans and `asserts` relations.
- [x] 11.3 Shared training validation stays intact: only explicit claims and
  existing gates admit; shape hints never admit alone or enter target packs.
  Library v27 (`domain-extractor/v27`): 36 analyzed, 13 active domains, 11 auto
  candidates / 6 admitted / 5 covered_by / 0 auto-quarantined, held-out
  677/694, 58 contributions, 188 candidates, 14 expectations, 20 plans, 2.8 MB
  domain model; OpenLogic claims 5 -> 55 with shape_forms 69, held-out
  72/77 (precision 10000, recall 9350 bps); Calculus claims 161 -> 178 with
  shape_forms 262, held-out 95/95 at 10000 bps; `model verify` passes;
  training ~18 s.

**Falsifier.** Shape hints admit a domain without explicit claims/gates; form
evidence stores source prose; shape sections bypass the shared cache/source
hash match; or form guidance changes a target pack.

## 12. Two-way form/domain evidence flow — `[x]`

**Requirement.** Let domain-discovered generic document forms flow back into
the domain-neutral shape model without leaking domain names, kinds, concepts,
or laws. Shape updates remain append-only and replayable.

**Slices.**

- [x] 12.1 `model::absorb_domain_forms` maps admitted evidence unit kinds to
  generic forms (`definition`, `theorem`, `lemma`, `proposition`, `corollary`,
  `axiom`, `rule`, `conditional`, `equation`, `proof`, `claim`, `reference`,
  `component`, `command`) and upserts form shapes with generic slots,
  `{"form": ...}` patterns, and source/hash/line provenance.
- [x] 12.2 Shape model updates normalize, advance `parent_id`/`model_id`,
  update the shape manifest, remain idempotent, and pass `model verify`. Domain
  training (both `train library` and `train domains`) calls absorption after
  saving the domain model; shape reports refresh model_id and record
  `domain_forms_absorbed`.
- [x] 12.3 Fixture proves definition/proof/reference units flow back, no
  domain names/kinds/laws enter the shape model, and a second absorption is a
  no-op. Library local models: shape model 67 -> 79 shapes (17 generic schemes,
  221 sections, 290 KB); domain model remains 13 active domains / 11 auto
  candidates / 6 admitted / 5 covered_by / 2.8 MB; `model verify` passes.

**Falsifier.** Domain names, kinds, concepts, or laws appear in the shape
model; absorption drops or rewrites existing shapes; a second run changes the
model; or the shape manifest/model id diverges.

## 13. Form-learning robustness and useful patterns — `[x]`

**Requirement.** Make shape learning more robust and useful: one declarative
scheme/slot/cue table, witnessed surface bindings, support-oriented reporting,
held-out admission/ranking, cross-scheme generalization/relations, and direct
use by retrieval/domain exploration.

**Slices.**

- [x] 13.1 Declarative shape schema table (`shape_schema.rs`) owns canonical
  schemes, typed slots, and short surface cues; prose/domain/line-form
  extractors read the same table. `shape-extractor/v6`.
- [x] 13.2 Surface bindings are populated from schema cues with hash
  provenance (e.g., conditional `then`, rule `:-`, equation `=`), and domain
  absorption uses the same slot table.
- [x] 13.3 `ShapeModel::support_by_scheme` reports shapes, provenance
  witnesses, distinct sources, surface bindings, and section forms; `rheo
  model stats` exports it in JSON and text. Fixture verifies schema slots,
  cues, bindings, and support. Local library retrain: 82 shapes, 1347 surface
  bindings, 238 sections, 502 KB; domain model 13 active domains; `model
  verify` passes.
- [x] 13.4 Added support ranking gate: `ShapeSupport` (`Supported` >=2 distinct
  sources vs `SingleSource`), `shape_sources`, `ranked_shapes`, and
  supported/single-source counts in `support_by_scheme`; `model show` orders
  supported shapes first and tags rank, while `model stats` reports the split.
  Fixtures cover manual ranking and cross-source conditional merge vs
  single-source rule; all shapes remain witnessed.
- [x] 13.5 Added `generalize_family_shapes` using the shared LGG law for
  claim/argument/definition/contrast/example/query/conditional/rule/law/
  equation shapes; generalized shapes keep parent provenance and emit
  witnessed `generalizes` (child -> parent) and `specializes` (parent -> child)
  edges. Local library model: 82 -> 115 shapes, 247 relations (115
  `binds_surface`, 66 `generalizes`, 66 `specializes`), 652 KB; contradictions
  remain refusal receipts (`counterexample:`) rather than invented edges.
- [x] 13.6 Added `form::shape_cues`/`shape_cue_attested` (supported shape
  surface cues only, support-ranked) and rank domain shape-section hints by
  form density; recorded the shape-hints-on/off ablation in
  `shape_section_forms_guide_theory_claim_extraction` and library v27 gains
  (OpenLogic 5 -> 55 claims / held-out 72/77; Calculus 161 -> 178 claims /
  held-out 95/95). Model verify and schema cue fixture pass.

**Falsifier.** Prose/code/domain emit different slot names for one scheme; a
surface binding exists without a shape/source hash; a single noisy mention is
reported as high support; or a shape relation/cue has no witness.

## Guardrails

- `models/shape-model.rheom` and `models/domain-model.rheom` stay out of git
  (`/models/`, `*.rheom`). No source prose or verbatim definitions in models.
- One representation: reuse `Spec`/`Effect`/`Body`/proof/relation laws; no
  second inference engine, no embedding/LLM in the answer path.
- Observed never upgrades; learned shapes/domains are `Inferred`; unknown
  abstains; every answer carries span/source support.
- Auto-discovered examples stay witnesses; only explicitly normative source
  statements become rules. License is provenance only.
