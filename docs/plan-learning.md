# Plan learning — a universal shape model for Rheo

**Status:** Proposed (2026-12-14). No implementation yet.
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
