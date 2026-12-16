# Plan learning — a universal shape model for Rheo

**Status:** Implemented (2026-12-15) for the bounded slices: form model,
manifests, training, shape admission, usage LGG, construction shapes/game-loop
codegen, and automatic domain learning with predictive promotion and
model-only canonical answers. Claims stay bounded to the measured fixtures; no
broad corpus or general synthesis claim is made.
**Scope:** a persistent, versioned logic/proof model that learns solution
*shapes* from attested materials and gated usage, improves prose/code/codegen
reasoning, and can power a hosted server without storing source prose.
**North star:** a learned model proposes forms; the existing engine still
proves, gates, and cites.

## 1. Decision

Rheo already has a domain: the global library holds source documents and
answers with spans. What it lacks is a portable model of **how solutions are
shaped** — the reusable operation, proof, contract, query, construction, and
failure forms that recur across books, codebases, and successful sessions.

Add a second data layer beside the library:

- **Library:** source content plus retrieval ledger. Holds text; answers cite
  spans; rights stay with the source.
- **Shape model:** a deterministic, hashed file of normalized logical shapes,
  rules, relations, and surface bindings. Holds no source prose and no
  paragraphs. It is derived knowledge about *form*, not a compressed book.
- **Sessions:** transient evidence and source snapshots. An uploaded PDF may be
  read in a session and converted into candidate shapes; it is not retained as
  model content.

The model is **data consumed by the existing engine**, not a second inference
engine. It reuses `Spec`/`Effect`, `Body` keys, proof rules, `DomainPack`, and
`Spec`/`Body` round-trip laws. Learned entries are `Inferred` candidates; a
proof or oracle admits their use, never the model alone.

**Falsifier for the whole plan.** Model-assisted answers improve no measured
Rheo capability — refusal conversion, proof reach, codegen/mutant kill, or
retrieval cost — or an admitted shape changes an existing answer without a
cited proof/witness and a new model version.

## 2. What is learned, and what is not

**Learned:** canonical forms with typed slots. Examples:

| Layer | Shape examples |
|---|---|
| Query | `definition(X)`, `compare(X, Y)`, `how_to(goal, language)`, `why(claim, premise)` |
| Claim / prose | `A is a B with property P`, `P requires Q`, `X causes Y`, `contrast(X, Y, dimension)` |
| Operation / code | `map_then_sum`, `guard_then_state`, `filter_nonempty`, `fold`, `fallback`, `parse_extract` |
| Contract | `precondition -> effect -> postcondition`, `returns None when empty`, `raises on malformed` |
| Proof | rule-chain skeleton, case split, contrapositive, transitivity, certificate reuse |
| Construction | state + guard + report; request -> typed holes -> synthesized body |
| Refusal | missing premise, missing covering test, contradictory contract, ambiguous referent |
| Surface binding | prose cue or language syntax that realizes a slot; a table row, not a core rule |

**Not learned / not stored:**

- word-for-word definitions, sentences, paragraphs, or book excerpts;
- a paraphrase database, compressed prose, or “concept summaries” lifted from
  source text;
- embeddings or similarity scores in the answer path;
- user prompts, private uploads, or tenant-identifying content in the shared
  model.

**Clifford algebra example.** The library still answers “what is Clifford
algebra?” from a cited passage when the source is available. From many
attested passages the model may learn a symbolic shape such as
`concept(CliffordAlgebra) kind(algebraic_structure)` with relations to
`VectorSpace`, `QuadraticForm`, `Product`, and a canonical law
`v * v = q(v)`, plus a proof/definition template. The shape can guide the
answer and connect to other concepts without copying the book’s prose. If the
source is absent or unlicensed, the answer is labelled model-derived
(`Inferred`, with model version and source digests) and a request for a verbatim
definition refuses unless a licensed source is present.

## 3. What “shape” means in Rheo

A **shape** is a canonical pattern with typed holes:

```text
Shape {
  id,                 // hash of the canonical form, not a name
  scheme,             // query | claim | operation | contract | proof | construction | refusal
  slots,              // typed variables: entity, collection, predicate, effect, operand, goal, ...
  pattern,            // normalized Spec/Effect/Body/proof skeleton; literals become slots when abstracted
  guards, premises, conclusion,
  relations,          // edges to existing shapes/terms/rules
  witnesses,          // replayable support: source digests, proof traces, test/mutant receipts
  provenance,         // tier Inferred; source/license/consent refs; model parent and admission receipt
}
```

A shape is **universal** in the same sense as the current schema: language and
domain spellings are packs. `map_then_sum` is one operation shape; Rust
`.iter().copied().sum()`, TypeScript `.reduce(...)`, and Python `sum(...)` are
surface bindings under it. A prose definition form and a code contract form can
share the same logical skeleton.

The existing anti-unification/LGG machinery (`rheo-reason::anti_unify`,
`rule_lgg`) is the natural generalization operator: anti-unify two or more
admitted instances into their least general pattern, and require that every
instance specializes back to the original proof/body/contract.

### Relation to existing knowledge is an admission obligation

A new shape must attach to the existing model through at least one structural
edge, such as:

- `generalizes` / `specializes` (subsumption or LGG relation);
- `composes_with` / `decomposes_into`;
- `parameterizes` (mapping slots to an existing shape or `DomainPack` term);
- `contradicts` (an explicit finding, never silently overwritten);
- `binds_surface` (language/prose realization table row).

No vector similarity and no confidence score decides the link. Orphan
candidates are quarantined with cause `orphan_shape`; they cannot influence an
answer until a structural relation and a witness exist.

## 4. The model file

One canonical root file, with optional content-addressed delta packs for hosted
scale:

```text
shape-model.rheom          # canonical JSON/IR root; deterministic sort; root hash
shape-model.d/<digest>.rheom  # immutable admitted deltas, loaded by root manifest
```

Header and records:

```json
{
  "semantics": "rheo-shape-model/v1",
  "model_id": "sha256:...",
  "parent_id": "sha256:...",
  "model_hash": "sha256:...",
  "vocabulary": "spec-effects-v1",
  "shapes": [],
  "rules": [],
  "relations": [],
  "surface_bindings": [],
  "retractions": [],
  "admission_receipts": []
}
```

Rules:

1. **Canonical and deterministic.** Sorted keys/records, no timestamps in the
   hashed body, content-addressed IDs. The same evidence yields the same model
   digest on any surface.
2. **Append-only.** A model version is immutable. Learning writes a delta and
   a new root; an atomic manifest swap activates it. Old versions stay
   loadable for replay, comparison, and rollback.
3. **Rooted provenance.** Every shape points to a witness digest (proof trace,
   test/mutant receipt, source digest + span pointer, admission receipt). The
   model file stores references and normalized logic, never the source text.
4. **Text-free by construction.** String fields are identifiers, symbols,
   surface cue keys, and relation names. The admission gate scans for copied
   source phrases and refuses long verbatim runs; a source span pointer is not
   a definition.
5. **One file for local, chunks for hosted.** A single canonical
   `shape-model.rheom` is enough locally; the hosted service may split immutable
   delta packs by digest under the same hash semantics.

Suggested crate split: schema/types and canonicalization in `rheo-reason`
(no IO); load/verify/provenance store in `rheo-host`; CLI commands (`rheo model
show|verify|diff|ingest`) in `rheo-cli`; hosted release/tenant storage in
`rheo-serve`/`rheo-library`. No new execution model in a new crate unless the
format earns one measured consumer.

## 5. Learning loop

### 5.1 Episodes

Learning sees gated episodes, not raw answers:

- a successful proof/derivation from prose or code;
- a contract proof or drift/heal repair that passed red-before/green-after;
- a code rewrite/optimization that kept the suite and mutant/certificate;
- a generation/construction that compiled and passed its tests;
- a refusal with a named cause, useful as a negative shape;
- in hosted chat, an uploaded document’s session-local observations and
  candidate shapes, subject to consent and rights policy.

Each episode records normalized inputs, the rule/proof chain, `Spec`/`Effect`/
`Body` keys, the oracle result, source digests, tenant/consent tag, and model
version. No private text is needed to learn a shape.

### 5.2 Generalize

1. Cluster compatible instances by existing canonical operation/body/proof keys.
2. Anti-unify them into an LGG skeleton with typed slots.
3. Check that every source instance is a specialization of the candidate.
4. Search existing facts and model shapes for counterexamples and near
   contradictions.
5. Derive relation edges to existing shapes/packs; require at least one strong
   structural link.

Frequency/support is provenance, not truth: ten copies are one shape with ten
witnesses. A single certificate may admit a shape if it has a replayable proof
and no counterexample; ordinary usage needs independent support.

### 5.3 Gate

A candidate can enter the active model only when all checks pass:

- **Syntactic/schema check:** typed slots, canonical key, valid vocabulary.
- **Round-trip:** every witness specializes/instantiates the shape; re-read or
  proof replay matches.
- **Logical soundness:** no contradiction with an admitted shape; new rule
  steps replay; unresolved conflict is a finding that blocks activation.
- **Capability oracle:** prose proof/gold or code compile/test/mutant kill,
  depending on the act.
- **Relation check:** no orphan; relation edges cite the evidence.
- **Rights/consent/privacy:** allowed source class, no verbatim text, tenant
  data not shared unless explicitly licensed/consented and scrubbed.
- **Non-invalidation:** replay every regression case and representative old
  answer against the new version; active answers must not lose support.

### 5.4 Admission transaction

Mirror `ChangePlan`: one `ModelPlan` transaction produces a model delta and a
receipt (`model_hash`, `parent_id`, added/updated shapes, relation witnesses,
test/gold digests, rejected candidates, conflict findings). The active pointer
changes only on a verified receipt. A rejected candidate leaves the active
model byte-identical.

A shape is never overwritten. Correcting a shape adds a new one with a
`revises`/`contradicts` edge and keeps the old record for replay. Removal is an
explicit new-version retraction (for example a rights takedown or a falsified
rule), never a silent online mutation; replay of old model versions remains
possible.

## 6. Online learning and hosted Rheo

The hosted version becomes more knowledgeable in proportion to **admitted
shapes**, not message volume.

- **Tenant isolation:** each tenant has private ephemeral/session memory and an
  optional private model delta. Only opt-in, licensed, anonymized shape deltas
  can feed the shared global model. Raw PDFs and prompts stay in the session or
  tenant store.
- **Book PDFs in chat:** ingest into the session snapshot; answer from cited
  spans during the session; extract candidate shapes into quarantine. A
  background batch evaluates candidates on gold/held-out cases, checks IP and
  counterexamples, then publishes a new global version with a receipt.
- **Pinning and hot reload:** every request pins a model `model_id`. New
  requests pick the latest activated version only after the pointer flips;
  in-flight sessions keep their pinned version. Rollback swaps the pointer back
  to a previous immutable model.
- **Poisoning/circularity:** core proof rules and vocabularies are not
  online-mutable; learned rules are data with proof obligations. Model output
  never becomes training evidence by itself: only answers that passed an
  independent gate/proof/oracle may contribute. Multiple independent sources
  or a strong certificate are required before global admission.
- **Measurement per release:** publish added shapes, rejected causes, conflict
  count, regression count, and capability deltas. A version with no measured
  improvement or any non-invalidation failure is not activated.

## 7. How this improves actual Rheo capabilities

- **Prose questions and analysis:** the model supplies query/claim/proof
  skeletons and expected slots (definition schema, contrast, causal chain,
  argument role), so the reader/planner asks for the right evidence and
  composes citations across sources. It never supplies the missing citation.
- **Code understanding and repair:** learned contract/operation/refusal shapes
  transfer across Rust, TypeScript, and Python; change plans can propose a
  known legal rewrite shape, then the existing suite/mutant gate decides.
- **Code generation:** construction shapes compose clause mechanisms (state,
  guard, action, report) and map a feature request to typed holes; CEGIS and
  the target suite remain the authority.
- **Proof reach:** reusable proof skeletons and lemmas let the engine reach
  new derivations from existing facts; each application is replayed as a
  proof, not trusted as a cached answer.
- **Hosted product:** shape learning accumulates shared capability without
  retaining or reproducing copyrighted books, and every tenant sees which
  model version answered.

## 8. Gates and falsifiers by slice

**L0 — schema and read-only model.** Implement canonical `shape-model.rheom`,
loader/verifier, and an offline distiller over existing repo code/proofs; no
answer behavior change. Gate: deterministic digest across runs, tamper/stale
refusal, zero source prose in the file, every shape specializes to its
witnesses. Falsifier: a non-deterministic model hash or a stored sentence.

**L1 — relation graph and admission.** Add LGG shape extraction, relation
edges, counterexample scan, and `ModelPlan` receipt. Gate: every admitted
candidate has a structural relation and replay; orphan/conflict/poison
candidates refuse; rejected admission leaves active model byte-identical.
Falsifier: an orphan shape influences an answer; a new version invalidates an
old supported answer.

**L2 — model-assisted reasoning (prose + code).** Use shapes to propose query
plans, rewrite templates, and codegen composition skeletons behind existing
gates. Gate: measured refusal-to-answer conversion and/or codegen mutant-kill
improvement on held-out tasks, with zero new unsupported claims and UDR 0 where
applicable; citation carries model version. Falsifier: a capability gain
disappears once the model is disabled, or any answer lacks support.

**L3 — online session learning.** Collect gated local/session episodes into a
quarantine; batch admission; explicit consent for private data. Gate: old
answers replay identically on the new version; measurable conversion of named
refusals; takedown/retraction receipt works. Falsifier: self-training loop
admits its own unverified output or leaks a prompt.

**L4 — hosted server and PDF ingestion.** Session-scoped PDF extraction,
tenant/global delta split, batch evaluation, canary activation, rollback.
Gate: zero cross-tenant leakage, rollback restores the prior model digest, IP
scan clean, release metrics published, model-assisted served answers improve on
held-out evaluation. Falsifier: a PDF’s prose exists in the shared model, or a
release degrades old answers.

## 9. Losers and open questions

**Losers (do not build):** embeddings or BM25 scores as learned logic; a
compressed-text “definition model”; a single-source learned rule without a
witness; online mutation of the core proof checker; confidence thresholds
standing in for proofs; a model that mutates old entries in place; training on
its own ungated answers.

**Open questions:**

1. At what point does an answer need a source span vs a model provenance
   digest? Proposal: source span when available/licensed; otherwise explicitly
   `Inferred` model-derived and refuse verbatim/quote requests.
2. How to quantify “strong relation” without a score? Proposal: an explicit
   structural edge whose witness is a proof/instantiation; measure downstream
   consumer gain, not edge count.
3. Which shape kinds are universal core vs pack? Promote a shape to the core
   only after two languages/domains and a consumer, with a falsifier; keep the
   rest in versioned packs.
4. How to store the hosted model at scale? Start with one canonical root file;
   split into content-addressed delta chunks only when size/latency is measured.
5. How to handle rights takedown without breaking old answers? Keep old model
   versions for replay; publish a new version that replaces provenance-dependent
   entries with retraction receipts and re-evaluates affected answers.

## 10. Recommended first move

Build **L0/L1 offline** before any online learning: a deterministic shape model
file, verifier, LGG extraction from existing admitted code/proof witnesses, and
relation-checked admission receipts. Only after a held-out model-assisted gain
is measured on prose and code should session telemetry and hosted PDF ingestion
be connected. This keeps the learning loop honest: every new shape is tied to an
existing form and a replayable witness, and every model version remains
reversible and auditable.

## 11. Construction shapes for codegen — the game-loop target

A flat operation shape (`bind -> guard -> fold -> return`) is enough to
recognize or validate a simple body, but not to generate a program with a
control loop. Codegen needs **construction shapes**: reusable, platform-neutral
control skeletons with typed holes, role phases, ordering constraints, and
subshape relations. The model still stores no source code; it stores the form
of the loop and witnesses that instances realize it.

### 11.1 Shape form

Use the existing `CoreIR` primitives as the pattern language: `Seq` for phase
order, `Loop` for iteration, `Branch` for conditionals, `App` for role calls,
and `Law` for constraints. A game-loop shape looks like a role skeleton:

```text
Scheme: construction
Shape: game_loop
Slots:
  $state    : GameState
  $input    : InputSource
  $rules    : (GameState, Input) -> GameState
  $render   : (GameState, Frame) -> ()
  $running  : () -> bool

Pattern:
  Seq [
    Init($state),
    Loop(
      condition: $running,
      body: Seq [
        PollInput(source: $input),
        ResolveLogic(rules: $rules, state: $state),
        Render(frame: $render, state: $state)
      ]
    )
  ]

Constraints:
  PollInput before ResolveLogic before Render
  $state is shared across all phases
  Render observes the post-resolve state
  Init runs once before the loop
```

The shape is identified by the canonical pattern, not by a game name or engine
name. `Render` in a browser event callback and a manual `while running` loop are
two `binds_surface` realizations of the same shape, not two core shapes.

Nearby shapes form a small lattice:

- `render_loop`: `loop { render }`; `generalizes` to `game_loop`.
- `input_loop`: `loop { poll_input -> resolve_logic }`; specializes the
  non-render phases.
- `fixed_timestep_loop`: `loop { poll_input -> while accumulator { resolve_logic }
  -> render }`; specializes `game_loop` with a timing constraint.
- `event_driven_loop`: callback registration whose invoked handler performs the
  `poll_input -> resolve_logic -> render` body; a surface binding plus the same
  phase shape.

Subshapes (`input_adapter`, `update_step`, `frame_presenter`) are separately
learned or declared roles; the construction shape composes them through
`composes_with` edges. Optional phases (audio, physics) are slots/children,
not hard-coded names in the core.

### 11.2 Learning construction shapes

1. **Extract nested control skeletons.** Lower each loop/sequence/branch from
   code into `CoreIR`; replace identifiers and literals with typed slots. For
   prose/code examples, read the stated role sequence (`poll input`, `update
   state`, `render frame`) into the same role skeleton when the reader admits
   the relation. Never store the function body or source sentence.
2. **Generalize with the shared LGG.** Anti-unify two or more admitted loops
   with `anti_unify::generalize`; require every witness to specialize back.
   A single certified example may seed a shape only with a counterexample scan;
   ordinary admission needs independent witnesses or a replayable proof.
3. **Attach relations and constraints.** Require `generalizes` /
   `specializes` / `composes_with` edges to existing shapes/roles and witness
   digests. Constraints (phase order, shared state, once-per-tick) are checked
   against every witness, and a conflicting loop admits only as a narrower
   shape or a `contradicts` finding.
4. **Surface bindings stay tables.** Language/platform realizations (event loop,
   `requestAnimationFrame`, frame callback, `while` loop) are versioned table
   rows mapping role calls to syntax, not core codegen branches.
5. **Same admission gate.** Construction shapes are `Inferred` records in
   `shape-model.rheom`, verified by hash/relation/replay, and merged
   append-only with provenance.

### 11.3 Codegen use

A request like “render loop with controller input plus game logic resolution”
matches `game_loop` and produces a typed **shape plan**, not a guessed body:

```text
matched_shape: game_loop
required_roles:
  input    = controller input source
  rules    = game logic resolution
  render   = frame renderer
  state    = game state
missing: none | named refusal
```

The deterministic emitter fills each role from:

- declared `Spec`/`DomainPack` roles and existing emitters,
- compiler-verified project utilities or library-attested examples with
  citations,
- typed slots the planner can ask the caller to fill.

It emits a `ChangePlan`/`FeatureSpec`, runs the target suite, and runs role
tests: init once, input changes state, rules resolve once per tick, render
observes post-resolve state. A missing required role (`missing role:
renderer`, `missing role: input`) refuses before writing. A loop that cannot
pass the headless driver test or whose role mutant survives is not accepted.

### 11.4 Falsifiers and bounded first slice

- **Shape purity:** the stored pattern contains no source identifiers/literals,
  body text, or copied code; it specializes back to all witnesses.
- **Negative classification:** a movie plot or fiction “loop” with no
  operational phases/witnesses does not become a `construction` shape; a loop
  missing a render phase is not admitted as `game_loop`.
- **Codegen value:** generated loop compiles and passes a headless tick test;
  mutating away input, resolution, or render kills a test. If the shape adds no
  test/mutant kill over the existing generator, it remains a proposal only.
- **Platform boundary:** start with one bounded language/platform and a
  `render_loop`/`game_loop` fixture; do not claim general game synthesis from a
  single skeleton.


## 12. Automatic domain learning and predictive promotion

A shape model learns reusable *forms*. A domain model learns a scoped,
checkable *theory*: typed symbols, operations, relations, and laws. They share
the model store, provenance, receipts, and replay discipline, but they are
separate artifacts with separate admission gates and rights policies.

### 12.1 What counts as a domain

A domain is not a document, genre, title, or topic. It is an extracted
structure that satisfies all of:

1. **Typed vocabulary and signatures** — terms have sorts/arities; operations
   have typed inputs/outputs; relations are declared.
2. **Inferential laws** — at least one non-tautological equation, rule, axiom,
   or constraint that derives new statements from admitted facts.
3. **Reuse and closure** — the same symbols participate consistently across
   multiple claims and yield held-out consequences.
4. **Falsifiability** — removing a law breaks a named derivation; adding a
   contradictory fact produces a conflict receipt rather than a silent answer.
5. **Corroboration** — independent source witnesses or a replayable proof;
   a single ambiguous sentence never establishes a domain.

A movie, novel, or fictional book is not a domain by classification. It can
contribute a concept lexicon, narrative events, or a scoped fictional theory
only if it explicitly states consistent formal rules; even then its domain
pack is marked `Declared`/scoped, not global observed truth. A book that
mentions a domain without stating its laws is refused as `description_only` or
`no_laws`. No genre classifier, embedding, or LLM decides this; a model may
propose extraction candidates only.

### 12.2 Transactional form: store the theory, not the prose

The domain artifact is a versioned, content-addressed theory (a verified
`DomainPack`-like record with concept/signature/axiom/relation entries), never
source paragraphs. Default storage:

- short term/symbol identifiers and typed signatures;
- canonical axioms/rules/equations in the shared logic/IR;
- relation edges to concepts, rules, and learned shapes;
- provenance digests, span pointers, license/consent, tier `Inferred`;
- model ID, parent ID, admission receipt, replay witness.

No verbatim definitions, explanatory prose, examples, exercises, or glossary
blocks are stored by default. A single definition quote may be retained only
when attached to explicit rights/license metadata; otherwise a canonical
formal definition is synthesized from the record. Mathematical facts/formulas
may be unprotectable ideas, but exact wording can still be expressive content;
the engineering rule is conservative, not legal advice.

### 12.3 Predictive promotion — not just quarantine

Candidates are quarantined only when nothing in existing knowledge predicts
them. When admitted domain/shape knowledge already contains a **typed
expectation**, a candidate that fills it can promote automatically after the
normal proof and rights gates.

Existing knowledge can predict a candidate through:

- a construction/operation shape with an unfilled typed role (for example a
  `game_loop` expecting `input`, `rules`, `render`, `state`);
- an existing domain concept with `requires`, `uses`, `specializes`, or
  `expected_relation` edges to unresolved symbols;
- a proof obligation or named `Unknown` whose missing premise is a typed
  concept/law;
- a relation pattern with one open endpoint and a compatible type/arity.

A candidate is **predictively promoted** only if all hold:

1. it fills at least one existing typed expectation with a compatible symbol,
   signature, law, or relation (not string similarity);
2. its laws pass consistency/proof replay and counterexample scan;
3. every promoted node carries a source witness and allowed rights/scope;
4. a `ModelPlan` receipt records the expectation ID/type/witness it satisfied.

Otherwise it remains in quarantine with a named cause (`no_expectation`,
`type_mismatch`, `counterexample`, `unlicensed_source`, `no_laws`, ...).
Promotion is still append-only, `Inferred` (or `Declared` for scoped fictional
packs), replay-checked, and revocable only by a new version/retraction receipt.

Example: if the model already knows an `AlgebraicStructure` role graph expects
a carrier vector space and a quadratic form, a candidate `CliffordAlgebra` with
those typed components and verified laws fills the expected structure and is
promoted. If the model also has a `game_loop` construction shape expecting
input/rules/render/state roles, a candidate source defining those typed roles
and constraints fills that expected construction and is promoted. Conversely a
novel concept with no predicted typed slot stays quarantined until corroborated
or connected.

### 12.4 Sharing architecture with form learning

**Shared platform:** source enumeration/hash cache, `./models/` store,
canonical serialization, content IDs, atomic save, `parent_id`, manifest cache,
relation edges/witnesses, admission receipts, replay/non-invalidation, tier/
provenance rules, and CLI training/reporting conventions.

**Separate payloads:** `shape-model.rheom` for shapes and
`domain-model.rheom`/`domains/<id>.rheom` for domain theories. Domain records
reuse `DomainPack` verification and the reasoner's proof engine; shape records
reuse `Spec`/`Effect`/`CoreIR` patterns. Shapes can reference domain roles and
domains can reference shape templates through relations, but they are not one
record type.

**Different gates:** shapes pass specialization/round-trip and LGG witness
checks; domains must pass structural domain classification, held-out
derivation/proof replay, consistency/counterexample checks, and rights/scope
gate. A domain update cannot silently invalidate an old supported answer;
domain versions replay independently and old shapes remain stable.

### 12.5 Answer behavior from a domain model

With the source present, answers cite spans and may quote under license. With
**only the domain model**, an answer is a canonical structural definition:

```text
Clifford algebra
kind: associative algebra / algebraic structure
components: V vector space, q quadratic form, product, unit 1
laws: v * v = q(v) * 1; v*w + w*v = 2 B(v,w) * 1
basis: model-derived (Inferred, model_id=...)
provenance: source digests/spans (text not retained)
```

A verbatim quote request without a licensed source refuses with
`no_licensed_source`. A consequence not proved from the admitted laws returns
`Unknown` with the missing law. No model answer upgrades to `Observed`.

### 12.6 Gates and first slices

- **D0 — domain artifact and candidate store.** Schema/verify/version/receipt
  for domain candidates and active packs; no answer change; text-free audit.
- **D1 — structural domain extraction/classification.** Extract concepts,
  typed signatures, and axioms from definitions/laws; mixed-corpus gate
  (fiction/movie text must not become active domains); held-out derivation and
  counterexample gate.
- **D2 — predictive promotion.** Implement expected typed roles/relations from
  existing shapes/domains and automatic promotion when a candidate fills them;
  receipt names the expectation; quarantine otherwise.
- **D3 — model-only answers and proof use.** Canonical formal definition render,
  `Inferred`/`model_id` envelope, quote refusal, proof/replay tests.
- **Falsifier:** a movie/fiction book enters the shared domain model; a
  candidate with no expectation promotes; a candidate with a wrong/contradictory
  law promotes; any verbatim definition/prose enters `domain-model.rheom`
  without an explicit licensed quote record; disabling the domain model loses a
  proved model-only structural answer; or an update invalidates an old answer.


### 12.7 Landed slices and measured evidence

- **D0 — domain artifact.** `rheo_host::domain` stores canonical
  `domain-model.rheom` + `domain-model.manifest.json` with domains, candidates,
  expectations, `ModelPlan` receipts, licensed-quote records, parent/model
  hashes, and tamper-refusing verification. Atomic save and append-only replay
  match the shape store.
- **D1 — structural extraction/gate.** `rheo train domains --root DIR` extracts
  typed concepts, signatures, equations, rules, and expectations; compiles the
  canonical `DomainPack`; refuses `description_only`/`no_laws`/`tautology`/
  `no_derivation`; and keeps movie/narrative text out of shared domains.
  Explicit fictional rule systems are scoped `Declared` packs only.
- **D2 — predictive promotion.** Expectations come from `requires` knowledge
  and construction-shape role slots. A candidate with a matching host kind,
  component/role relation, and compatible kind promotes and records a
  `ModelPlan` (expectation id/kind/role, witness, source hash); candidates with
  no expectation or wrong type quarantine as `no_expectation` or
  `type_mismatch`. Conflicting domains refuse with a `counterexample`.
- **D3 — model-only answers.** `ask` without a source answers a shared domain
  term with a canonical structural definition (`tier: Inferred`, `basis:
  model`, `model_id`, support digests); verbatim quote requests refuse
  `no_licensed_source`; replay tests keep an old answer across model updates.
- **Measured fixtures.** `rheo-host` domain tests (quarantine/tamper, promotion,
  replay, refusals) and `rheo-cli/tests/domain_learning.rs` (CLI training,
  movie refusal, Clifford promotion/answer/quote/conflict, scoped fiction) plus
  `rheo-cli/tests/train.rs` construction codegen and
  `rheo-code/tests/construction_game_loop.rs` (headless tick tests, four phase
  mutants dead).


### 12.8 Library training and robustness polish (2026-12-15)

Training over the global book library (`books/` + `tour-of-wgsl.md`, 29 readable
documents including converted PDF mirrors) exposed and fixed:

- a UTF-8 boundary panic in `spec::transform_clause` when a transform cue was
  followed by curly-quote text;
- library PDF inputs being refused as `unsupported_source` because the source
  `.pdf` path was used instead of the fresh `.txt` mirror path;
- quadratic sentence-line and paragraph lookups in `discourse::read` on large
  books;
- shape provenance growing to 49 MB / 257k rows for 65 shapes (one row per
  repeated sentence). Provenance is now one representative witness per
  source/shape pair (`215 KB`, `807` witnesses, verify `0.02 s`; retraining
  unchanged library skips by hash). Text-free audit: no pattern/slot string
  exceeds 80 characters and no source sentence is stored.
- domain extraction precision: IDs are sanitized to valid identifiers, prose
  equations/code lines are rejected, subjects/expectations require plausible
  short noun phrases, narrative cues are scoped to the document head, and a
  candidate needs a coherent law/rule reference. `domain-extractor/v2` bumps the
  cache so stale candidates re-analyze.

Measured library result: shape training analyzed 29/29 documents, refused 0,
learned 65 shapes (`claim` 21, `argument` 16, `contrast` 9, `definition` 8,
`example` 6, `query` 5). Domain training analyzed 29/29 in ~2.7 s and promoted
0: 20 `no_laws`, 6 `no_typed_vocabulary`, 3 `incoherent_theory`; 16 refused
candidate records are retained for inspection, 0 active domains, 0 prose leaked.
This is the honest precision boundary of the natural-prose extractor: canonical
rules/equations promote when coherent and expected; unformalized books refuse.

- Shape-assisted library reorder is gated as a weak prior: candidate form ratio
  must be >= 0.5 and exceed BM25 top ratio by >= 0.15. A real-library probe
  (`what is a vector space?`) had rejected a thin .25 vs .142 ratio flip that
  turned an attested Clifford-algebra answer into `unknown`; after the guard
  the model still pins `model_id` while the attested answer returns.


### 12.9 Integration: shared learning substrate, expectations, and form-guided extraction (2026-12-15)

Implemented the tightening/integration slices:

- **Shared substrate `rheo_host::learn`.** Model-dir resolution, canonical JSON
  and short hashes, atomic paired save, JSON load, source cache checks, one
  `TrainInput`, one library collector resolving fresh PDF text mirrors, one
  filtered directory walker, shared equation/form detection, and bounded
  section indexing. Both `model` and `domain` now call it; duplicate collectors
  and save/load code were removed.
- **Cross-model expectations and links.** `TypedExpectation` records
  `origin_model_id` for shape-derived expectations; domain promotions that fill
  construction-shape roles create `CrossLink` records (domain, expectation,
  shape ID, shape-model ID, witness). `DomainModel::verify_links` checks all
  shape origins/links against the shape model; `rheo model verify` runs it when
  both files are present and refuses missing shape provenance. Replay retains
  cross-links; shape expectations reconcile their origin model version on
  domain training.
- **Form schemes and section index.** Shape extraction adds slotified `rule`,
  `law`, and `equation` forms and a `SectionRecord` index (`source`,
  `source_hash`, kind, start/end line, bounded form counts) with no source
  prose. `shape-extractor/v2` re-analyzes sources once; section records are
  verified and included in the model hash.
- **Form-guided domain extraction.** `train_domains` matches shape sections by
  source key + content hash and extracts per-section candidates with original
  line offsets; it reports `guided_sources` / `guided_sections`, deduplicates
  identical candidates, and falls back to whole-source extraction when no
  indexed section has a domain form. Domain proof, expectation, rights, and
  counterexample gates remain authoritative; `domain-extractor/v3` invalidates
  old cache entries.

**Measured library result after integration:** shape model 29/29 documents
analyzed, 66 shapes (one `equation` form) and 154 equation sections across 9
sources, 254 KB, 0 refused; domain model 9 guided sources / 154 guided sections,
159 candidate records, 0 promoted, 165 per-section refusals (`148
no_typed_vocabulary`, `13 no_laws`, `4 incoherent_theory`), 7 prose-only
lexicons quarantined (`no_laws`, lexicon packs), 0 domains, 194 KB.
Second runs skip 29/29 on both models (`~0.07 s` shape, `~0.14 s` domain).
Tests: `learn` 2, `model` 11, `domain` 6, CLI `domain_learning` 4 + `train` 9 +
`generate` 6 + `check_json` 1; clippy clean.

**Natural-prose boundary.** A prose-only book can teach a *lexicon* — short
typed terms and component relations — but not an active theory without
non-tautological laws. `domain-extractor/v4` therefore compiles and stores a
quarantined lexicon pack when concepts exist and laws are absent (`cause:
no_laws`); the candidate cannot promote, answer, or satisfy an expectation until
another source supplies coherent rules/equations that pass the proof gate.
Books with no typed vocabulary, incoherent equations, or narrative-only text
refuse with named causes instead of inventing domains.


### 12.10 Natural prose conditionals into canonical rules (2026-12-15)

The next research slice beyond lexicon quarantine is a **bounded prose
conditional reader**:

- `learn::line_form_kind` / `SectionRecord` recognizes `conditional` lines;
  `shape-extractor/v4` adds slotified `conditional` shapes and keeps conditional
  sections in the form index (they are not used as per-section domain extraction
  windows; domain extraction still guides on `rule`/`law`/`equation` only to
  avoid fragmenting prose books).
- `domain::extract_prose_inferences` reuses the shared sentence splitter and
  `rheo_reason::spec::split_condition`; it accepts only a single copula/has atom
  on each side (`X is Y`, `X are Y`, `X has Y`, `X have Y`), normalizes terms
  through `rheo_read::chain::key`, and lowers the sentence to a canonical ground
  rule, e.g. `If the sky is dark, then the ground is wet.` becomes
  `classified_as(ground, wet) :- classified_as(sky, dark)`. Unconditional
  simple copula/has sentences become `DomainFact` ground facts.
- `DomainCandidate`/`DomainRecord` carry bounded, deduped facts; facts are
  included in IDs, lexicon/theory `DomainPack` compilation, and verification.
  `match_expectation` accepts a prose rule/fact head filling a typed component
  role.
- Soundness boundary: compound (`and`/`or`/`but`), negative, pronominal,
  multi-verb, non-copula, and non-simple clauses refuse; caps bound concepts
  (256), signatures (128), laws (128), relations (256), and facts (256). No
  source sentence text is stored — only normalized identifiers and canonical
  formulas. Promotion still requires `build_domain_pack` derivation
  (`lawful` plus every rule head derivable from ground facts/source terms) and
  an existing typed expectation; a conditional with no assertion of its
  antecedent refuses `no_derivation`.
- `domain-extractor/v6` invalidates old cache entries. Unit tests prove
  modus-ponens derivation (`classified_as(ground, wet)` from the source fact),
  prose-free model serialization, compound refusal, and model-only answer;
  CLI test proves end-to-end promotion and answer.

**Correction (`v8`): the `v7` "5 active domains" were false positives.** Manual
inspection found they were sentence-level buckets named after arbitrary terms:
`Priya` (an OpenLogic example character), `String type` (`kind: great_example`),
`7. Each state` (numbered fragment), `value` (generic HTML term), and
`Functions` (generic WGSL term). The generic `conditional_rule` expectation
and the tautological coherence check let them through. All five were withdrawn.

The correction removes form-derived conditional expectations, requires a
non-generic domain head and an identifier-bounded anchored law, enforces the
same invariants in `DomainModel::verify` (so stored records cannot bypass the
gate), and adds `rheo model retract`. With `domain-extractor/v9`, the library
now produces **0 active domains**: 14 prose lexicons quarantined (`no_laws`),
172 candidate records, 159 refusals (`122 no_typed_vocabulary`, `35
untyped_domain_head`, `1 unanchored_theory`, `1 no_laws`), 0 expectations, 0
links, 546 KB; shape model unchanged at 281 KB. This is the honest precision
boundary: no false active domains, and a coherent anchored conditional theory
with an explicit typed expectation still promotes (fixtures prove it).
Retraction tests verify answers skip retracted domains while the record and
replay history remain.


### 12.11 Domain learning upgrade — OCR first, authored core pack, blessed branches

Order of work:
1. Normalize OCR/layout before extraction (`learn::normalize_text` and
   `normalize_document`: ligatures, soft hyphens, NBSP, CRLF, quotes, repeated
   page furniture; line counts preserved). Remaining work is layout/bbox
   metadata, confidence refusals, golden page fixtures, and mirror
   re-extraction.
2. Separate normative Definition/Axiom/Rule/Theorem blocks from examples and
   narrative; never learn examples as axioms.
3. Bootstrap from `domains/core.rhl`: a small authored upper-ontology/logic
   DomainPack with core types, relation vocabulary, core rules, and typed
   `expects/3` role expectations. `rheo train domains library` loads it by
   default; `--core FILE`/`$RHEO_DOMAIN_CORE` override it. Fixture proves a
   `CliffordAlgebra` child promotes from core expectations without a prose
   seed.
4. Add clean blessed sources to the global library catalog: first **forall x:
   Calgary** for formal logic, then Stacks Project/Lean Mathlib for mathematics
   and clean Clifford algebra source.
5. Grow branches only through capability + proof + expectation + critical
   hand-labelled review; measure active-domain precision and held-out proof
   reach.


### 12.12 Initial upgrade landing (v10)

`domains/core.rhl` is authored and loads as four typed core expectations
(`algebraic_structure` carrier/quadratic form; `formal_logic`
proposition/inference rule). `learn::normalize_text`/`normalize_document`
repair ligatures, soft hyphens, NBSP, CRLF/quotes and repeated page furniture
with line counts preserved; both shape and domain extraction consume the
normalized document. Example-cue sentences are refused in prose inference.

Library v10 (`train domains library` with core): 4 core expectations loaded,
29/29 analyzed, 0 active domains (no candidate matched core roles), 13
lexicons quarantined, 170 candidates, 159 refusals (`121 no_typed_vocabulary`,
`35 untyped_domain_head`, `1 unanchored_theory`, `2 no_laws`), 530 KB domain
model; shape model 67 shapes / 221 sections / 280 KB. Fixture test proves
`Core -> CliffordAlgebra` promotion without a prose seed. Remaining slices:
layout/bbox confidence + golden OCR corpus, normative-section classifier,
blessed forall x/Stacks/Clean sources, and hand-labelled library precision.


### 12.13 Blessed branch packs and critical review (v12)

Authored core/branch packs now live in the repository:

- `domains/core.rhl` — upper ontology, relation vocabulary, core rules, 5
  typed `expects/3` expectations.
- `domains/formal-logic.rhl` — formal logic branch with `valid`/`sound` rules;
  catalog metadata records CC BY 4.0 for forall x: Calgary, curator, and source
  URL.
- `domains/mathematics.rhl` — mathematics branch with `uses` derived from
  `has_component`.
- `domains/clifford-algebra.rhl` — Clifford algebra branch with carrier,
  quadratic form, product, scalar roles and `square_law(v)` derivation.
- `domains/catalog.json` — blessed entries required to carry license, curator,
  source, and parent; branch packs load via `train_domains_with_seeds` and CLI
  `--blessed-catalog` (library default).

Library v12 with core+catalog: 32 analyzed (29 books + 3 blessed packs), 3
active domains (`formal_logic`, `mathematics`, `clifford_algebra`), 5
expectations all satisfied, 13 lexicons quarantined, 173 candidates, 159 book
refusals, 562 KB domain model; shape model 67 shapes/221 sections/280 KB.
Critical review: active domains are anchored authored branch theories with
held-out derivations and metadata, not extracted prose clusters; raw books
stay at zero active domains.


### 12.14 Library branch expansion and precision audit (v13)

`rheo train library` now trains both shape and domain models over the global
library with the default core and blessed catalog when present. The catalog
loader enforces parent existence, library source URLs, and at least one
`held_out` derivation per branch; each blessed pack also contributes its
`expects/3` facts from its own origin, and a pack cannot satisfy its own
expectation.

Four library-derived branches join the blessed catalog (seven active domains):

| branch | library source | license | held-out reach |
| --- | --- | --- | --- |
| calculus | OpenStax Calculus Volume 1 | CC BY 4.0 | differentiable ⇒ continuous / has_limit; closed-interval continuous ⇒ integrable; uses(calculus, derivative) |
| common_law | Blackstone Commentaries Vol 1 | Project Gutenberg public domain | precedent_based(common_law); uses(common_law, precedent) |
| constitutional_law | US Constitution | Project Gutenberg public domain | has_power(legislature, legislative_power); separated(sample_constitution) |
| wgsl | tour-of-wgsl.md | BSD-3-Clause | entry_point(vertex_main); type_resolves(literal_one, i32) |

Existing branches remain formal-logic, mathematics, and Clifford algebra;
`mathematics` declares limit/derivative operation expectations for calculus.

Critical exclusions: OpenStax Business Law I Essentials is CC BY-NC-SA 4.0
(noncommercial/share-alike, not blessed); HTML5 Cookbook and Learning the bash
Shell are O'Reilly copyrighted; `Rogers-Students-History-of-Philosophy.txt`
contains the Project Gutenberg text of *Elizabethan England* by William
Harrison (filename/content mismatch); Spinoza/Mill/Russell and literary or
medical PDFs are not authored shared formal theories. Raw book prose remains
quarantined/refused at 0 active domains.

Library v13 (`domain-extractor/v13`): 36 analyzed (29 books + 7 blessed packs),
7 active domains, 10 expectations all satisfied, 10 plans, 177 candidates, 13
quarantined lexicons, 159 refusals (`121 no_typed_vocabulary`,
`35 untyped_domain_head`, `1 unanchored_theory`, `2 no_laws`), 620 KB domain
model; shape model unchanged (67 shapes / 221 sections / 280 KB); `model
verify` passes.


### 12.15 Structured library induction and automated admission (v14)

`domain_induct.rs` adds format-aware structured ingestion and automated
admission:

- recipe books (`Problem`/`Solution`/`Discussion`) → markup tags/attributes and
  recipes;
- page-form shell books → numbered outline terms, `$ ` command signatures and
  options;
- generic markdown books → heading/bullet terms and fenced function signatures
  (WGSL is one instance, not a special case).

The structural router supplies schema expectations (`router:markup`,
`router:shell`, `router:language`, ...) so root domains need no authored
`expects/3`. Admission evidence records normative blocks/sections, relations,
rules/signatures/recipes, replay, held-out schema prediction, precision bps,
consistency, and named causes. Failed revalidation/supersession auto-retracts
active auto-domains with receipts; license is provenance only. Optional
`<source>.proposals.json` sidecars accept LLM-proposed units only after line
replay; failures are labelled `Hypothesized` and quarantined.

Library v16 (`domain-extractor/v16` with core, catalog, and shape index):
36 analyzed (29 books + 7 blessed), 9 active domains (7 blessed + auto `html5`
markup_language and `bash` shell), 5 auto candidates / 2 admitted / 3
quarantined / 0 retracted, held-out 192/192 (html5 93/93, bash 34/34, bps
10000), 16 quarantined candidates (13 lexicons + 3 auto), 182 candidates,
12 expectations, 12 plans, 159 book refusals (`121 no_typed_vocabulary`,
`35 untyped_domain_head`, `1 unanchored_theory`, `2 no_laws`), 1.3 MB domain
model (content-addressed evidence ledger); shape model unchanged 280 KB /
67 shapes / 221 sections; `model verify` passes. Auto-quarantine causes: Rust
`insufficient_normative_blocks`, Go `concept_kind_conflict`, WGSL
`duplicate_domain` (blessed gold seed kept).
Tests: domain_induct 4, host domain 14, CLI domain_learning 9, CLI train 10.


### 12.16 Learning base consolidation (v15)

- `doc_outline.rs` is the shared structural view (normalized lines, markdown
  headings, fences, recipe spans); `learn::section_index` and `domain_induct`
  consume it.
- `schema.rs` is the one declarative schema table: route/kind/role/kind cues,
  allowed kinds, role aliases, and reserved structural terms (built-in
  relations come from `DomainPack::is_builtin_relation`).
- `AdmissionEvidence` is content-addressed and stored once in
  `DomainModel.evidence`; candidates and domains reference `evidence_<hash>`.
  `plan_auto_admission` is the pure decision over candidate + evidence + active
  model for quarantine/retraction/expectation/supersession; training only
  applies the plan.


### 12.17 v16 measurement

After the evidence-ledger dedup and schema/outline consolidation, library v16
(`domain-extractor/v16`): 36 analyzed, 9 active domains, 5 auto candidates /
2 admitted / 3 quarantined / 0 retracted, held-out 192/192 (html5 93/93, bash
34/34, precision bps 10000), 182 candidates, 12 expectations, 12 plans, 16
quarantined, 159 refusals, domain model 1.3 MB (from 1.5 MB), shape model
280 KB / 67 shapes / 221 sections; `model verify` passes.
- Follow-up cleanup: one `compile_candidate_pack` path for lexicon/domain
  packs; one `learn::TrainCache` + `CachedSource` trait for shape/domain
  manifest caching; builtin relation checks reuse `DomainPack`.


### 12.18 Auto-discovery robustness and training progress (v17)

Auto discovery now includes page-form technical language books: declaration
lines (`fn`/`func`/`struct`/`enum`/`package`) are scored separately from shell
prompt lines, page headings (numbered or after page markers) form sections and
role cues, and code declarations become signatures/terms without storing code
bodies. Shell command names that collide with the domain head are guarded
instead of creating `concept_kind_conflict`. Rule derivation witnesses reuse
candidate relation/fact/concept pairs, cutting library training from minutes
to ~14 s. `train_domains_with_seeds_progress` emits `SourceStarted`,
`AutoAccepted`, and `SourceFinished` events; the CLI prints them to stderr.

Library v17 (`domain-extractor/v17`): 36 analyzed, 11 active domains (7
blessed + auto html5/bash/go/rust), 5 auto candidates / 4 admitted / 1
quarantined (`tour-of-wgsl` duplicate of blessed wgsl), held-out 290/290
(precision bps 10000), 182 candidates, 13 expectations, 16 plans, 14
quarantined, 159 refusals, 1.7 MB domain model; shape model unchanged 280 KB
/ 67 shapes / 221 sections; `model verify` passes.


### 12.19 Contribution ledger slice

`Contribution` rows are content-addressed in `DomainModel.contributions` and
verified for endpoint/locator/hash integrity. Page-form language books emit
scoped `invokes_command` contributions from `$ ` spans to a unique active shell
domain; contributions never enter the target DomainPack. Fixture test covers
language→shell contribution without term leakage. `domain-extractor/v18`.


### 12.20 Scored schema projections (v19)

First-match schema order was replaced by ranked projections stored in
`AdmissionEvidence.schema_projections`: each row carries a schema, score,
component counts (`recipes`, `declarations`, `markdown_book`, `prompts`,
`structural_density_bps`, `normative_headings`, `vocabulary_cues`), and the
exact matched cue words. The structural floor guarantees a supported
structural surface outranks vocabulary-only evidence; density in basis points
prevents long books from winning by repetition; vocabulary uses distinct cues
from `SchemaSpec` role aliases and detect words, so repeated words do not
inflate score. Logic/math/law/system projections are recorded as secondary
until a structural extractor exists.

Declaration scoring is strict: `fn`/`func` (including Go receivers) plus
`struct`/`enum`/`package`/`type`/`interface` with declaration syntax, so
dictionary lines beginning "type of ..." or "type attribute ..." do not
create language candidates. Old evidence without projections still hashes and
verifies unchanged. Library v19 (`domain-extractor/v19`): 36 analyzed, 11
active domains (7 blessed + auto html5/bash/go/rust), 5 auto candidates / 4
admitted / 1 quarantined (`tour-of-wgsl` duplicate), held-out 290/290,
26 contributions, 1.8 MB domain model; shape model 280 KB / 67 shapes / 221
sections; `model verify` passes; library training ~16 s.


### 12.21 True leave-one-section-out validation (v20)

Each reader pre-scans its structural section set before extraction and chooses
held-out sections deterministically (markdown headings, recipe titles, page
headings, shell chapters; numbered outlines reuse the same selector in §2).
`AdmissionEvidence` now records `held_out_precision_bps` and
`held_out_recall_bps` separately from replay `precision_bps`. The predictor is
built only from non-held-out units: exact training concept names, learned
unit-kind buckets (signature/recipe/element/attribute/option/command), and
lowercase code-syntax lead tokens; term fallback uses the declared heading cue
on section+name only when that kind exists in the training map. Missing
evidence abstains and counts as a recall miss, never a match. Old evidence
without the new fields keeps its content hash.

Library v20 (`domain-extractor/v20`): 36 analyzed, 11 active domains (7
blessed + auto html5/bash/go/rust), 5 auto candidates / 4 admitted / 1
quarantined (`tour-of-wgsl` duplicate), held-out 290/292 overall: html5 95/95,
go 66/66, bash 33/33, rust 67/67 (10000 bps precision/recall), wgsl duplicate
29/31 (9354 bps); 26 contributions, 1.8 MB domain model, shape model 280 KB /
67 shapes / 221 sections; `model verify` passes; library training ~15 s.


### 12.22 Page-outline theory adapter (v21)

`DocumentOutline` now owns numbered headings and explicit theory-block spans
(definition, axiom, theorem, lemma, proposition, corollary, rule, proof,
summary, article, section, chapter, part). The parser rejects TOC dot leaders,
page-numbered headings, prose sentences that merely start with a theory word,
duplicate chapter page headers, and trailing Project Gutenberg license
boilerplate. The structural detector scores theory schemas from explicit
claims, structural headings, and block-kind cues; prose books with headings
alone are not candidates.

`extract_outline_theory_book` lowers explicit claims to typed concepts,
relations, units, and `AdmissionEvidence.claims` (theorems are never recipes);
proofs become support units only. Structural concepts and the head-role
relation are reserved past extraction caps so large books still anchor. Theory
admission requires explicit claim support, structural headings, theory density
>=10 bps, replay, true held-out precision/recall, consistency, and unique
non-colliding domain names. Exact or salient-prefix duplicate names quarantine
as `duplicate_domain`; blessed domains are never overwritten. `line:start-end`
locators replay multi-line standalone definitions/proofs.

Library v21 (`domain-extractor/v21`): 36 analyzed, 12 active domains (7 blessed
+ auto html5/bash/go/rust/ethics), 8 auto candidates / 5 admitted / 3
quarantined (`calculus`, `constitution`, `wgsl` duplicate), held-out 523/535
overall (auto-admitted html5/bash/go/rust 10000 bps, ethics 9333 bps; duplicate
calculus 88/88, constitution 5/5, wgsl 29/31), 26 contributions, 185
candidates, 14 expectations, 18 plans, 2.3 MB domain model; shape model 280 KB
/ 67 shapes / 221 sections; `model verify` passes; library training ~16 s.
OpenLogic, Business Law, Blackstone, poetry, and dictionary sources remain
refused/not structured; only explicit claim blocks admit.


### 12.23 Code-region-aware language detection (v22)

`DocumentOutline.code_regions` now records fenced regions and page-form code
blocks with `line_in_code_region` and `line_in_recipe` helpers. Page-language
structural counts and extraction use these guards: Rust/Go declarations and
JS/TS `function`/`declare` forms count only inside code regions and outside
recipe examples. Functions lower to signatures; `const`/`let`/`var`
declarations lower to component terms without storing bodies. HTML5 Cookbook's
JavaScript recipe snippets stay markup; Calculus's `function f(x)` notation
does not become a declaration; HTML5 Pocket Reference's single JS example no
longer reaches the declaration threshold.

Library v22 (`domain-extractor/v22`): 36 analyzed, 13 active domains (7 blessed
+ auto html5/bash/go/rust/ethics/bun), 9 auto candidates / 6 admitted / 3
quarantined (calculus, constitution, wgsl duplicate), held-out 561/573
overall; bun 42/42, ethics 140/150, html5 95/95, go 68/68, rust 61/61, bash
33/33, duplicate calculus 88/88, constitution 5/5, wgsl 29/31; 26
contributions, 2.3 MB domain model, `model verify` passes; training ~16 s.


### 12.24 Covered-by links and per-book partitions (v24)

Duplicate auto candidates now become `covered_by` `Contribution` rows rather
than plain quarantine: the row is content-addressed, carries the candidate's
evidence id and an evidence-unit locator, and is verified against the evidence
source/hash/unit, candidate, target domain, and name-family compatibility.
The blessed/active target pack is untouched; retracting the target makes the
link inactive through `active_contributions()` while preserving audit history.
Tampered locators or dangling targets fail model verification.

`DomainTrainedSource` now stores a per-source partition status
(`admitted`/`covered_by`/`quarantined`/`refused`/`no_structured_surface`),
counts, named quarantine/refusal causes, and held-out counters. Training
progress emits candidate, auto-accepted, covered_by, and auto-quarantined
events; `rheo model domains --json` includes sources, source status, per-domain
source status, covered_by links, conflicts, and a summary denominator.

Library v24 (`domain-extractor/v24`): 36 analyzed, 13 active domains (7 blessed
+ auto html5/bash/go/rust/ethics/bun), 9 auto candidates / 6 admitted / 3
covered_by (calculus, constitution, wgsl) / 0 auto-quarantined, held-out
561/573, 26 scoped plus 3 covered_by contributions (29 total), 186 candidates,
14 expectations, 20 plans, 2.5 MB domain model, 280 KB / 67 shapes / 221
sections shape model; `model verify` passes; library training ~17 s. Per-book
library statuses: 6 admitted, 3 covered_by, 11 quarantined, 9 refused.


### 12.25 Markup reference adapter and PDF head fix (v25)

`extract_markup_reference_book` supports reference-style markup books without
recipes: element headings are bare lowercase tags followed by a `<tag...>`
syntax line, attributes are `name="..."` definition lines followed by a
capitalized description, and attributes attach to the nearest element section
(`has_attribute`). No prose is stored. `AdmissionEvidence.references` counts
reference entries separately from recipes; detection accepts markup via
recipes >=2 or reference entries >=6 with the same replay/held-out gate.
`derive_head` now skips URLs, edition lines, and bracket suffixes
(`HTML5 Pocket Reference` -> `html5`), so the reference candidate links as
`covered_by html5` rather than creating a spurious `a4`/`fifth` domain.

Library v25 (`domain-extractor/v25`): 36 analyzed, 13 active domains, 10 auto
candidates / 6 admitted / 4 covered_by / 0 auto-quarantined, held-out 598/610;
HTML5 Pocket Reference refs 174, recipes 0, replay 174/174, held-out 37/37 at
10000 bps; HTML5 Cookbook stays markup recipes (95/95); 30 contributions
(26 scoped + 4 covered_by), 187 candidates, 14 expectations, 20 plans, 2.6 MB
domain model, `model verify` passes; training ~17 s.


### 12.26 Inline claims, claim laws, contribution extensions, report hygiene (v26)

Named inline theorem/lemma/proposition/corollary/definition/axiom lines now
lease `TheoryBlock` claims with replayable spans; OpenLogic yields 5 claims and
proof supports, held-out 52/57 (9122 bps), and links as `covered_by
formal_logic` rather than spawning a near-duplicate domain. Explicit claim
blocks emit `asserts(head, claim)` relations and an `asserted_claim` rule
(`asserted_claim(?x, ?y) :- asserts(?x, ?y).`) alongside the anchored
`uses_component` fallback. The contribution ledger adds `uses_term` (shell
option flags in page-language code), `example_instance` (recipe element tags),
and `implements_contract` (function signatures), with unique-target,
schema-kind, same-source exclusion, replay, and retraction inheritance checks.
Sources without structured extraction now report `no_structured_surface` while
preserving legacy quarantine/refusal causes.

Library v26 (`domain-extractor/v26`): 36 analyzed, 13 active domains (7 blessed
+ auto html5/bash/go/rust/ethics/bun), 11 auto candidates / 6 admitted / 5
covered_by (html5-ref, wgsl, calculus, constitution, logic) / 0
auto-quarantined, held-out 650/667, 58 contributions (26 invokes_command, 27
uses_term, 5 covered_by; 53 added + 5 covered_by), 188 candidates, 14
expectations, 20 plans, 2.8 MB domain model, 280 KB / 67 shapes / 221 sections
shape model; per-book 6 admitted, 5 covered_by, 18 no_structured_surface;
`model verify` passes; training ~19 s.


### 12.27 Shared form and domain exploration (v27)

The shape/form learner and domain learner now share exploration in training.
Domain training filters `ShapeModel.sections` by source key and content hash
and passes matching form hints into `ingest_book_with_proposals_and_shape`.
Schema projections record `shape_forms`, and theory extraction scans
shape-marked conditional/rule/law spans not already in theory blocks into
text-free claim units with exact line spans and `asserts` relations. The shape
model remains domain-neutral; hints never admit a domain alone and target packs
are unchanged.

Library v27 (`domain-extractor/v27`): 36 analyzed, 13 active domains, 11 auto
candidates / 6 admitted / 5 covered_by / 0 auto-quarantined, held-out 677/694,
58 contributions (26 invokes_command, 27 uses_term, 5 covered_by), 188
candidates, 14 expectations, 20 plans, 2.8 MB domain model; OpenLogic claims
5 -> 55 (shape_forms 69, held-out 72/77, precision 10000, recall 9350 bps);
Calculus claims 161 -> 178 (shape_forms 262, held-out 95/95, 10000 bps);
`model verify` passes; training ~18 s.


### 12.28 Two-way form/domain evidence flow

`rheo_host::model::absorb_domain_forms` flows domain-discovered generic forms
back into the domain-neutral shape model: admitted evidence units map to
generic form shapes (`definition`, `theorem`, `lemma`, `proposition`,
`corollary`, `axiom`, `rule`, `conditional`, `equation`, `proof`, `claim`,
`reference`, `component`, `command`) with slots, `{"form": ...}` patterns, and
source/hash/line provenance. No domain names, kinds, concepts, or laws enter the
shape model. Absorption normalizes append-only, advances parent/model ids,
updates the shape manifest, is idempotent, and is called by `train domains` and
`train library`; shape train reports include `domain_forms_absorbed`.

Local library result: shape model 67 -> 79 shapes (17 generic schemes, 221
sections, 290 KB); domain model unchanged at 13 active domains, 11 auto
candidates / 6 admitted / 5 covered_by, 677/694 held-out, 58 contributions,
2.8 MB; `model verify` passes. Tests: model 12, domain_induct 21, doc_outline 4,
CLI domain_learning 10, CLI train 10; clippy clean.


### 12.29 Shape schema, surface cues, and support report

`shape_schema.rs` is the single declarative table for shape schemes, typed
slots, and short surface cues; `model.rs` reads it for prose line forms,
conditional/prose cues, and domain-to-shape absorption. `ShapeModel` now records
surface bindings with source hashes (conditional `then`, rule `:-`, equation
`=` etc.) and `support_by_scheme` reports shapes, provenance witnesses,
distinct sources, bindings, and section forms; `rheo model stats` exposes it.
`shape-extractor/v6`. Local library retrain: 82 shapes, 1347 surface bindings,
238 sections, 502 KB; domain model 13 active domains; `model verify` passes.
Held-out/support ranking, generalized relation edges, and retrieval/domain
usefulness wiring remain open in tasks §13.


### 12.30 Shape support ranking gate

Shapes are ranked by witnessed support without discarding single-source
witnesses: `ShapeSupport::Supported` requires at least two distinct provenance
sources, otherwise `SingleSource`. `ShapeModel::ranked_shapes` orders supported
shapes before single-source ones; `support_by_scheme` reports `supported_shapes`
and `single_source_shapes`, and `model show`/`stats` expose the rank. Fixtures
verify multi-source conditional support merges and outranks a single-source
rule; all witnessed shapes remain in the model.


### 12.31 Generalized family relations and shape-cue retrieval (v7)

`generalize_family_shapes` applies the shared LGG law across same-scheme prose
and form shapes (claim/argument/definition/contrast/example/query/conditional/
rule/law/equation), unions parent provenance, and emits witnessed `generalizes`
and `specializes` relations. Contradictions remain refusal receipts
(`counterexample:`) instead of invented edges. `form::shape_cues` and
`shape_cue_attested` expose support-ranked surface cues from multi-source
supported shapes; domain training ranks shape-section hints by form density.
The shape-hint ablation fixture shows theory claim gains with hints on versus
off (OpenLogic 5 -> 55, Calculus 161 -> 178 in v27).

Local shape model (`shape-extractor/v7`): 115 shapes, 1,347 surface bindings,
247 relations (115 binds_surface, 66 generalizes, 66 specializes), 238
sections, 652 KB; domain model 13 active domains; `model verify` passes.


### 12.32 Canonical term ledger slice (v28)

`DomainModel.terms` now stores content-addressed canonical terms built from
active non-retracted domains: canonical name/id, observed singular/plural
aliases, kind (or `conflict` with explicit kind->domain map), domain ids,
source keys, and distinct-source support. `normalize` rebuilds the ledger,
`verify` rejects stale/tampered or malformed entries, and `model domains --json`
exposes `terms`/`term_conflicts`. `domain-extractor/v28`. Shape-slot linkage,
claim fingerprints, conflict receipts, and evidence-overlap covered_by remain
open slices of §1.


Stale-manifest reanalysis now preserves existing auto domains when their
candidate id is unchanged, fixing a replay failure when the extractor version
advances over an existing domain model. Fixture covers reanalysis and keeps the
domain active.


### 12.33 Claim/rule fingerprint ledger (v29)

`DomainModel.fingerprints` records explicit claims, rules, and equations from
active domains: content-addressed identity over `(kind, normalized template,
canonical slots)`, distinct-source support, source/domain ids, and exact
`ClaimSpan` source/hash/locator witnesses. Rule/equation formulas normalize
whitespace and rename variables in first-appearance order (`?x`, `?y`, `?z`,
...). Explicit claim units map to canonical `claim(name)`, `rule(name)`, and
`equation(name)` templates; ground facts map to `pred(args)`. `verify` rebuilds
the ledger and rejects stale/tampered rows. A two-book fixture proves shared
support and exact spans. `model domains --json` exposes fingerprints and
summary counts.

Stale-manifest reanalysis now preserves existing satisfaction pointers when
two same-schema books promote under the shared auto expectation, fixing a
replay failure exposed by the two-book fixture.

Local v29 library model: 13 active domains, 262 fingerprints (248 claims, 14
rules, 1 multi-source rule), 286 spans, 1,280 terms.


### 12.34 Conflict and consistency receipts (v30)

`DomainModel.conflict_receipts` records content-addressed named receipts for
term kind conflicts, alias collisions, contradictory claim/rule polarity
(`claim(not_x)` vs `claim(x)`, `not_holds(?x) :- body` vs `holds(?x) :- body`),
and refused/quarantined candidate conflicts with witnesses and exact spans.
Cross-domain polysemy stays active as `action: record` receipts instead of
silently retracting legitimate scoped domains; candidate contradictions route
through `candidate_contradiction` and become `counterexample:contradiction:*`
refusals with `action: refuse` receipts. Verify replays the receipt ledger.
Local v30 library model: 13 active domains, 262 fingerprints, 1,280 terms, 21
term-kind receipts (16 KB growth); `model verify` passes.


### 12.35 Evidence-overlap duplicate resolution (v31)

`evidence_overlap` measures shared canonical concepts and candidate claim
fingerprints against active domains under the same schema family. Exact and
similar name checks run first; otherwise a duplicate requires >=3 shared terms
or >=2 shared claims at >=50% Jaccard. `covered_by` contributions now carry a
content-addressed `witness` (`name_exact`, `name_similar`, or
`evidence_overlap:schema=...;terms=a/b;claims=c/d`); `verify` recomputes
evidence overlap and evidence-locator support, so dissimilar-name duplicates
link without overwriting gold and tampered witnesses fail. Local v31 library
model keeps 13 domains, 262 fingerprints, 1,280 terms, 21 receipts, 58
contributions (5 `covered_by`: 3 exact names, 2 similar names); `model verify`
passes.


### 12.36 Canonical ledger reporting wiring (v31)

`DomainModel::ledger_stats` exposes term/fingerprint support histograms,
fingerprint kinds/spans, receipt kinds/actions, active contributions, and
`covered_by` witness partitions. `model domains --json` includes the ledger;
`model verify --json` reports ledger counts; `model stats` supports shape-only
or domain-only dirs and publishes `domain.ledger` in JSON plus a ledger line
in text; `train domains`/`train library` reports include `ledger` and print it
in human output. Deterministic fresh-dir replay and candidate quarantine
receipt fixtures close §1. Local v31 model: 13 domains, 1,280 terms (35
multi-source, 21 conflicts), 262 fingerprints (1 multi-source, 248 claim, 14
rule, 286 spans), 21 receipts, 58 active contributions (5 covered_by: 3
name_exact, 2 name_similar).


### 12.37 Model-guided exploration and usefulness loop (v32)

`explore` adds deterministic curiosity scoring over sources and sections,
curiosity-ordered training, text-free hypothesis proposals from explicit
blocks/line forms, a held-out/counterexample gate, and named usefulness
ablations. Novel proposals route through the existing structured extractor and
are kept only when extraction stays admitted with no held-out precision/recall
regression; rejected proposals leave extraction unchanged. `DomainTrainReport`
carries the exploration table plus per-scheme held-out precision/recall, and
the CLI streams decisions and prints the table. Two-way exchange records
persist in the domain/shape manifests and `model domains --json` exposes the
combined ledger.

Local v32 trial: 36 sources ordered; 64 hypotheses, 12 accepted (corroborated
extracted), 52 rejected (26 held-out precision 0 bps, 24 unseen, 2 recall 2600
bps); held-out checked 2027/matched 902; 8 shape-hints exchanges; ablations
domain claim extraction useful 2/neutral 6 (OpenLogic +50, Calculus +17),
schema routing useful 8, form retrieval useful 8/witness-only 5, proof
derivation neutral 2; per-scheme held-out: language 200/202, logic 212/227,
markup 132/132, mathematics 95/95, shell 33/33, law 5/5. `model verify` passes.


### 12.38 Shared learning ledger core (§3.1–3.3 slice)

`rheo_host::ledger::LearningLedger` now persists
`learning-ledger.rheom` atomically with content-addressed events chained by
parent id. Event kinds are `observe` (evidence summaries), `propose`/`judge`
(hypotheses), `conflict` (named receipts), `exchange` (two-way teaching), and
`ablation` (usefulness deltas); `ledger_id` hashes the whole chain. `append_once`
keeps repeated runs idempotent, and `verify` rejects tampering, reordering, or
dropping an event. Domain training emits all six kinds where available and
projects `DomainManifest.exchanges` from `Exchange` events; shape absorption
emits `domain-model -> shape-model` exchanges and projects its manifest from the
chain. `model ledger --json`, `model verify --json`, and `model domains --json`
expose the chain; `learn::atomic_save` provides single-file atomic writes.

Local library migration: 45 ledger events (21 conflicts, 15 ablations, 9
exchanges), 68 KB, `ledger_id=ledger_0ad61556aee46552`, `model verify` passes.
Fresh-dir fixture proves equal training runs yield byte-identical ledger
ids/events and tampering fails. Full fold/replay, cache-on-ledger, and remaining
shape writes stay open in tasks §3.


### 12.39 Full library ledger trial and projection checks (§3.3–3.6 slice)

Shape and domain cache hits now require the source's ledger observation event.
Shape training emits one `Observe` per source (`shape-model`, schema `shape`)
and projects manifests from the ledger; domain training emits one `Observe` per
processed source (including prose/refused summary), `Propose`/`Judge` for
hypotheses, exchanges, ablations, and conflicts. `ablate_shape_hints_from_baseline`
reuses baseline evidence and runs only the off counterfactual. Ledger projection
checks verify manifest exchange projections, source observation event links,
and conflict receipt presence; `model verify` enforces them.

Local v33 library trial: shape 29/29 analyzed, domain 36/36 analyzed; ledger
`ledger_ff783901ce560f44` has 265 events (65 observe, 64 propose, 64 judge, 34
ablation, 21 conflict, 17 exchange), 207 KB; shape model 141 shapes (fixing
family LGG to skip already-generalized parents prevents further growth),
domain 13 active domains; repeated cached run skipped all 29/36 sources with
unchanged ledger id. Full model-id fold and removal of legacy side fields remain
open.


### 12.40 User-testing pass (prose, code, ledger)

Scratch CLI trial on two theory books + one Rust file exposed a duplicate
extraction path: structured books also ran prose `extract_guided`, adding a
refused `domain` candidate per source and inflating candidate counts. Fixed by
making structured ingestion authoritative and calling `extract_guided` only as
a fallback when no structured book is returned; regression test asserts 2
sources -> 2 candidates, 0 refused. Ledger tamper check rejects with
`ledger_id hash mismatch`. Open findings recorded in tasks.md: domain answers
shadowed by nonempty library, bare `ask` positional parser with empty library,
partial ledger recovery leaving shape manifest event refs dangling, and code
shape/check-output noise (operation shapes with no surface cues/sections).


### 12.41 User-testing fixes and clean rebuild

Second user-testing pass found two ordering/extraction defects:

1. Structured theory books also ran `extract_guided`, adding a refused
   `domain` candidate per source. Structured ingest is now authoritative and
   `extract_guided` is fallback only; scratch alpha/beta reports 2 sources ->
   2 candidates, 0 refused; clean library candidates drop 188 -> 61.
2. Curiosity ordering ran before blessed seed domains, so `logic` and
   `constitution` promoted before blessed `formal_logic`/
   `constitutional_law` existed (15 domains vs 13). Blessed inputs now process
   first, then curiosity-ordered library inputs; regression test asserts the
   first SourceStarted is `blessed:`. Clean rebuild returns 13 domains, 6 auto
   admitted, 5 covered_by.

Clean local state: 13 domains, 111 shapes, 61 candidates, ledger
`ledger_ec9a87b6776948f5` with 347 events (329 KB), all manifest source rows
event-backed; repeated cached train library skips 29 shape / 36 domain sources
with unchanged ledger id. Open findings remain in tasks.md (domain answer
shadowed by library, bare ask parser with empty library, partial ledger
recovery, code shape/check noise).


### 12.42 Resolving user-testing findings

All four open findings are resolved:

- `--model-only` on `ask` routes a bare question to `domain-model.rheom` even
  with a nonempty library; unmatched keeps a named `model_unmatched` refusal
  and a source path is refused. Library priority is unchanged without the flag.
- Bare `ask` sentence-like positionals route as questions even with an empty
  library (`no source named`, not `ask requires a question`).
- `ledger::repair_shape_manifest` reconstructs shape observations from manifest
  rows and re-projects exchanges; `ledger::repair_domain_projection` migrates
  domain exchanges, clears stale domain event ids for re-observation, and
  appends conflict receipts. Domain training repairs shape projections and
  shape training/absorption repairs domain projections; ledger-deletion
  recovery works from either side.
- `rheo_code::code_reader::function_line_range` narrows named-check model
  matches to the selected body; code operation shapes attach declaration
  surface cues (`fn`/`func`/`def`/`function`) and code model stats record the
  bindings. Named check prints only the selected function's operation line.

Fixtures cover model-only shadowing, parser routing, stale manifest repair,
and code operation surface cues. Clean local model remains 13 domains / 111
shapes / ledger 347 events with `model verify` passing.


### 12.43 Continued user testing: retraction verification and ledger events

Retracting a domain that had an evidence-overlap `covered_by` contribution
failed `model verify`: `evidence_overlap` recomputed target claims through the
active ledger, which excluded the newly retracted target. Target claim entries
now come directly from the target domain/evidence, so the historical witness
still verifies after retraction; active contributions remain filtered. Manual
retraction now also appends a `Retract` ledger event (`model ledger` exposes
`retractions`), and `verify_domain_projection` checks retractions alongside
exchanges/observations/conflicts. Scratch CLI retract passes `model verify`
with 37 ledger events (`retract: 1`).


### 12.44 Unified finding graph (tasks §4.1–4.6)

`rheo_host::finding::Finding` projects 1,542 canonical findings over the local
domain model: 1,280 term findings, 248 claim findings, 14 rule findings;
1,521 admitted and 21 conflicted; 2,094 exact spans. `DomainModel::findings`/
`lookup_findings` resolve canonical phrases/aliases; `model findings [QUERY]`
and `match_source_shapes` style code projection (`model findings --code FILE`)
expose them. `attach_library_spans` attaches one exact library line span per
document with source hash and recomputed support; `discover_shape_finding`
routes supported forms with strong cues only; `form_efficacy` ranks forms
(useful/router_only/witness_only) and `form_passes_pareto` gates admission.
`ask` policy flags (`--model-only`, `--library-only`, default) use the finding
resolver for model answers, return finding/contract answers for non-term
findings, refuse conflicts (`finding_conflict`), attach library spans, and
record unresolved model queries as text-free `Unresolved` ledger events.
Fixtures cover query resolution, library spans, policy shadowing, shape
discovery, code findings, form efficacy, and unresolved capture.

### 12.45 Library trial and simplification (tasks §4.7)

Trial on 29 library docs plus repo code: top-1 canonical query
`what is Clifford algebra?` resolves to term `clifford_algebra` with 1 model
span; `what is a function?` exposes a conflict finding; unknown
`what is missingtermxyz?` refuses `model_unmatched` and records unresolved
event; code findings for `ledger.rs` = 34 (31 operation contracts, 3 documented
contracts, all admitted). Ablations: form efficacy 1 useful (claim), 12
router_only, 4 witness_only; 21 conflicted terms refused; model-only answers
~0.7–2.4 s vs library ~2.9–3.2 s; sizes shape 0.67 MB, domain 3.38 MB, ledger
5.36 MB. Duplicate extraction and separate projection/report surfaces were
removed or folded; all tasks §1–§4 are complete.
