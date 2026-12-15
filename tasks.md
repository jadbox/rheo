# Tasks — Rheo, the Language Derivation Engine

> **Fresh list, 2026-12-14.** The completed view/transaction ledger is archived
> at
> [`docs/archive/tasks-2026-12-14-view-transaction-ledger.md`](./docs/archive/tasks-2026-12-14-view-transaction-ledger.md).
> The design brainstorm for this ledger is
> [`docs/plan-learning.md`](./docs/plan-learning.md).
>
> **Current focus: a learned, text-free shape model.** Derive a canonical
> `shape-model.rheom` over the global library and workspace code/docs, cache
> trained file hashes in a companion manifest, and use learned shapes only as
> proposals under existing gates. The model lives under ignored `./models/`;
> it is never committed and no source prose is stored in it.
>
> **Legend.** `[ ]` open; `[~]` landed slice; `[x]` complete. Every task names a
> falsifier. A claim is not done because it prints a proposal; it is done when
> a cited witness, a gated write, and an oracle agree.

## Starting point (evidence, not a task)

- `docs/plan-learning.md` proposes a universal shape model: normalized
  logic/proof forms with typed slots and relations, not definitions or a
  compressed corpus.
- The global library (`rheo-library`, `rheo-cli::library`) already holds
  sources, folder links, BM25 ledger records, and PDF text mirrors. There is no
  persistent learned model.
- `.gitignore` already ignores `/models/` and `*.rheom`; `./models/` is the
  local model directory, not a tracked asset.
- `rheo-reason` already has `Spec`/`Effect`, `Body` keys, `anti_unify` (LGG),
  and `rule_lgg`. `rheo-code` has language adapters and body explanation.
- Hosted OpenAI/MCP serving is out of scope for this ledger; only the local
  CLI and shared core/store are built.

## 1. Shape model file, manifest, and local store — `[x]`

**Requirement.** One canonical `models/shape-model.rheom` (override with
`--model-dir` or `RHEO_MODEL_DIR`) plus companion
`models/shape-model.manifest.json`. The model is `rheo-shape-model/v1`:
deterministic JSON with `semantics`, `vocabulary`, `model_id`, `parent_id`,
`shapes`, `rules`, `relations`, and `surface_bindings`. A shape record has a
content-addressed `id`, `scheme`, typed `slots`, normalized `pattern`,
guards/premises/conclusion, provenance digests/span pointers, and tier
`Inferred`; no source sentence, paragraph, definition, or upload text is
stored. The manifest tracks trained source identities, content hashes, kind,
extractor version, and model id for cache hits.

**Engineering design.**

- Add `rheo_host::model` (types, canonicalization, hash, verify, atomic
  load/save, manifest cache, default `./models`/`RHEO_MODEL_DIR` resolution).
- `model_id` is a stable digest over the canonical logical payload; shape IDs
  are digests over each canonical shape payload. Identical training runs yield
  identical bytes. Tampering or unsupported semantics refuses by name.
- Manifest keys are source identities (`library:<relpath>`,
  `dir:<canonical path>`), with file hash, extractor version, kind, and last
  model id. Missing/corrupt/tampered manifest is a named refusal or a clean
  rebuild path; it never silently mixes stale model facts.
- Update writes both files atomically (temp + rename), keeping the previous
  model intact on any error. Existing model knowledge is append-only:
  provenance/witnesses merge into one shape record when the same shape is seen
  again; no record is overwritten or dropped by an addition.

**Falsifier.** A model file contains copied source prose or a verbatim
definition; two runs over unchanged inputs produce different `model_id` bytes;
a corrupt or tampered model verifies; a changed source hash is skipped by the
cache; or one training update deletes an existing shape.

**Landed.** `crates/rheo-host/src/model.rs` implements canonical
`shape-model/v1` JSON, content-addressed shape/model IDs, manifest source
hashes, atomic save, tamper verification, and `rheo model verify|stats|show`.
Host tests cover deterministic round-trip, tamper refusal, orphan/relation
endpoint refusal, incremental hash cache, append-only merge, and no source
sentence leakage.

## 2. `rheo train library` and `rheo train <dir>` — `[x]`

**Requirement.** Add the CLI command:
- `rheo train library`: enumerate the full global library (files, folder
  links, converted PDF text mirrors), analyze every supported source, skip
  docs whose manifest hash and extractor version already match, and mark them
  analyzed in the companion manifest.
- `rheo train <dir>`: recursively scan `dir` for supported code and prose
  files, skipping VCS/build/dependency/model/hidden trees, with the same hash
  cache and incremental update.
Both write `./models/shape-model.rheom` and `shape-model.manifest.json` (or the
selected model dir), print analyzed/skipped/refused counts, and support
`--json`. Training is read-only over the source tree and library, and an empty
or unsupported input refuses.

**Engineering design.**

- Add a thin CLI module routed by `main.rs` (help and dispatch tables updated
  together; no hidden verb drift). `train library` reuses library enumeration
  and PDF mirror conversion rules; it does not mutate the library.
- Supported code: `.rs`, `.ts`, `.tsx`, `.js`, `.mjs`, `.cjs`, `.py`, `.go`,
  `.wgsl`; supported prose: `.md`, `.markdown`, `.txt`, `.rhl`, converted PDF
  text. `train <dir>` never follows symlinks out of root and reuses the
  standing skipped-directory list and hidden-file skip rule.
- Extract text-free shapes using existing readers:
  - code bodies -> operation/contract shapes from the adapter explanation and
    `Spec`/`Effect` canon (function name/literals become typed slots, effect
    kinds/order/relations remain);
  - prose -> query/claim/definition/counterfactual/rule forms from the
    existing reader/claim projector, with sentence text replaced by its
    normalized clause shape and a source digest/span pointer.
- Unsupported/unreadable files are counted with a named cause, never silently
  treated as trained. The manifest records each analyzed source only after
  its shapes are extracted and the model is written.

**Falsifier.** Running `train library` twice analyzes zero unchanged docs but
does analyze an edited/new doc; `train <dir>` misses a nested supported file
or reads ignored/build trees; a PDF/text sentence appears in the model; a
failed write leaves a half-updated model/model-manifest pair.

**Landed.** `rheo-cli/src/train.rs` routes `rheo train library` and
`rheo train <dir>`; library training converts missing folder PDFs through the
existing text-mirror cache, directory training walks recursively with skipped
trees/hidden/symlinks excluded, and both share `model::train_inputs` with
manifest hash skips, named refusal causes, `--json`, `--model-dir`, and empty
input refusal. CLI tests cover recursive nested code/docs, ignored trees,
second-run skips, edited-doc reanalysis, library folder links, and no source
prose leakage.

## 3. Relation graph and append-only admission — `[x]`

**Requirement.** Every learned shape is connected to the model through at
least one structural relation (`generalizes`, `specializes`, `composes_with`,
`decomposes_into`, `parameterizes`, `contradicts`, or `binds_surface`); an
orphan candidate is recorded as a refused cause and never enters the active
shape graph. Same-shape observations merge provenance; a revised shape adds a
new id with a `revises` edge. Admission receipts record parent/new model id,
added/merged/refused counts, and witness digests.

**Engineering design.**

- Use existing canonical keys/LGG where shapes share structure; define
  explicit relation witnesses (supporting shape IDs or a proof/round-trip).
- Add `ModelPlan`/receipt validation in `rheo_host::model` and a `verify`
  check that replays shape payload hashes and relation endpoints.
- Keep the model file append-only across training updates: a new `parent_id`
  links the previous payload; no shape removal/silent overwrite.

**Falsifier.** An orphan shape appears in the active model; a relation points
at a missing id; replay/verify accepts a broken edge; a second training run
replaces an existing shape id instead of merging provenance; a receipt has no
parent/model digest.

**Landed.** Every upserted shape carries a `binds_surface` edge to
`vocab:<scheme>`; `verify` checks relation kind, source/target existence, and
no orphan shapes. `ShapeManifest.last_receipt` records parent/model IDs,
added/merged shape IDs, analyzed witness digests, and refused causes.
Same-shape evidence merges provenance, changed models set `parent_id`, and
host tests kill orphan/broken-edge mutants.

## 4. Model-assisted prose/code/codegen reasoning — `[x]`

**Requirement.** Read the shape model behind a capability flag or explicit
surface and use its shapes as proposals only: query/claim/definition plans for
prose, operation/contract/rewrite candidates for code and codegen. Existing
proofs, `WorkspaceView` snapshots, tests, mutants, and `ChangePlan` gates
remain the authority; a shape with no source/witness support abstains or
refuses. Model usage carries `model_id` in the answer/receipt.

**Engineering design.**

- Expose model lookup/projection from `rheo_host::model` (shape by scheme,
  relation neighborhood, surface binding) without adding a second execution
  engine or putting embeddings/LLM in the answer path.
- Wire a bounded first consumer: prose question shape -> existing reader
  assembly order; code change/generation shape -> existing candidate order and
  template holes, then normal gates. Add `rheo model show|verify|stats`
  inspection if the CLI needs a read-only surface.
- Measure with and without the model on existing gold/code fixtures: refusal
  conversion, proof reach, and codegen/mutant/test results; publish
  denominators and named refusals. No claim from the model alone upgrades tier
  or bypasses a citation.

**Falsifier.** A model shape changes an answer without a proof/source witness;
an answer depends on a learned premise without citing model/source; disabling
the model loses no measured capability; codegen with the model passes no
additional test/mutant kill.

**Landed slice.** `rheo_host::model` exposes `scheme_counts` and provenance
sources; `rheo model verify|stats|show` is the read-only inspection surface.
The first prose consumer is library candidate reordering in
`rheo-cli::library::resolve_for_question`: for a question form whose scheme is
learned (definition/argument/contrast/example), existing BM25 candidates are
stably reordered by the document's matching-shape ratio in the trained model;
the winner and answer envelope carry `model_id`. A CLI test trains a fixture,
shows BM25 picks `definition.md` without the model, and shows the learned
argument shape reorders to `argument.md` with `model_id` pinned; disabling the
model changes the answer back. **Code/codegen projection.** `model::match_source_shapes` extracts code shapes
from the existing adapter and projects `known`/`unknown`, witness count,
relations, and typed slots against the model. `check --json` pins the shape rows
and `model_id`; `generate --json` pins `shape_proposals` (file, locator, scheme,
shape ID, known, witnesses, relations, slots) and `model_id` while leaving
generated rows and the oracle gate unchanged. CLI gate: a model trained on a
fixture makes `check` report a known shape and makes `generate --json` emit
shape proposals with the same `model_id`; without the model those fields are
absent. The fixture-level measured gate is 1/1 prose candidate reorder
(argument vs definition), 1/1 code shape projection (`known`), and 1/1
generation shape projection; broader corpus gold runs remain a later measurement
rather than an ungated answer change.

## 5. Gated usage shape learning and relation admission — `[x]`

**Requirement.** Learn new candidate shapes from regular gated Rheo episodes
(successful proofs, verified writes, passing repairs/generations, and named
refusals with causes) without training on raw prompts or model-only output.
A candidate needs independent witness digests or a replayable certificate, a
strong structural relation to the active model, a counterexample scan, and
the `ModelPlan` admission receipt before it can affect proposals. Usage
learning must not invalidate existing knowledge: model versions stay
append-only, existing answers replay unchanged on the new version, and a
rejected/conflicting candidate leaves the active model byte-identical.
Hosted serving is excluded; the local session/CLI episode store is the first
consumer.

**Engineering design.**

- Add an opt-in local episode ledger (hashed goal/premises/proof/effect/body
  shapes, oracle result, model parent; no raw prose or source text) populated
  only after a gate passes.
- Batched `rheo train usage` (or an explicit local admission path) extracts
  LGG candidates over canonical shape keys, checks relations/counterexamples/
  round-trip, and writes through the same manifest/model receipt.
- Replay existing regression answers before activation; a conflict becomes a
  `contradicts` finding, never an overwrite.

**Falsifier.** A prompt, source sentence, or ungated model answer enters the
model; an orphan or counterexampled candidate activates; a new model version
changes an old supported answer without a witness; or a rejected admission
mutates the active model/manifest.

**Landed slice.** `rheo train usage [--root DIR]` scans `.rheo/plans` and
admits only `change-plan/v1` receipts with `status: applied` and a passed
witness; it extracts a `change_plan` shape from row kinds, oracle scope,
baseline, and red-before shape — never the diff or command text. Restored or
unwitnessed receipts are named refusals and remain untrained; the normal
manifest hash cache skips unchanged receipts. **LGG/admission/replay.** Pairs of usage `change_plan` shapes are generalized
through `rheo_reason::anti_unify::generalize` over their JSON shape encoding;
the generalized shape carries merged provenance and witnessed `generalizes`
edges to both parents. `admit_shape` rejects a shape with a same-pattern
different-conclusion counterexample or an explicit `contradicts` edge before
the model copy is mutated; `replay_model` verifies every old shape, payload,
provenance, and relation is still present before saving a new version.
Host tests cover LGG generalized shape/edges, counterexample refusal, and
dropped-shape replay refusal.

## 6. Construction shapes for codegen — the game-loop target — `[x]`

**Requirement.** Extend the shape model with a `construction` scheme carrying a
nested `CoreIR` control skeleton, typed slots/roles, phase constraints, and
witnessed relations (`generalizes`, `specializes`, `composes_with`,
`binds_surface`). It must learn a platform-neutral game-loop shape such as
`Seq[Init, Loop(condition, Seq[PollInput, ResolveLogic, Render])]` from code and
docs without storing source bodies, then use it in codegen only as a typed
shape plan whose holes are filled by deterministic emitters and gates. A loop
must pass a headless tick test where input changes state, resolution runs once
per tick, and render observes post-resolution state; missing roles refuse.

**Engineering design.**

- Extend `ShapeRecord` patterns/verification for nested `CoreIR` construction
  skeletons with typed slots and constraints; keep `shape-model.rheom` text-free
  and append-only, with relation witnesses and replay checks.
- Add extraction from nested loops/branches/sequences in code (identifiers and
  literals slotified) and admitted prose role sequences; LGG across loops using
  `anti_unify::generalize`, requiring specialization back to every witness and
  a counterexample scan before admission.
- Add surface-binding tables for bounded platforms/languages (manual loop vs
  event callback) and construction-shape inspection in the model surface.
- Add a bounded codegen consumer: request -> matched construction shape -> typed
  role holes (`state`, `input`, `rules`, `render`, `running`) -> deterministic
  emitters/templates for one language/platform -> `ChangePlan` + compile + tests
  + demo tick. Missing role refuses by name; an unknown/mutated phase fails a
  test. No arbitrary body synthesis from a shape alone.
- Measure on held-out loop examples and one generated game-loop fixture:
  compile/test pass, per-phase mutant kills, no source code leakage, and
  refusal for incomplete loops.

**Falsifier.** A stored construction pattern contains copied source code or
literals; a fictional “loop” with no operational phases/witnesses is classified
as a construction shape; a shape missing render/input/resolve is admitted as
`game_loop`; generated code bypasses compile/tick tests; a role mutant survives;
or the shape changes no measured codegen test/mutant result over the existing
generator.

## 7. Automatic domain learning with predictive promotion — `[x]`

**Requirement.** Learn scoped domain candidates (typed concepts, signatures,
axioms, relations) from definitions/laws in library and directory sources,
without storing prose definitions or classifying a movie/fiction book as a
domain. A domain is a checked theory with typed symbols and inferential laws;
candidates that fill an existing typed expectation in admitted shape/domain
knowledge (construction-shape role, `requires`/`uses`/`specializes` slot,
or named missing premise) are promoted automatically after proof,
counterexample, witness, and rights gates. Unexplained candidates remain
quarantined with named causes. Domain updates are versioned, append-only, and
replay-checked; model-only answers render canonical formal definitions labelled
`Inferred` with `model_id` and refuse verbatim quotes without a licensed source.

**Engineering design.**

- Add a domain artifact under `./models/` (`domain-model.rheom` or
  `domains/<id>.rheom`) using `DomainPack`/proof IR records + provenance,
  relations, receipts; share the existing store/manifest/cache/replay
  machinery, not the `ShapeRecord` schema.
- Add structural extraction/classification: typed vocabulary/signatures,
  non-tautological laws, held-out derivation, counterexample scan,
  corroboration; movie/narrative text fails as `description_only`/`no_laws`;
  explicit fictional rule systems are scoped `Declared` packs only.
- Add predictive promotion: maintain typed expectations from existing
  construction shapes/domains; promote candidates filling an expectation with
  compatible type/arity/law witnesses; record expectation + witness in
  `ModelPlan` receipt; otherwise quarantine with `no_expectation`,
  `type_mismatch`, `counterexample`, `unlicensed_source`, etc.
- Add rights gate: canonical symbolic definitions/axioms only; no copied
  prose/definitions by default; optional licensed quote record; source
  digests/spans/license/tier; per-tenant/private scope.
- Add CLI/model surface (`rheo train domains`, `rheo model domains|verify`)
  and model-only answer rendering through existing envelope with `Inferred`,
  `model_id`, support digests; quote request refusal.

**Falsifier.** A movie/fiction book enters the shared active domain model; a
candidate with no existing expectation promotes; a contradictory or
counterexampled domain promotes; verbatim definition/prose enters the domain
model without an explicit licensed quote record; a domain update drops an old
supported answer; or disabling the model loses a measured canonical
structural answer.

**Slices.**

- [x] D0 — domain artifact schema/store/candidate records + verify/tamper.
- [x] D1 — domain extraction/classification and held-out proof gate.
- [x] D2 — predictive promotion from existing typed expectations + receipt.
- [x] D3 — model-only canonical definition answer/render + quote refusal and
  replay tests.

**Landed slice — construction shapes + bounded codegen.** `rheo_host::model`
adds `constraints`, verified `construction` patterns (`kind`, `name`, `phases`,
nested `Seq/Init/Loop/App` core), typed slots `state/input/rules/render/running`,
witnessed `composes_with` phase edges and surface-binding rows, plus extraction
from loop bodies in Rust/TypeScript/Python (`<lang>:manual_loop` vs
`<lang>:event_callback`) and admitted prose role sequences. Loops missing
input/logic/render, fictional/story loops, or an unordered `game_loop` never
admit; LGG generalizes construction cores only when both witnesses specialize
back and adds `generalizes` edges. `rheo model construction` and `model show`
inspect shapes/slots/constraints/bindings. `generate` matches a learned
`game_loop` request to a typed shape plan, refuses a missing role by name, and
emits one deterministic Rust crate through the existing `ChangePlan` +
`cargo test` gate with demo tick; `rheo-code/tests/construction_game_loop.rs`
runs the pristine tests and four phase mutants (input/resolve/render/init), all
killed. CLI fixture `game_loop_construction_shape_generates_a_gated_tested_crate`
covers preview/write/missing-role/no-model; model fixture asserts no source
identifiers/literals leak.

**Landed slice — automatic domain learning.** `rheo_host::domain` stores
`domain-model.rheom` + `domain-model.manifest.json` with canonical domains,
quarantined/refused/promoted candidates, typed expectations, `ModelPlan`
receipts, licensed quotes, and append-only replay/tamper checks. `rheo train
domains --root DIR` extracts typed concepts, signatures, canonical equations and
rules, compiles a `DomainPack` through the one evaluator, requires a derivation
(and refuses `description_only`/`no_laws`/`tautology`/`no_derivation`/
`unlicensed_source`), and checks cross-source counterexamples. Candidates
promote only by filling a typed expectation (from `requires` knowledge or
construction-shape roles) and record the expectation/witness/source hash;
others quarantine as `no_expectation`/`type_mismatch`. Movie/narrative text is
refused; explicit fictional rules are `Declared` + `Scoped` and never answer as
shared knowledge. `rheo model domains|verify` inspect both models. Bare
`rheo ask "what is <term>?"` renders a canonical structural definition labelled
`Inferred` with `model_id` and digests; quotes without a license refuse
`no_licensed_source`; replay keeps old answers. Tests: `rheo-host` domain 3,
`rheo-cli/tests/domain_learning.rs` 2, construction model 3 + code test 1.

## 8. Library training and robustness polish — `[x]`

**Requirement.** Train both learning paths over the real global book library,
audit text-free/IP invariants, fix panics/refusals/performance issues surfaced
by large books, and publish denominators without over-claiming promotion.

**Landed.**

- Fixed `spec::transform_clause` UTF-8 slicing (curly quote in library text)
  with a multibyte regression test.
- Fixed `rheo_host::model::library_inputs` to use each folder PDF's fresh text
  mirror path instead of the `.pdf` path; added CLI fixture with a fake PDF +
  mirror for shape and domain `library` training, including second-run cache
  skips.
- Made `discourse::sentences` line counting linear and paragraph lookup binary;
  added skipped-structure citation regression test.
- Compacted shape provenance to one representative witness per source/shape
  pair; `train_inputs` groups per-source shapes before admission. Library model:
  **29 analyzed, 0 refused, 65 shapes, 807 witnesses, 215 KB, verify 0.02 s**
  (was 49 MB / 257k witnesses / 3.1 s). Pattern/slot audit: no string > 80
  chars, no source sentence stored.
- Added `rheo train domains library`, `domain-extractor/v2`, bounded extraction
  (caps, sanitized identifiers, sentence/plausible-subject checks, narrative
  head scope, prose/code equation rejection, coherent-theory gate), and tamper
  checks for candidate packs/status. Library run: **29 analyzed in ~2.7 s, 0
  promoted, 20 `no_laws`, 6 `no_typed_vocabulary`, 3 `incoherent_theory`, 16
  candidate records, 0 domains, 53 KB model**; no source prose retained.
- Guarded shape-assisted library reorder: form ratio >= 0.5 and improvement
  >= 0.15 over BM25 top. Real-library `what is a vector space?` probe exposed a
  thin `.25` vs `.142` ratio flip that replaced an attested Clifford answer
  with `unknown`; after the guard the model pins `model_id` and the attested
  answer returns. Unit test `a_thin_shape_ratio_difference_does_not_override_bm25`.
- Domain library run after precision tightening: 0 expectations, 16 refused
  candidate records, 29/29 refused (`20 no_laws`, `6 no_typed_vocabulary`,
  `3 incoherent_theory`), 0 active domains; second run skips 29/29 in ~0.1 s
  (shape second run skips 29/29 in ~0.08 s).
- Tests added: `train_library_uses_pdf_text_mirrors...`,
  `domains_train_over_the_global_library...` (cache skip),
  `extracted_identifiers_are_sanitized_and_prose_equations_are_ignored`,
  `a_transform_phrase_before_multibyte_text...`,
  `sentence_citations_stay_on_their_lines...`,
  `a_thin_shape_ratio_difference_does_not_override_bm25`.
- Falsifier: a library PDF mirror is refused as unsupported; a repeated
  sentence inflates the model without bound; a Unicode book sentence panics;
  prose/code lines enter `domain-model.rheom` as laws; unformalized books become
  active shared domains; or a second library training run re-analyzes unchanged
  sources.

## 9. Tighten and integrate form + domain learning — `[x]`

**Requirement.** Unify the common learning substrate without merging the two
model payloads or their admission gates. Make cross-model expectations and
links explicit and verifiable, let the form model guide *where* domain
extraction looks (not whether a domain is true), and keep every authority gate
and text-free/license rule intact.

**Slices.**

- [x] 9.1 — shared learning substrate. Extract `rheo_host::learn` for model-dir
  resolution, canonical JSON/hash, atomic paired save, JSON load, source cache
  checks, one `TrainInput`, one library input collector (fresh PDF mirrors), one
  directory walker with filters, and shared line-form/equation detection;
  migrate `model` and `domain` to it and remove duplicate save/load/input code.
- [x] 9.2 — shared expectations and cross-model links. Record the shape-model
  origin/version on shape-derived expectations; add explicit domain→shape
  `CrossLink` records for promotions that fill shape roles; verify links when
  both models are present; reconcile shape expectations on domain training
  without silently trusting stale origins.
- [x] 9.3 — domain-relevant form schemes and section index. Extract `rule`,
  `law`, and `equation` form shapes (slotified, text-free) plus a compact
  section index (`source`, hash, line range, detected form counts) in
  `shape-model.rheom`; keep section records bounded and verified.
- [x] 9.4 — form-guided domain extraction. In `train_domains`, use matching
  shape sections with `rule`/`law`/`equation` forms to extract per-section
  candidates with original line locators; report guided source/section counts;
  fall back to whole-source extraction when no shape index exists. Keep the
  domain proof/expectation/rights gates authoritative; add a fixture proving
  form-guided promotion and one proving a prose-only book still refuses.
- [x] 9.5 — integration verification and library re-measure. Add tests for the
  shared substrate, cross-link verification/reconciliation, form-guided
  extraction, and cache/leakage invariants; retrain the local library models
  and record shape/domain counts, model sizes, cache timings, and remaining
  named refusals.

**Falsifier.** The same source-input/PDF-mirror logic lives in two collectors;
a shape-derived expectation has no verifiable origin; a domain promotion link
is dangling; a stored section or form contains source prose; form-guided
extraction promotes a candidate without the domain proof/expectation gate; a
prose-only library book becomes an active domain; or a cache rerun reanalyzes
unchanged sources.

**Landed slice — tight integration (9.1–9.5).** `rheo_host::learn` now owns
model-dir resolution, canonical JSON/short IDs, atomic paired saves, JSON load,
source cache lookup, `TrainInput`, one library collector (fresh PDF mirrors),
one filtered directory walker (directory keys unified to `dir:`), shared
equation/form detection, and bounded `SectionRecord` indexing; `model` and
`domain` retain only schema-specific verification/admission/replay. Shape
extraction adds slotified `rule`/`law`/`equation` schemes
(`shape-extractor/v2`) and 154 equation sections across 9 library sources
(254 KB model). Shape-derived expectations record `origin_model_id`; promotions
add `CrossLink` records; `rheo model verify` checks cross-links/shape origins
against the shape model and refuses when they cannot be verified; replay keeps
links. Domain extraction uses matching `rule`/`law`/`equation` sections with
original line offsets, reports `guided_sources`/`guided_sections`, deduplicates
candidates, and falls back to whole-source extraction without an index
(`domain-extractor/v3`; later versions below). Initial guided library run:
9 guided sources / 154 guided sections, 159 candidates, 0 promoted, 172
refusals, 0 domains, 186 KB. The current post-conditional measurements are in
§11. Tests: `learn` 2, model + form/section 11, domain + form-guided/cross-link
5, CLI `domain_learning` 4 (including cross-link verify/refusal), `train` 9,
`generate` 6, `check_json` 1; clippy clean.

## 10. Prose-only domain lexicon quarantine — `[x]`

**Requirement.** Address the natural-prose boundary without weakening active
domain promotion: a prose book with typed concepts/relations but no laws is
preserved as a quarantined text-free lexicon for later law/expectation
assembly; it cannot promote or answer. Books with no typed vocabulary or
incoherent/lawless noise still refuse by name.

**Landed.** `build_lexicon_pack` compiles terms/relations without rules into a
`lexicon-<name>` `DomainPack`; `train_domains` stores it as a quarantined
candidate with cause `no_laws` (never a domain/plan/answer). `domain-extractor/v4`
invalidates old cache entries; unit test
`prose_only_books_quarantine_as_lexicons_not_active_domains` locks status,
cause, no active answer, and pack shape. Library run: 159 candidate records,
7 quarantined lexicons, 165 refusals (`148 no_typed_vocabulary`, `13 no_laws`,
`4 incoherent_theory`), 0 promoted domains, 194 KB. Falsifier: a prose-only
candidate promotes/answers; a lexicon pack carries prose; or no-law books lose
their typed concepts entirely.

## 11. Natural prose conditionals into canonical rules — `[x]`

**Requirement.** Advance from prose lexicon quarantine to bounded natural
conditional extraction: sentences of the form `If/When <copula/has atom>,
then <copula/has atom>` become canonical ground rules over
`classified_as`/`has_property`, with unconditional prose copula/has sentences
as ground facts. Promotion still requires the `DomainPack` derivation gate,
counterexample/rights checks, and a typed expectation. Compound, negated,
pronoun/anaphoric, non-copula, and code-like clauses refuse rather than guess;
no source sentence text enters the model.

**Landed.** `learn::line_form_kind` / section index adds `conditional`; shape
extraction adds slotified `conditional` shapes (`shape-extractor/v3`).
`domain::extract_prose_inferences` uses the shared sentence splitter and
`spec::split_condition` + copula/has atom normalization into `DomainFact`s and
canonical rules; candidates carry `facts` (included in IDs, packs, verify);
`match_expectation` accepts prose rule/fact heads filling a typed component
role; extraction caps/dedupes laws/facts and skips inference scanning on the
expectations-only pre-pass. `domain-extractor/v5` invalidates old caches.
Tests: `natural_conditionals_extract_canonical_rules_and_promote_with_proof`
(modus-ponens derivation `classified_as(ground, wet) :- classified_as(sky,
dark)` + fact, promotion from `Entity requires a ground that is wet`, no prose
leak, compound refusal); CLI `natural_prose_conditionals_can_promote_and_answer_model_only`;
form/section conditional test;
`learned_conditional_form_promotes_a_coherent_prose_rule_without_a_seed`
initially added a generic `conditional_rule` expectation; the resulting five
library promotions were reviewed and **withdrawn as false positives** (see
§12). The corrected v8 gate keeps conditional extraction but requires explicit
typed expectations and anchored domain heads. Library re-measure: shape model
29/29, 68 shapes (2 conditional, 1 equation), 221 sections (154 equation, 77
conditional) across 18 sources, 281 KB; domain model 9 guided sources / 154
equation sections, 0 active domains, 15 lexicons quarantined, 172 candidates,
158 refusals (`122 no_typed_vocabulary`, `35 untyped_domain_head`, `1 no_laws`),
0 expectations, 0 links, 590 KB. Falsifier: an unparsed compound conditional
becomes a rule; source prose enters `domain-model.rheom`; or a natural rule
promotes without a `DomainPack` derivation and an explicit typed expectation.

## 12. Precision correction and retraction for domain promotion — `[x]`

**Requirement.** Withdraw the five false-positive library domains and make
promotion sound: no generic form-derived expectation, anchored domain head and
law, explicit typed expectations only, durable retraction with replay history,
and negative tests for example/generic candidates.

**Landed.**

- Removed the `conditional_rule` shape expectation; conditional form shapes
  guide extraction but never create domain expectations by themselves.
  Construction roles and declared `requires` relations remain the typed
  expectation sources.
- Added `untyped_domain_head` (generic kinds `entity`, `thing`, `example`,
  `great_example`, `term`, `word`, `concept`) and `unanchored_theory` (no law
  connecting to the domain head or a declared non-generic concept/kind);
  matching is identifier-bounded so single-letter concepts cannot match letters
  inside words. `DomainModel::verify` enforces the same head/anchor invariants
  on stored domains.
- Added `Retraction` receipts (`DomainModel::retract`, `retract_domain`) and
  `rheo model retract <domain_id> [--reason TEXT]`; retracted domains stay in
  model history and replay but are skipped by `answer_question` and shown as
  retracted.
- Negative/positive tests: `conditional_form_alone_does_not_promote_a_domain`,
  `unanchored_examples_and_generic_heads_do_not_promote`,
  `anchor` via anchored sky/atmospheric-phenomenon fixture,
  `retraction_demotes_an_active_domain_without_dropping_history`, CLI
  `model_retract_demotes_an_active_domain_with_a_receipt`, and
  `model_verify_rejects_generic_or_unanchored_stored_domains`.
- Library remeasure (`domain-extractor/v9`): **0 active domains**, 14 lexicons
  quarantined, 172 candidates, 159 refusals (`122 no_typed_vocabulary`, `35
  untyped_domain_head`, `1 unanchored_theory`, `1 no_laws`), 0 expectations,
  0 links, 546 KB; shape model 281 KB unchanged; second runs cache-skip.
- Falsifier: a generic head or unanchored example promotes; a form shape alone
  supplies a domain expectation; a retracted domain answers; or retraction
  removes a domain from replay history.

## 13. Domain learning upgrade — OCR, authored core pack, blessed branches — `[x]`

**Requirement.** Make library books a trustworthy source of domain knowledge in
the right order: normalize OCR/layout first; separate normative theory blocks
from examples/narrative; bootstrap from a tiny authored core domain pack;
attach blessed formal sources in the global library catalog; grow branches
(`Core -> FormalLogic -> Mathematics -> CliffordAlgebra`) through
proof/expectation gates; measure precision and held-out proof reach.

**Slices.**

- [x] 13.1 OCR/text normalization and noise refusal. `learn::normalize_text`
  (ligatures, soft hyphens, NBSP, CRLF, quotes; line count preserved),
  `learn::normalize_document` (repeated page-furniture blanking preserving line
  count), and `learn::ocr_noise_reason` (replacement/control/garbled-token
  refusal). Wired into shape/domain extraction and tested
  (`ocr_normalization_repairs_ligatures_and_preserves_lines`,
  `repeated_page_furniture_is_blanked_without_losing_lines`,
  `ocr_noise_lines_have_named_causes`). Per-block bbox/confidence metadata is
  recorded as future refinement, not required for the current clean text
  mirrors.
- [x] 13.2 Normative theory vs examples/narrative. Example-cue refusal
  (`for example`, `for instance`, `e.g.`, `suppose`, `imagine`, `consider`,
  `let us`) in prose inference, anchored head/law gates, and explicit typed
  expectations only; test fixture includes an example conditional that must not
  become a law/fact.
- [x] 13.3 Small authored core domain pack. `domains/core.rhl` canonical
  DomainPack: upper-ontology terms (`entity`, `type`, `relation`, `operation`,
  `structure`, `proposition`, `law`, `axiom`, `definition`, `component`,
  `proof`, `evidence`, `quantity`, `set`, `function`), relation vocabulary,
  transitive `specializes`/`uses` rules, and 5 typed `expects/3` role
  expectations (algebraic structures, formal logic, mathematics).
  `DomainPack::role_expectations`, `train_domains_with_seeds/core`, `--core`,
  `--blessed-catalog`, and library default loading landed; core fixture
  promotes `CliffordAlgebra` without a prose seed.
- [x] 13.4 Blessed formal logic branch. `domains/formal-logic.rhl` canonical
  pack derived from forall x: Calgary (CC BY 4.0 metadata in
  `domains/catalog.json` with license, curator, source URL), with proposition/
  argument/inference-rule vocabulary and `valid`/`sound` rules. Held-out proofs
  `derives(valid, argument_sample)` and `derives(sound, argument_sample)` pass;
  `Core -> FormalLogic` fills core expectations.
- [x] 13.5 Mathematics and Clifford branches. `domains/mathematics.rhl`
  (`Core -> Mathematics`, `uses` via `has_component`) and
  `domains/clifford-algebra.rhl` (`Mathematics -> CliffordAlgebra`, carrier
  vector space + quadratic form + product/scalar roles, `square_law` rule)
  authored as canonical clean DomainPacks with catalog metadata; held-out
  derivations `uses(mathematics, algebra)` and `square_law(v)` pass; core
  expectations filled. External Stacks Project ingestion remains optional future
  source expansion.
- [x] 13.6 Library promotion and critical review (`domain-extractor/v12`).
  `rheo train domains library` with `--core domains/core.rhl` and
  `--blessed-catalog domains/catalog.json` (repo default) analyzes 32 sources
  (29 books + 3 blessed packs): **3 active domains** — `formal_logic`,
  `mathematics`, `clifford_algebra` — all blessed, anchored, proof-derived and
  expectation-satisfied; 13 prose lexicons quarantined; 173 candidates; 159
  book refusals (`121 no_typed_vocabulary`, `35 untyped_domain_head`, `1
  unanchored_theory`, `2 no_laws`); 5 expectations all satisfied; 562 KB domain
  model; shape model 67 shapes / 221 sections / 280 KB; `model verify` passes.
  Critical review: the three active domains are proper small authored branch
  theories with held-out derivations, not OCR prose clusters; raw books still
  contribute zero active domains, which is the honest precision boundary. The
  branch set was expanded to seven in §14.

**Falsifier.** OCR artifacts enter a law; a form shape alone or generic/
unanchored head promotes; core/blessed metadata is missing or unverifiable; a
blessed branch lacks a held-out derivation; or a library active domain fails
hand review.

## 14. Library branch expansion and precision audit — `[x]`

**Requirement.** Grow the global library's active domains through curated
branch packs that are source-grounded, license-attributed, expectation-filled,
and proved against held-out consequences; reject weak or mislabeled sources by
name rather than inflating counts with prose clusters.

**Slices.**

- [x] 14.1 Catalog proof gate and parent-pack expectations. `domains/catalog.json`
  entries now require at least one `held_out` derivation that
  `blessed_catalog_inputs` verifies against the parsed pack; every library
  source requires a `source_url`; every branch parent must exist in the
  catalog. Blessed packs' `expects/3` facts become model expectations sourced
  from their pack, and a candidate cannot satisfy an expectation declared by
  its own source (`a_blessed_pack_cannot_self_satisfy_its_own_expectation`).
- [x] 14.2 Four clean-library branch packs. Added:
  - `domains/calculus.rhl` (parent `mathematics`; source OpenStax Calculus
    Volume 1, CC BY 4.0): limit/derivative roles, differentiable ⇒ continuous
    / limit exists, continuous-on-closed-interval ⇒ integrable; held-out
    proofs include `continuous(sample_function)`,
    `integrable_on_closed_interval(sample_function)`,
    `uses(calculus, derivative)`.
  - `domains/common-law.rhl` (parent `core`; source Blackstone Commentaries,
    Project Gutenberg public domain): legal-system component roles, precedent
    basis and uses rules; held-out `precedent_based(common_law)`,
    `uses(common_law, precedent)`.
  - `domains/constitutional-law.rhl` (parent `core`; source US Constitution,
    Project Gutenberg public domain): written-constitution role, grant/power
    and separation rules; held-out `has_power(legislature,
    legislative_power)`, `separated(sample_constitution)`.
  - `domains/wgsl.rhl` (parent `core`; source `tour-of-wgsl.md`, BSD-3-Clause):
    type/function/entry-point roles, annotated entry-point rule, abstract-int
    resolution rule; held-out `entry_point(vertex_main)`,
    `type_resolves(literal_one, i32)`.
  Core adds upper-ontology expectations for `legal_system` (precedent and
  written constitution roles) and `programming_language` (type role);
  `mathematics` declares `limit`/`derivative` operation expectations.
- [x] 14.3 Critical source review. Seven active domains now: `formal_logic`,
  `mathematics`, `calculus`, `clifford_algebra`, `common_law`,
  `constitutional_law`, `wgsl` — all blessed, anchored, expectation-satisfied,
  and held-out-proof verified. Excluded by review:
  - `OpenStax-Business-Law-I-Essentials.txt`: CC BY-NC-SA 4.0 (noncommercial/
    share-alike does not fit the repository blessing); remains an unblessed
    local source.
  - `HTML5 Cookbook`, `Learning the bash Shell`: O'Reilly copyright; not
    blessed.
  - `Rogers-Students-History-of-Philosophy.txt`: Project Gutenberg header
    identifies the file as *Elizabethan England* by William Harrison, not
    Rogers; filename/content mismatch, not used as a philosophy source.
  - Spinoza/Mill/Russell and literary/medical/poetry PDFs: public-domain or
    local prose, but not an authored shared formal theory; remain quarantined
    or refused rather than promoted.
  Raw-library prose extraction still yields zero active domains; all 159 book
  refusals and 13 quarantined lexicons remain visible, so the 7 active domains
  come only from proof-checked branch packs with explicit source attribution.
- [x] 14.4 CLI integration. `rheo train library` now trains the shape model and
  domain model in one pass (core + catalog defaults when present; explicit
  `--core`/`--blessed-catalog` override) and adds a nested `domains` report to
  `--json`; the explicit `rheo train domains library|DIR` surface remains.
  Help/README/whitepaper document the surface.
  Library v13 (`domain-extractor/v13`) with core+catalog: **36 analyzed**
  (29 books + 7 blessed packs), **7 active domains**, 10 expectations all
  satisfied, 10 plans, 177 candidates, 13 quarantined lexicons, 159 book
  refusals (`121 no_typed_vocabulary`, `35 untyped_domain_head`, `1
  unanchored_theory`, `2 no_laws`), 620 KB domain model; shape model
  unchanged at 67 shapes / 221 sections / 280 KB; `model verify` passes.
  Tests: host domain 14, CLI `domain_learning` 8, CLI `train` 10.

**Falsifier.** A blessed branch has no held-out proof, missing attribution, or
unknown parent; a pack self-approves through its own expectation; a
non-permissive or mislabeled source is blessed; or a promoted domain fails
hand review.

## 15. Structured library domain induction and automated admission — `[x]`

**Requirement.** Replace manual “blessed pack” curation with source-structured
domain induction and automated admission. One maintainer cannot hand-review
every domain; the gate must decide from replayable evidence, held-out checks,
and measured precision, with automatic retraction on regressions.

**Slices.**

- [x] 15.1 Structured book ingestion (`crates/rheo-host/src/domain_induct.rs`).
  Format adapters parse text-free typed units (`StructuredUnit`: kind, name,
  role, section, source hash, line locator):
  - recipe books: `Problem`/`Solution`/`Discussion` blocks, recipe terms,
    markup tags and attributes from Solution code spans; TOC/example blocks
    excluded;
  - page-form shell books: numbered section outline + `$ ` prompt signatures,
    commands/options, chapter sections;
  - markdown books (generic, not WGSL-specific): ATX heading hierarchy,
    bullet/definition-list terms, fenced code declarations (`fn`/`def`/
    `function`-style signatures), Example headings excluded from normative
    sections.
  `learn::normalize_document` now protects repeated structural labels
  (`Problem`, `Solution`, `Definition`, `Rule`, ...) from page-furniture
  blanking; regression test added.
- [x] 15.2 Automatic domain discovery. `route_schema` maps detected structure
  to upper-ontology schemas (`markup`→`markup_language`, `language`→
  `programming_language`, `shell`→`shell`, plus logic/mathematics/law/system
  routes) and generates the router expectation (`origin: router:<schema>`),
  so root domains need no pre-authored `expects/3` fact. Non-generic head,
  schema role relation, typed concepts/relations, and signature/recipe/rule
  units are required; reserved structural terms are protected. Duplicate
  active names quarantine as `duplicate_domain`.
- [x] 15.3 Automated admission criteria and retraction. `AdmissionEvidence`
  records schema/source/hash, normative block and section counts, relation/
  rule/signature/recipe counts, replay checked/matched, held-out checked/
  matched, precision bps, consistency, units, and named cause. Gate requires:
  ≥3 normative blocks from ≥2 non-example sections, typed relation + rule or
  ≥2 signatures/recipes, 100% span replay, held-out schema prediction ≥90%
  (plus schema vocabulary), precision ≥90%, internal kind consistency, and
  a router expectation match. Domain verification rejects admitted evidence
  below gate. Failed revalidation or changed sources automatically retract
  active auto-domains with a receipt (`auto_retraction`), and stale same-name
  auto-domains are superseded. License is recorded as provenance only (HTML5
  unknown, Bash copyright, WGSL BSD-3-Clause); no license gate blocks
  text-free local learning.
- [x] 15.4 LLM-assisted proposals outside the answer path. Optional sidecar
  `<source>.proposals.json` (array or `{units:[...]}`) supplies proposed
  units with normalized name/role and `line:N` locator. Every proposal must
  replay from the source line; prose/spaces/unsafe tokens refuse; failed
  proposal candidates are labelled `Hypothesized` and quarantined with
  `proposal_replay_failed`/`proposal_kind_refused`/`proposal_parse_failed`;
  admitted proposals enter the same automated gate and never store text.
- [x] 15.5 Calibration and scale (`domain-extractor/v19`). Library run with
  core + blessed catalog + shape index: **36 analyzed** (29 books + 7 blessed),
  **11 active domains** (7 blessed + auto `html5` markup_language, `bash`
  shell, `go` and `rust` programming_language), **5 auto candidates / 4
  admitted / 1 quarantined / 0 retracted**; held-out **290/290** units matched
  (html5 93/93, bash 33/33, go 66/66, rust 67/67, wgsl 31/31; bps 10000);
  quarantined auto cause: `tour-of-wgsl` `duplicate_domain` (blessed `wgsl`
  remains gold seed). 14 quarantined candidates (13 prose lexicons + 1 auto),
  182 candidates, 13 expectations, 16 plans, 159 book refusals
  (`121 no_typed_vocabulary`, `35 untyped_domain_head`, `1 unanchored_theory`,
  `2 no_laws`), 1.8 MB domain model (content-addressed evidence store), 26
  scoped cross-domain contributions from page-form language books to `bash`,
  280 KB / 67 shapes / 221 sections shape model; `model verify` passes. Scored
  schema projections store primary and secondary schema evidence
  (structural density, normative headings, vocabulary cues); page-form
  technical books route by declaration density before shell, witness-pair
  derivation keeps library training ~16 s. Progress events show source
  index/total, current source, auto-accepted domains so far, and per-source
  promoted/quarantined/refused counts on stderr while stdout remains JSON.
  Tests: domain_induct 12, schema 2, host domain 14, CLI domain_learning 9,
  CLI train 10;
  falsifier: admitted domain fails replay/held-out/precision/consistency,
  example becomes an axiom, proposal stores prose, or promotion needs
  per-domain human review.

**Falsifier.** An active domain fails replay or held-out/consistency checks;
an example becomes an axiom; a failed revalidation stays active; a proposal
without span replay enters the model; or promotion needs per-domain human
review.

## 16. Learning-base consolidation — shared outline, schema table, evidence ledger, pure admission — `[x]`

**Requirement.** Keep the learning base elegant and robust for long-lived
extension: one structural outline, one schema table, one evidence ledger, and
one pure admission plan; remove duplicated schema/extraction/admission policy.

**Landed.**

- [x] `doc_outline.rs`: shared normalized lines, markdown headings, fenced
  code lines, and recipe block spans, consumed by `learn::section_index` and
  `domain_induct` instead of each re-detecting document structure.
- [x] `schema.rs`: one declarative `SchemaSpec` table for markup/language/
  shell/logic/mathematics/law/system routes, role expectations, heading kind
  cues, role cue aliases, allowed concept kinds, and reserved structural
  terms. Built-in relation names are imported from
  `rheo_reason::domain_pack::is_builtin_relation` rather than copied.
- [x] Content-addressed evidence ledger: `AdmissionEvidence::compute_id` and
  `DomainModel.evidence` store each receipt once; candidates/domains carry an
  `admission: "evidence_…"` reference, and model verification checks hashes and
  admission gates by lookup.
- [x] Pure `plan_auto_admission`: decides quarantine, retraction, router
  expectation, and supersession from candidate + evidence + active model;
  `train_domains_with_seeds` only applies the plan and handles I/O/cache/
  report updates.
- [x] Module split: `domain.rs` now keeps schema/model/verification/replay and
  re-exports `domain/answer.rs`, `domain/compile.rs`, `domain/store.rs`, and
  `domain/train.rs` so the public surface is unchanged while training, pack
  compilation, storage, and answer rendering evolve independently.
- [x] Unified candidate pack compiler: `compile_candidate_pack` serves both
  lexicon and domain modes; rule predicates use
  `domain_pack::is_builtin_relation` instead of a copied builtin list.
- [x] Shared `learn::TrainCache` + `CachedSource` trait: model and domain
  manifests use the same cache-validity, stale-row clearing, and per-source
  hash/kind/extractor check.
- [x] `domain-extractor/v16`; model verify, host domain/induct tests, CLI
  domain/train tests, and clippy pass. Library v16 measurement: 36 analyzed,
  9 active domains, 5 auto candidates / 2 admitted / 3 quarantined / 0
  retracted, held-out 192/192, 182 candidates, 12 expectations, 12 plans, 16
  quarantined, 159 refusals, 1.3 MB domain model (1.5 MB before evidence-ledger
  dedup), 280 KB / 67 shapes / 221 sections shape model; `model verify` passes.

**Falsifier.** Two schema tables disagree; shape/domain parsers re-implement
structure detection; an admission receipt differs from its evidence id; or
training bypasses the pure admission plan for auto decisions.

## 17. Auto-discovery expansion and many-to-many book contributions — `[ ]`

**Requirement.** Make automatic domain discovery cover more library book
structures and let one book contribute to multiple domains without diluting
either domain. A book has one primary schema projection plus explicit,
scoped, source-attested contributions to other domains. Contributions are
typed relations in the one model/graph, never a second inference engine, and
never move prose or example values into universal facts/rules.

**Design constraints.**

- One book -> one primary candidate (schema-owned theory) + zero or more
  secondary `Contribution` records. A secondary contribution names its target
  domain, target role/expectation, relation kind, and exact source spans.
- Secondary evidence is scoped (`instance`/`recipe`/`usage`) unless the source
  explicitly states a normative rule for that target. Examples stay witnesses;
  they never become axioms. The Rust book may demonstrate CLI work (`$ cargo
  run`, argument handling), which can contribute a typed shell/CLI usage link
  to `bash`, but its Rust functions/types remain `rust` concepts and only an
  explicitly normative shell statement may add a `bash` rule.
- Canonical term identity lives in one shared term ledger (name/kind/aliases)
  across domains. A contribution whose term kind conflicts with the target
  domain must quarantine/retract with a named receipt; it cannot silently
  coerce the kind.
- Blessed/active domains remain gold seeds. An auto candidate covered by a
  blessed domain records a `covered_by` link/contribution instead of merely
  counting as a duplicate quarantine; merging evidence never overwrites the
  gold theory.

**Slices.**

- [ ] 17.1 Page-outline theory adapter. Extend the shared `DocumentOutline`
  with numbered/chapter/article/section and definition/axiom/theorem/summary
  blocks; extract typed terms/rules/signatures for logic, mathematics, law,
  and system schemas. Calibrate on OpenLogic, Calculus, Spinoza, US
  Constitution, and Blackstone; no source prose in candidates.
- [x] 17.2 Scored multi-schema classification. `AdmissionEvidence` now stores
  ranked `SchemaProjection` rows (schema, score, component counts, matched
  cues) instead of first-match format order. Scores combine a structural
  floor, structural density in basis points (recipes, strict declaration
  lines, prompts), capped normative-heading cues, and distinct vocabulary
  cues from `SchemaSpec` (role aliases + detect words). Vocabulary-only
  schemas stay secondary until a structural extractor exists; primary still
  requires a supported structural surface. Fixtures cover Rust/Go page
  declarations, Bash comments/functions, markdown-with-fences shell books,
  mixed recipe/language vocabulary, and dictionary/non-theory prose.
- [~] 17.3 Multi-domain contribution ledger. Added content-addressed
  `Contribution` rows in `DomainModel.contributions` (source hash, target
  domain id, relation, term, kind, scope, tier, locator), verified endpoints
  and IDs, and exposed them in `rheo model domains --json`. `invokes_command`
  is emitted from page-form language books' `$ ` spans; other relation kinds
  remain to add. Fixture proves a language book contributes a scoped command
  link to the shell domain without leaking the term into the target pack.
- [~] 17.4 Contribution admission and consistency gate. Current gate resolves
  a unique active target by schema kind, checks schema-allowed term kind,
  preserves source hash/locator, and keeps contributions out of the target
  `DomainPack` (fixture covers language→shell command contribution). Still
  open: canonical shared term ledger, alias collisions, retraction cascade
  from target/contribution receipts, cross-domain conflict receipts, and
  coverage of recipe/contract/term/example relation kinds.
- [ ] 17.5 Cross-source consistency and conflict receipts. Add a shared term
  ledger with aliases/kinds across active domains; detect kind conflicts,
  contradictory ground laws, and alias collisions; quarantine/refuse/retract
  with explicit receipts instead of choosing last-writer wins.
- [ ] 17.6 Blessed/duplicate resolution. Convert duplicate auto candidates
  (e.g. `tour-of-wgsl` vs blessed `wgsl`) into `covered_by` links/evidence
  contributions when compatible; preserve blessed gold text, allow evidence
  merging, and only promote a successor through the normal stronger gate.
- [ ] 17.7 True leave-one-section-out validation. Hold out sections before
  extraction, derive schema roles/types from training sections, then predict
  and replay held-out normative blocks; measure precision/recall on gold
  fixtures and local library sources. Existing schema-kind check remains a
  cheap pre-gate, not the final evidence.
- [~] 17.8 Reporting and progress for contributions. `rheo model domains --json`
  now includes `contributions`, and the train report carries
  `contributions_added`; per-source manifest partitions, progress event
  contribution lines, covered-by links, and conflict counts remain open.

**Falsifier.** A secondary book example becomes a universal fact/rule in a
target domain; a contribution lacks target-role/span replay/kind checks; a
duplicate silently overwrites a blessed gold domain; a conflict picks a
last writer; or a contribution cannot be verified/retracted through the model
ledger.

## Guardrails

- `models/shape-model.rheom` and its manifest stay out of git (`/models/`,
  `*.rheom`). No source prose or verbatim definitions in the model.
- One representation: reuse `Spec`/`Effect`/`Body`/proof/relation laws; no
  second inference engine, no embedding/LLM in the answer path.
- Observed never upgrades; learned shapes are `Inferred` proposals; unknown
  abstains; every answer still carries span/source support.
- Online/hosted serving is intentionally excluded from this ledger.
