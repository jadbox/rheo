# Creative Writing, Style, and Document Forms — Deferred Proposal

Status: checklist implemented in the shared form layers and the `ask` surface
(2026-12-17). Builds on the shared `FormSpec` IR, unified model compiler,
learned template composition, form admission gate, form contracts, and
append-only learning ledger.

## Goal

Make Rheo a grounded program and document generator without hardcoding
document genres or relying on a free-text model in the answer path:

- `generate 4 paragraphs about Clifford math`
- `generate a paper about Clifford math` (where the guide says a paper defaults
  to four paragraphs)

The generator plans from attested findings, compiles the request and guide into
the same form vocabulary as programs, renders deterministically, and parses its
output back through the same shape/evidence gates. If the material or shape
does not cover a required slot, it refuses or emits an explicitly hypothetical
outline—never invented facts.

The same machinery should generalize to **style forms**—poetry, prose voice,
and code writing style—without turning style into either a second template
system or a path for copying book text into generated output.

## 1. Guide as tracked form data, not a second shape system

The guide is a blessed pack with a content hash and license, like a tracked
`DomainPack`. Human prose explains the shapes; normative content lives in
fenced, machine-readable blocks. A guide adapter compiles those blocks into the
same `rheo_reason::form_spec::FormSpec` records used by concepts, templates,
and learned forms. No Rust branch knows the names `paper` or `paragraph`.

````markdown
# Writing Shapes

Human explanation of the guide...

```rheo-form paragraph
slots: claim: claim required, evidence: span* required, explanation: explanation optional
requires: claim.required
order: claim -> evidence -> explanation
grounding: claim => finding; span => source-span
renderer: paragraph_default
```

```rheo-form paper
slots: title: term required, thesis: claim required, body: paragraph* required, conclusion: claim required
requires: body.count >= 1
order: title -> thesis -> body -> conclusion
grounding: every claim slot resolves to a finding span
cardinality: body.paragraphs = 4
renderer: paper_sections
```
````

### Compilation into the shared form IR

The guide is a **source adapter**, not a parallel model. One `rheo-form` block
type compiles to `FormSpec` entries in `FormCatalog` alongside built-in and
learned forms. Named renderers resolve to atoms in the shared atom registry;
the guide does not declare a second template language. The guide digest enters
the catalog/model digest chain so any guide edit changes the receipt.

| Guide field | Shared representation |
|---|---|
| `rheo-form` name | `FormSpec.id`, `FormScheme::Composite` |
| `slots` + kinds + bounds | `FormSpec.slots` as typed `FormSlot` records |
| `requires` | `FormSpec.requires` |
| `order` | `FormSpec.order` phase pairs |
| `grounding` | `FormSpec.obligations` / `guards` |
| `renderer` | `FormSpec.effects` resolving to shared atom ids |
| `cardinality` | typed slot bound routed into `FormDemand` bindings |
| guide hash/license | `FormSpec.provenance` with guide digest and tier |

New genres (`memo`, `lesson`, `RFC`, `theorem-proof-note`) are guide data, not
new code. A guide entry that names an unknown renderer atom, missing template,
malformed slot kind, or inconsistent cardinality refuses at compile time by
name.

Before building the guide parser, promote slot kinds/cardinality/grounding into
the shared `FormSpec`/`FormSlot` IR so program concepts, templates, learned
forms, and writing shapes use one typed slot vocabulary.

## 2. One goal model and one form demand

`generate 4 paragraphs about Clifford math`:

```text
Action: generate
Goal shape: paragraph
Count: 4
Topic: canonical finding key `clifford_algebra`
FormDemand: slots {claim, evidence}, effects {paragraph_block}
```

`generate a paper about Clifford math`:

```text
Goal shape: paper
Slots: body.paragraphs (guide default = 4)
Topic: `clifford_algebra`
FormDemand: slots {title, thesis, body, conclusion}, effects {paper_sections}
```

Counting is a goal binding against the guide's cardinality constraint, not a
hardcoded rule. One shared `PlanGoal` compiles into `FormDemand` plus bindings;
program and document planners consume the same goal and diverge only at their
renderer/oracle adapters. Lexical cues are fallback ranking, never the primary
matcher.

## 3. Plan from findings, not statistical continuation

Resolve the topic in the existing finding graph/knowledge ledger:

- canonical term and aliases
- definitions, claims, rules, equations, relations
- conflict status and support
- attached library spans and code findings

Then solve the same deterministic planning problem as programs:

1. Pick an admitted `FormSpec` whose typed slots, order, effects, cardinality,
   and style constraints fit the goal.
2. Allocate distinct findings to required slots (claim, evidence,
   explanation, paragraph, section); deduplicate equivalent claims.
3. Verify every required slot has enough support and every grounding obligation
   is satisfied.
4. If a required slot cannot be filled, refuse with the missing slot by name,
   or emit an explicitly `Hypothetical` outline—never fabricated filler.

For "4 paragraphs," four supported finding clusters must exist and satisfy the
paragraph shape. With only three, Rheo refuses or returns three with a named
missing-slot receipt.

## 4. Deterministic render and parse-back gate

- Connectives and structural templates come from declared renderer atoms
  compiled into `FormSpec` effect bindings.
- Factual content comes only from findings.
- Every claim carries span, support, and `Observed`/`Inferred` tier.
- Every sentence traces to a finding or a declared guide/renderer template.

Render deterministically, then run the same reader and shape detector on the
output:

- does the result parse back as the requested form?
- are required slots present, grounded, and ordered?
- does cardinality match?
- are there ungrounded claims or contradictions?

Failure means refusal or deterministic slot substitution—not an LLM rewrite.
Reuse `rheo-read` / `doc_outline` / existing prose readers for parse-back and
`rheo-reason::induction` order/transition inducers for repeated document forms;
do not add a second document parser or LGG subsystem.

## 5. Shared oracle and admission architecture

The existing code admission gate is program-shaped. Keep one host admission
runner and one `AdmissionReceipt` schema; parameterize the runner by a backend
oracle instead of duplicating the gate:

- **Code oracle**: instantiate via existing planner/assembler; verify via
  compiler, generated tests, and runtime plan tests; replay laws; kill planted
  rule mutants.
- **Document oracle**: instantiate via document renderer; verify via parse-back
  shape receipt + grounding + cardinality + contradiction checks; replay
  applicable form laws; kill planted ungrounded/misordered/missing-slot
  mutants.
- Both use the same stage names, digests, named refusal causes, manifest
  receipts, and model/catalog digest fields.
- Move generic contract projection into `rheo-reason::form_spec`; code and
  document adapters attach concrete symbols/spans.
- Generalize `form_heal` over a renderer strategy: code uses `form_heal`
  today; document updates use the same red-before/green-after update gate.

Parse-back should produce a structured receipt (form id, slot spans, grounding
witnesses, missing/extra slots), not just pass/fail. Code and document oracles
are not equivalent: compilation/tests are exact for code; documents need
parse-back plus grounding plus editorial acceptance.

## 6. One atom registry for code and document renderers

Extend the existing `Template` / `FormBody::Atom` rather than inventing a
parallel atom type: add a backend tag and let the same registry hold code and
document renderer atoms.

- `Template { id, backend: Rust | DocumentGrammar | ..., params, fields, source/body }`
- `FormBody::Composite` / `LearnedTemplate` compose declared atoms with port
  forwarding and validated constants; raw source is always refused.
- Learned composites can be named forms used by forms, not only replacements
  for one emitted template.
- Code atoms generate Rust; document atoms render structural prose/grammar;
  poetry atoms render lines/stanzas with declared meter/rhyme constraints.

This keeps `timed_window + window_mode_rule`, `paper_sections`, and a poem's
line renderer in the same composition/validation/learning pipeline.

## 7. Generalizing to poetry and code writing style

The shared IR supports three layers without conflating them or adding a new
top-level type for style:

1. **Structural forms** — slots, order, cardinality, grounding:
   `paper`, `paragraph`, `function`, `CLI`, `memo`.
2. **Style constraints on the same `FormSpec`** — typed constraints consumed by
   renderer/template binding:
   - prose/poetry: sentence/line grammar, stanza count, rhyme scheme, meter,
     line length, repetition/refrain, tone registers;
   - code: naming conventions, module layout, doc-comment contract shape,
     error-handling idiom, function size, test organization.
3. **Renderer atoms** — backend emitters parameterized by style constraints.

### Poetry

A poem is a `FormSpec` with style slots/constraints rather than a new engine
branch:

```text
poem:
  slots: title?, stanza*, line*
  style: rhyme_scheme, meter, line_count, refrain?
  renderer: poem_stanza_atoms
  oracle: parse-back + form conformance + editorial review
```

Factual lines still ground to findings when the poem makes factual claims;
otherwise the output is explicitly creative/`Hypothetical` with an editorial
oracle. Book learning may induce rhyme/meter/refrain/structural patterns, but
learned templates carry **parameters/constraints**, never copied lines or
source phrases.

### Code writing style

A code style form is a constraint on code atoms/emitters, not a raw source
template:

```text
rust_house_style:
  constraints: naming_case, doc_contract, error_return, line_width, test_layout
  renderer: rust_template_atoms
  oracle: compile + tests + style conformance + mutation
```

Style learning from books/code extracts style parameters and structural
patterns, then applies them by selecting/binding declared code atoms or a
deterministic renderer transform. A style update must preserve contracts and
tests; apply it through form-level `Update`/heal with a red-before/green-after
witness. Never copy book code bodies into templates.

### Trust and plagiarism boundary

- Learned forms remain `Inferred` with source provenance until a guide edit
  blesses them.
- No raw source, poem lines, or prose spans enter a learned template; only
  atom references, slot constraints, and validated constants.
- Style conformance is not quality: poetry/prose style needs an editorial
  oracle or human review; code style needs compiler/tests plus a style checker.
- Admission for style forms requires held-out conformance/quality ablations
  and a similarity/non-copy check against training sources.

## 8. One law for programs, documents, and styles

| Aspect | Program | Document / Poetry | Code style |
|---|---|---|---|
| Guide / forms | architecture, function, guard forms | paragraph/paper/poem forms | style constraint forms |
| Findings | contracts, code shapes, tests | terms, claims, laws, spans | corpus idioms/patterns |
| Slots | inputs, effects, guards, returns | thesis, claim, evidence, line, stanza | naming, docs, structure |
| Renderer | declared Rust atoms | declared grammar/poetry atoms | code atoms + style bindings |
| Oracle | compiler + tests + mutants | parse-back + grounding + mutants | compile + tests + style + mutants |
| Contract | `form_contract` | same shared form obligations | same shared form obligations |
| Update | `form_heal` | same update gate | same update gate |

`generate --review` can require both a form guide and evidence ledger before
emitting. Document generation needs the guide plus editorial acceptance
criteria; code generation remains anchored by compiler/tests. Reuse the single
`rheo generate` / demo harness receipt pattern (as in `rheo demo-pacman`) so
catalog/model/guide digests and refusals share one schema rather than adding a
second report format.

## 9. Learning shapes and styles from books

The guide is the normative target; the model and corpus teach variation through
the same learned-form pipeline as programs:

- **Model compiler** — shape, domain, structural, and guide forms compile
  through `form_model` into one `FormCatalog`; candidates arrive as
  `FormTier::Inferred` with digests/spans.
- **Induction** — order/transition patterns (`claim -> evidence ->
  explanation`, `intro -> body -> conclusion`, stanza/refrain structures) use
  the shared inducers.
- **Template composition** — `LearnedTemplate` composes declared atoms with
  ports/constants; no raw source or copied lines.
- **Admission gate** — plan match, assemble/render, oracle verification,
  runtime law replay, and killed mutants; receipts record source/generated
  digests, diff, report digest, mutant counts, refused causes, and held-out
  style/conformance results.
- **Blessing** — a candidate is promoted to a blessed guide entry only by a
  guide edit after admission and held-out utility/grounding/style ablations.
  Learned patterns remain proposals/witnesses until then.

## 10. Implementation task checklist

- [x] **CW1 — Shared typed form IR.**
  Add typed `FormSlot` kinds/cardinality/grounding to `FormSpec`, extend
  `FormDemand`, and add one `PlanGoal` → `FormDemand` compiler path for code
  and documents.
  *Done (2026-12-17):* `FormSlot { name, kind: SlotKind, cardinality,
  required, grounding }`, `Cardinality`, and `Grounding` are in
  `rheo_reason::form_spec`; `FormSpec.slots` uses them; `FormDemand` carries
  slot kinds, cardinalities, and bindings; `PlanGoal::demand(&FormCatalog)`
  compiles code and document goals through one path. Tests cover typed slots,
  cardinality bounds, grounding, and code/document demands.

- [x] **CW2 — Generic oracle/admission/contract/heal.**
  Extract the backend oracle boundary and move current code
  admission/contract/update onto the shared runner with no behavior change;
  add document oracle stages later.
  *Falsifier:* code and document paths duplicate the admission stage loop or
  receipt schema; a code gate behavior changes during the extraction.
  *Done (2026-12-17):* `AdmissionBackend` + shared `run_admission` stage loop
  (`ArtifactMeta`, `VerifyReport`, `MutantReport`, `StageFailure`) in
  `rheo-host::form_admission`; `CodeAdmissionBackend` preserves all existing
  code behavior/tests and a stub backend proves one runner/receipt schema.
  Contract projection moved to `rheo_reason::form_spec::contract_lines`, with
  `form_contract` delegating. `FormUpdateOracle` + `heal_form_with` share the
  red/green update loop while `FormUpdate` is the code backend.

- [x] **CW3 — Guide adapter.**
  Parse `rheo-form` blocks into `FormSpec` via the unified model compiler and
  `FormCatalog`; include guide digests in catalog/receipts; tests for shape
  addition without code changes and named parse/refusal errors.
  *Falsifier:* a guide shape name requires a Rust branch; a malformed block
  falls back silently; guide edits do not change catalog/receipt digests.
  *Done (2026-12-17):* `rheo_reason::form_guide` parses `rheo-form` blocks
  (slots/kinds/cardinality/grounding/order/requires/renderer/cardinality
  defaults) into `FormSpec`s with guide digest/license provenance and named
  parse refusals. `FormCatalog::add_guide` refuses duplicate ids and tracks
  `guide_digests`; `FormCatalog::digest()` changes on guide edits.
  `form_model::load_compiled` loads `writing-guide.md`; tracked demo guide
  included and `rheo demo-pacman` reports `catalog_digest`/`guide_digests`.
  Tests cover shape addition without code changes, duplicate/malformed guide
  refusals, empty/closed blocks, invalid order/grounding/cardinality/kind,
  defaults/overrides through `PlanGoal`, and loader digest changes.

- [x] **CW4 — Shared atom registry.**
  Backend-tagged atom specs, composite `LearnedTemplate` bodies usable by
  forms, port/constant validation, and no raw source.
  *Falsifier:* document renderer atoms use a parallel template registry; a
  learned composition cannot be referenced by a form; raw source is admitted.
  *Done (2026-12-17):* `template::TemplateBackend::{Rust, DocumentGrammar,
  Style}` tags the one `TEMPLATES` registry; document atoms (`doc_heading`,
  `doc_claim`, `doc_evidence`, `doc_explanation`, `doc_paragraph`) and
  `doc_poem_line` live there. Backend-aware binding validation allows prose
  punctuation for document/style atoms while retaining strict Rust expression
  checks; `LearnedTemplate` composes document atoms with validation and still
  refuses raw source; `FormBody::Atom` carries the backend.

- [x] **CW5 — Finding planner, deterministic document renderer, parse-back gate.**
  Slot allocation, dedup, cardinality, grounding obligations, missing-slot
  named refusals, hypothetical outline; reuse readers/inducers; renderer atoms
  and structured parse-back receipt.
  *Falsifier:* a generated paragraph makes an ungrounded claim; a missing slot
  is filled by invention; render output does not parse back to its shape; a
  second document parser/inducer is introduced.
  *Done (2026-12-17):* `rheo_reason::form_document` implements
  `parse_writing_goal`, deterministic slot allocation over typed slots
  (required pass then optional pass, exact-kind preference, text/id dedup,
  cardinality/defaults, grounding, Hypothetical outlines), deterministic
  rendering through shared document atoms, and a structured `ParseReceipt`
  round-trip check (missing/extra/ungrounded/hypothetical/order). Tests cover
  `4 paragraphs`, paper defaults/paragraph clusters, duplicate claims,
  missing/outline behavior, reordered-output refusal, and generic guide shape
  parsing. No parallel general reader/inducer is added.

- [x] **CW6 — Poetry and code style forms.**
  Style constraints and style renderer atoms; editorial/style oracles;
  similarity/non-copy gate; held-out ablations; form-level update/heal.
  *Falsifier:* a style name requires a new engine branch; a style update
  breaks tests/contract; a learned style copies source lines or is blessed
  without held-out/style and similarity gates.
  *Done (2026-12-17):* `FormSpec.styles` and guide `style:` constraints flow
  into `FormDemand.styles`; `form_style` implements `render_poem` /
  `check_poem_style` (lines/stanza_lines/rhyme using `doc_poem_line`),
  `check_code_style` (`naming_case`, `line_width`, `top_doc`,
  `test_layout`), `check_non_copy` windowed similarity gate,
  `HeldOutEvidence`, and combined `evaluate_style_admission`. A custom style
  `FormUpdateOracle` test proves the shared red/green heal loop. Tests cover
  poem render/rhyme/stanza, code naming/width/doc checks, copied-window
  refusal, and held-out failures.

- [x] **CW7 — Admission and curation.**
  Book-induced writing/style forms/templates pass the same admission gate;
  receipts and held-out results become guide-edit proposals in the ledger.
  *Falsifier:* a book candidate changes output without an admission receipt;
  a learned form is blessed without a guide edit and held-out utility/style
  evidence; the receipt omits provenance or a stage.
  *Done (2026-12-17):* `CandidateForm::Guide(FormSpec)` and
  `DocumentAdmissionBackend` implement the shared `AdmissionBackend` /
  `run_admission` stage loop for documents: plan shape/slot allocation,
  render, parse-back + style/non-copy/held-out verify, and planted
  ungrounded-citation/missing-block mutants (both killed in tests).
  `admit_document_candidate` returns the same `AdmissionReceipt`, records in
  manifest, and `propose_guide_edit` appends a `LearningEvent::Propose`
  hypothesis to the learning ledger only when the receipt is admitted and
  held-out evidence accepted; tests cover admitted proposal, missing-slot
  refusal, style/editorial refusal, manifest and ledger receipts.

- [x] **CW8 — Wire writing requests into the `ask`/MCP route.**
  Detect a writing shape with `parse_writing_goal` before the ordinary question
  path, load `writing-guide.md` through `form_model`, resolve the topic, run
  the grounded document pipeline, and return cited output with shape/style
  receipts or a named refusal.
  *Falsifier:* a writing request reaches the reader as a plain knowledge
  question; a guide shape name requires a CLI branch; insufficient grounded
  findings are filled by invention instead of a named refusal.
  *Done (2026-12-17):* `parse_writing_goal` accepts both explicit writing
  requests and trailing-shape questions (`what is X in 3 paragraphs`).
  `rheo_host::form_writing` owns the shared compile/resolve/plan/render/parse
  pipeline; the CLI (`rheo-cli::writing`) and OpenAI service
  (`rheo-serve`) only parse their surface flags/messages and render text or
  JSON. Writing turns precede resource/report fallback on both surfaces, so an
  attached reference document does not turn a writing request into a resource
  JSON report; missing shapes, missing slots, unknown topics, parse-back
  failures, and style violations refuse by name. Unit tests cover successful
  3-paragraph output, refusal on insufficient findings, document-path bypass,
  and cited text (not resource JSON) from `/v1/chat/completions`.

- [x] **CW9 — Grounded finding resolver from model and library spans.**
  Resolve a topic against the existing domain model and library ledger into
  `DocumentFinding` records with canonical topic, slot kind, exact source span,
  and `Observed`/`Inferred` tier; synthesize text from model records only.
  *Falsifier:* a generated finding has no exact span, copies source prose, or
  asserts a conflicting term; topic aliases do not resolve.
  *Done (2026-12-17):* `rheo_host::form_document_ground::resolve_document_topic`
  matches the topic through `DomainModel::lookup_findings`, scopes related
  terms/fingerprints to the matched domains, attaches library line spans via
  `attach_library_spans`, synthesizes deterministic claims from terms,
  relations, signatures, laws, and facts (skipping conflicts), and records the
  canonical topic, slot kind, exact `source#locator` span, and tier. Tests
  cover alias resolution (`Clifford math` → `clifford_algebra`), library/model
  spans, three-paragraph planning/parse-back, and unresolved-topic refusal.

- [x] **CW10 — Readable rendered documents with end-of-answer sources.**
  Polish the deterministic document form: group per-instance prose slots into one
  paragraph, remove structural `Evidence:`/`Explanation:` labels, use compact
  numbered inline citations, place the `## Sources` list at the end, and add a
  document title when no heading slot owns one.
  *Falsifier:* sources are interleaved with prose; a missing or unresolved
  citation marker still parses back; a missing paragraph block survives the
  admission mutant gate.
  *Done (2026-12-17):* `render_document` groups prose slots per instance,
  numbers unique sources in encounter order (`[1]`), renders a final
  `## Sources` block through `doc_title`/`doc_heading`/`doc_source_entry`
  atoms, and omits inline long spans and slot labels. `parse_document` parses
  grouped paragraphs, validates marker counts against expected slot
  cardinality, resolves markers against the sources block, rejects unresolved
  or unattested markers, and reports `sources` in `ParseReceipt`. Resolver
  text is sentence-polished (capitalized, `The square law rule states: ...`,
  meta terms phrased honestly), and the text receipt shows guide basenames.
  Tests cover grouped paragraph plan/render/parse-back, source count, unresolved
  marker refusal, and admission mutants still killed.

## 11. Readability pass checklist

- [x] **R1 — Semantic ordering, not alphabetical.**
  Rank findings by role: topic definition/structure → claims/laws/facts → related
  terms; use text normalization only for dedup, never as the output order.
  *Done:* `resolve_document_topic` emits findings in cluster order with stable
  semantic ranks; the resolver test asserts definition → rule → term ordering.

- [x] **R2 — Cluster findings into coherent paragraphs.**
  Add an optional cluster key to `DocumentFinding`; fill each paragraph instance
  from one cluster instead of slicing a flat list, splitting large clusters or
  merging tiny/extra clusters deterministically.
  *Done:* `DocumentFinding.cluster` + `in_cluster`; `plan_document` partitions
  cluster buckets per instance and preserves the flat path for unclustered
  findings; tests cover grouped paragraphs and cluster-order rendering.

- [x] **R3 — Naturalize statements through shared templates.**
  Verbalize predicates and Horn rules from declared predicate kinds into
  declarative prose; keep the raw formula when a shape is unsupported.
  *Done:* `rheo_reason::form_phrase` provides `verbalize_atom`,
  `verbalize_rule`, `join_series`, and sentence/punctuation templates
  (`For every vector x, if x is an element of carrier, then the
  square law holds for x.`); resolver facts/rules use the same path.

- [x] **R4 — Tighten slot semantics.**
  Stop optional `explanation` from absorbing leftover claims; guide forms
  declare real kinds (`explanation: explanation optional`), and evidence slots
  prefer exact `Evidence` findings before compatible claims.
  *Done:* shared guide fixtures and test guides use `explanation: explanation
  optional`; `kind_compatible` requires real `Explanation` findings; planner
  tests prove extra claims no longer populate optional explanation slots.

- [x] **R5 — Reduce redundancy and filler.**
  Collapse component relations into one component-list sentence; skip canonical
  duplicate terms, schema-meta terms (`relation`/`property`/`entity`), and
  tautological `X is a X` terms.
  *Done:* resolver emits `Clifford algebra is an algebraic structure with
  components carrier (vector space), product (operation), quadratic form, and
  scalar (field).` and filters meta/tautological terms; tests assert no
  `has kind relation` filler.

- [x] **R6 — Polish the surrounding form.**
  Human-readable source labels that keep the exact source key; move receipts to
  JSON `meta` and a compact separated footer; declare sentence-join glue in the
  shared atom registry rather than ad-hoc connectives in the renderer.
  *Done:* sources render as `library:books/…pdf — line 4` and
  `blessed:clifford-algebra — pack …`; JSON reports include `meta` and plain text
  uses a `---` footer; `doc_join` is a declared document atom used by the
  renderer.

- [x] **R7 — OpenAI response form: JSON only when JSON is requested.**
  Natural-language chat turns render structured `Intent::Direct` values as
  readable text; JSON is emitted only for `response_format=json_object`, an
  explicit JSON prompt directive, or a JSON-object request payload. Resource
  reports are human text unless JSON is requested, and historical attachments
  are scoped out of unrelated questions instead of forcing a resource-report
  dead end.
  *Done:* `direct_value_text` renders queries, rows, sources, statuses, and
  resource lists; the service clears out-of-scope historical attachments before
  library/answer routing; tests cover text resource reports, natural query
  text, transform/lookup text, JSON-on-request, and an unrelated question after
  a historical attachment.

Falsifier (plan-wide): a generated paragraph makes an ungrounded claim; a shape
or style name requires a code change; a missing slot is filled by invention;
render output does not parse back to its shape; a learned template contains raw
source or copied lines; a style update breaks tests/contract; a candidate is
blessed without an admission receipt or held-out utility/style gate.
