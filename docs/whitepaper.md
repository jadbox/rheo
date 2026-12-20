# Rheo — The Language Derivation Engine (LDE)

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Deduction unfolds ($\sqcap$); equivalence relates shadows ($\equiv$);
> anti-unification enfolds ($\sqcup$); abduction probes the boundary ($\Delta$).
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains. A compaction is the smallest set of distinctions from which the
> rest is derived, and remains valid only while every witness still stands.

**Rheo is a Language Derivation Engine (LDE).** It is a partial function from a
prompt to a checked answer over one attested complex of prose and code:

```text
A(prompt) = (answer, support, status)
```

The prompt compiles to a goal. The engine observes, verifies, compacts,
summarizes, heals, or generates over the complex. `answer` is a projection of
that work, `support` is the spans and premises, and `status` is the claim's
provenance: `proved`, `supported`, `hypothetical`, or `refused`. The wire
envelope has its own status (`ok`, `unknown`, `refused`); a contradiction is a
`reason_code` with exit `2` (decision 0215). It predicts the derivation, not
the token. No language model is in the answer path.

The thesis in five words: **form, provenance, witness, refusal, movement.**

---

## 1. The premise

A language model is a statistical function from a prompt to a likely
continuation. Its authority is a training distribution; its failure is fluent
confabulation. An LDE is a partial function from a prompt to a **checked**
answer. Its authority is the source; its failure is a named refusal. A model
may propose, but it is outside the proof.

The difference is not that Rheo has a smaller model. It is that Rheo changes
the unit of work. The unit is not the next token; it is the next **claim** and
the next **derivation**. A document is read into one complex of distinctions,
laws, spans, intervals, and proofs. A question is a projection of that complex.
A change is a proposal against it, admitted only by a witness.

This stance is **form over magnitude**.

- Repetition is not truth: a claim attested five hundred times is one atom with
  five hundred spans.
- Identity is provenance, not type: the engine branches on schema, relation,
  interval, and tier, never on an entity's name, a file's language, or a
  document's genre.
- Two names are one entity only through attested token containment — one token
  sequence contained in the other with both starting at the same head — never
  string similarity or an embedding.
- Observation never upgrades; an inference is labelled; a missing link
  abstains rather than guesses.

The engine is CPU-only and executes no process. The CLI is the impure boundary
that reads sources, proposes plans, runs commands in a sandbox, and observes
effects; the proof itself remains reproducible from the complex.

## 2. Position: what an LDE uniquely composes

An LDE is not a better LLM, a proof solver, or an NLP pipeline. It is the layer
that these technologies do not provide on their own: **source-attested
observation, lawful derivation, shared prose/code representation, witness-gated
change, and text-free active learning in one order.**

| Neighbour | Its unit and authority | What it does well | Where it stops |
|---|---|---|---|
| **LLM** | token; parametric distribution | breadth, fluency, plausible proposals | no source span, no proof, no refusal, no deterministic change gate; confabulates |
| **Proof solver / SMT / Datalog / Prolog / ASP** | formula; formal axioms | exact inference, satisfiability, closure | assumes the formalization; no natural-source observation, spans, tiers, compaction, prose/code bridge, or change witness |
| **NLP / IR / RAG / IE pipeline** | token/document; statistical extraction or ranking | scale, recall, summaries, search | no exact derivation, no two-citation contradiction proof, no shared code/prose `Spec`, no gated mutation |
| **Compiler / linter / static analysis** | syntax tree and types; language rules | exact local checks, diagnostics, guarantees | language-bound, affects source text locally, no uniform discourse/code complex, no model-proposed change admitted against a goal |
| **Rheo (LDE)** | claim/derivation; attested source + proof + witness | cited answer or named refusal, bidirectional prose/code, witness-gated change, active-information learning | exact only within its declared fragment; refuses outside it; not a general reasoner |

The unique square is the intersection of five commitments:

1. **Observation is explicit and thin.** Prose and code are read by adapters
   into one complex; unparsed input is kept and labelled, never paraphrased
   into a fact. No embeddings or string similarity sit in the answer path.
2. **Inference is lawful and checkable.** A Datalog/complex closure, a
   proof-producing e-graph, anti-unification, and abduction share one order.
   A proof can be replayed without re-running the engine.
3. **Prose and code share one representation.** `Spec`/`Effect`/`Span` and
   `CoreIR`/`FormSpec` name the same operation in a sentence and a body.
4. **Change is a proposal with a witness.** The model may propose a diff; a
   `ChangePlan` admits it only through a covering test, a red-before, and a
   receipt. The goal is the authority.
5. **Learning is symbolic movement, not parameter storage.** Shapes, domains,
   and forms are text-free projections of an append-only learning ledger;
   active-information receipts mark what actually changed an output; feedback
   revises forms and their dependents.

Each neighbouring technology remains useful. LLMs propose; solvers act as
differential oracles; NLP and retrieval supply candidate material; compilers
and test suites are the oracles for code. Rheo is the accountable composition
layer among them.

## 3. Philosophy

Rheo inherits a process ontology from Bohm and Hiley and turns it into
engineering constraints.

1. **Process before objects.** A thing is a stable pattern of activity, not a
   substance behind it. A document, function, plan, and test are temporary
   explications of a continuing movement.
2. **Implicate and explicate order.** The complex is the generative whole;
   prose, code, plans, tests, and answers are explicate projections. The
   universe of the engine is not a collection of independent rows.
3. **Active information is a form that directs a larger activity.** A small
   organization — a learned shape, law, or template — organizes planning,
   generation, retrieval, or verification. A higher connector is active only
   when applying it changes emitted work — a generated plan and
   `order_contract`, the actual answer envelope, or the real `TestReport`
   digest — otherwise it is advisory and says so. A receipt-only re-binding is
   not active.
4. **The holomovement is the one movement of enfoldment and unfoldment.** Form
   and domain are two projections of one re-enfoldable ledger, not two stores
   joined by a sync hook. Every answer, document edit, code change, repair, and
   generation records one outcome with its witness in that ledger; a compound
   request is one bounded reflection whose steps share one transaction and roll
   back as one movement; lower-level outcomes feed back to revise higher forms;
   a change in one insight re-enfolds every surface.
5. **Form, not magnitude.** Counts of tokens or repeats do not add truth. The
   smallest distinct set that preserves the closure or contract is stronger
   than a larger redundant set.
6. **Limited mirrors.** Every form, law, and model is a bounded mirror. It
   declares its scope, omissions, and revision triggers; a counterexample
   forces refusal or revision, never silent generalization by resemblance.
7. **Order is similar differences and different similarities.** Form, term,
   and rule distinctions lower to one grid; one join law folds them; contacts
   form a structure of orders. The highest connector covers the most with a
   non-vacuous core; incomparable maxima are a frontier, omitted members are
   named, and body and scope differences are preserved. A connector is itself
   a distinction, so the hierarchy of orders is open-ended; an explicit engine
   bound refuses by name. Active information decides which forms do work: a
   form is causal only when its counterfactual changes the artifact
   projection, never by coverage or confidence.
8. **Soundness before features.** A smaller exact fragment beats a larger one
   that guesses. A missing link is `Unknown`; a malformed one is `Refused`. An
   `Unknown` names the missing witness and, at a conversational boundary, asks
   for the covering document rather than borrowing an unattested answer.
9. **One authority; views only.** The field movement is the only write
   authority. Every semantic IR—`Spec`, `CoreIR`, `Complex`, `ProofGraph`,
   `FeatureSpec`, `ProgramPlan`, `TestPlan`, `Outcome`, `DiscourseGraph`,
   `FieldReport`, and `CrossLedger`—is a limited projection with a canonical
   key, scope, omissions, and a round-trip replay. A second mutable store or a
   manual sync hook is a design defect, not an implementation detail.
10. **Whole-context reading.** A local boundary is not settled before the
    whole attested complex has spoken. Readers propose candidate cuts into the
    field; whole-document, cross-surface, and cross-act context resolves a
    unique consistent reading, or leaves a named frontier or refusal. Context
    is a constraint of the field, not a larger local cue table.
11. **Orders of orders participate two ways.** Higher forms, laws, strategies,
    tactics, and oracles constrain lower levels; verified lower outcomes
    retract or revise higher ones through the same movement. The hierarchy is
    open-ended with an explicit fuel cap and named refusal, never a Cartesian
    tower of independent mechanisms.

The physics is an inspiration and a discipline, not a claim that the engine is
a quantum theory. The checkable law is the witness.

## 4. The contract and the six acts

The engine answers in one shape, whatever the act:

- **Every claim is a clause with a span.** A fact is a distinction; repetition
  is not truth.
- **Every inference is labelled.** `Observed`, `Inferred`, `Predicted`,
  `Hypothesized`, `Hypothetical`, `Unknown`. Observation never upgrades.
- **Every act carries a witness.** A proof, a two-citation receipt, a re-read
  ledger diff of zero, a green suite, a compiled differential, or an oracle
  verdict. An act without a witness is refused.
- **The support is part of the answer.** An answer without support is a
  hypothesis the caller may reject.
- **A prompt outside the declared domain is a refusal.** The engine does not
  guess to be helpful.

### The six acts

| Act | The question | The operation | The witness | The refusal |
|---|---|---|---|---|
| **Observe** | What does the source say? | Read prose, code, forms, and direct prompts into one complex of claims, frames, laws, events, definitions, arguments, and spans. | Every clause has a span; unparsed input is kept and labelled. | A sentence outside the fragment is `Unknown`, never paraphrased into a fact. |
| **Verify** | Is it consistent and supported? | Contracts, contradictions, certificates, reference oracles, frame packs, surface ledgers, test plans. | A two-citation receipt, a checked proof, a green oracle, a matched case. | A claim without support is refused; a finding cites both sides. |
| **Compact** | What is the smallest set of distinctions? | Span cuts, duplicate cuts, proof-carrying cuts, condensation, certified folds. | The re-read ledger diff of zero, or the suite and the oracle. | A cut without a witness is refused. |
| **Summarize** | What is the essential form? | The reading render, the essence, the discourse assembly. | Exact spans; the summary is a labelled lossy projection, not the invariance witness. | A paraphrase or an invented quote is refused; a summary is never called sound. |
| **Heal** | What is the minimal repair? | Lint fix, drift repair, red→green, revert on red, bounded re-emission. | The covering test red before and green after; the suite; the replay. | A fix without a test is refused. |
| **Generate** | What body realizes the spec? | Feature document/prompt → reviewed `FeatureSpec` → `ProgramPlan` → deterministic generator → cited `Generate`/`Update` rows; `TestPlan` → report. | A cited `FeatureSpec`, `Change` row, active-information graph, test plan/report, oracle, and suite; a paired `Spec`/`Body` key for value laws. | A generator that invents a body, deletes code, overwrites a file, guesses an ambiguous requirement, or skips a missing tool is refused. |

The acts are not a pipeline. A query may observe and verify in one pass; a
repair may compact and generate; a summary may observe and assemble. One
complex, many projections.

## 5. Architecture at a glance

```text
             sources: prose · code · forms · prompt · image/clip
                                  │
              thin observation & admission adapters
              (reader · discourse · frames · adapters · plugins)
                                  │
                                  ▼
   one attested complex: terms · facts · equivalences · rules · proofs
                         spans · intervals · tiers · CoreIR/Spec/Body
                       │                    │                 │
        deduction / equivalence     one distinction grid    witness gate
        (Datalog · e-graph ·        and one join law       (ProjectSession ·
         anti-unification ·         (FormSpec · CoreIR ·    OracleSpec ·
         abduction)                  Rule; highest ·       TestPlan/Report ·
                                    lattice · fuel cap)    ChangePlan · receipt)
                       │                    │                 │
                       └──────────┬─────────┘                 │
                                  ▼                           │
     discourse · contract · form catalog · order-lattice      │
     projection · plan · test · answer projections             │
                                  │                           ▼
                  CLI · MCP · OpenAI service · library · trace
```

**The order core (`rheo-reason::order`, `higher_form`, `holomovement`).**

- **One distinction grid.** `FormSpec`, `CoreIR`, and `Rule` lower to
  `DistinctionGrid`: a rooted, prefix-closed tree of `path -> (label,
  contact)` with chain-keyed atoms. An adapter supplies only the n-ary join,
  the exact unfold, and its form grid; the order law owns selection,
  verification, refusal, and structure.
- **One join law and one lattice.** `order::highest` computes maximal contact
  supports exactly and returns `Found`, `Frontier`, or a named `Refusal`
  (`NoCommonForm`, `NotConnected`, `Conflict`, `FuelExhausted`, `Lossy`,
  `MalformedGrid`). `order::build_lattice` adds leaves, verified connectors,
  cover edges, levels, and one digest. Every connector names `uncovered`
  members; no omission is silent.
- **Body and scope are lifted, not copied.** `BodySkeleton` generalizes
  `FormBody` position-wise into common parts plus explicit body variables;
  unfold reconstructs each parent body exactly. Scope intersection unions
  exclusions and combines falsifiers; an exclusion naming another parent is a
  named `ScopeConflict` and the order refuses it.
- **Orders are open-ended with a named cap.** `HigherForm` implements
  `Distinction` over its common-core grid; `HigherOrderForm` (level 2, 3, …)
  joins same-level children and records differences-of-differences. Joining
  beyond `MAX_ORDER_LEVEL` refuses as `FuelExhausted`. A second-order node
  requires its child connectors, so feedback retracts through the hierarchy.
- **Active information is a counterfactual.** `order_plan::apply_connector`
  emits a replayable `order_contract(program,<connector>)` Horn law into the
  plan's learned contributions and compares `plan_output_digest` (plan
  fingerprint + generated replay contract); a changed digest is `causal`, an
  unchanged or inapplicable connector is `advisory`. `apply_active_order` does
  this inside normal generation, so generated code and its tests carry the
  active contract. `form_order` builds the actual `rheo_effect::Envelope` and
  digest for answer consumers and runs the real `TestPlan` through
  `TestRunner` for the `TestReport` digest of test consumers; no consumer is
  `not_selected`.
- **One query surface.** `rheo_host::form_order::connect_report` projects the
  snapshot catalog and optional consumer into one report; CLI `rheo model
  connect` and MCP `rheo_connect` share it.
- **Cross-IR bridge.** `cross_order::CrossMember` lowers a prose `Spec`/`Effect`
  (through `body_from_spec().lower()` plus effect atoms) and a Rust `CoreIR`
  body to the same rooted grid; the one order law finds their common
  `CrossForm`, unfolds both by key, and refuses unrelated pairs.
- **Bounded higher-order projection.** `higher_orders_of_catalog` joins local
  provenance orders level by level up to `MAX_ORDER_LEVEL`; the
  `higher-orders` holon layer joins `order-lattice` in the unified
  `rheo-holomovement/v3` digest and re-enfolds derived higher-order
  `Distinction` events with tier replay.

**The layers and their owners.**

- **Pure engine (`rheo-reason`, `rheo-core`).** The complex, proof DAG,
  closure, equivalence, forms, induction, active-information laws, and shape
  schemas. No filesystem or process dependencies enter `rheo-core` or
  `rheo-reason`.
- **Observation (`rheo-read`, `rheo-read-plugins`, `rheo-prose-audit`).**
  Prose reader, discourse graph, clause frames, frame packs, library/source
  certificates. The reader core has no application plugin dependency;
  `rheo-read-plugins` owns math/formality composition. `rheo-read` does not build the LSP or bash clients.
- **Code and construction (`rheo-code`, `rheo-build`, language adapters,
  `rheo-rust`, `rheo-wsgl`, `rheo-ts`, `rheo-py`, `rheo-go`).** Lexers, block
  splitters, contract projectors, `ProgramPlan`/`TestPlan` IR, and
  construction. Adapters own syntax; the law lives upward.
- **Host and learning (`rheo-host`).** Filesystem, documents, PDF/OCR, session
  snapshots, model/form/domain compilation, learning ledger, test runner,
  change plans, oracle witnesses, and service support. It re-exports pure laws
  from `rheo-core`.
- **Libraries and surfaces (`rheo-library`, `rheo-effect`, `rheo-serve`,
  `rheo-cli`, `rheo-tool`, `plugin-*`).** The library ledger, the one envelope,
  the OpenAI/MCP service, the CLI composition root, the operation registry, and
  capability plugins.

**Stores are classified by authority.** Evidence and learning ledgers are
authoritative history (reasoner evidence, `learning-ledger.rheom`, models and
manifests, form admissions). Caches and indexes are disposable projections
(reader ledgers, library BM25 index, compiled snapshots, the order lattice and
`order-lattice` holon layer). Session logs, clarify history, traces, and soft
facts are never answer authorities. A cache may be deleted at any time; an
answer that cited it must rebuild or refuse.

### The V9 integration law — one movement, views only

The V9 integration law is not another subsystem; it is the removal of the
remaining parallel authorities. One `Field` movement of `Observe`, `Admit`,
`Enfold`, and `Retract`—with typed query, intervention, verification, and
feedback records carried as field cells—is the sole write authority. `Spec`,
`CoreIR`, `Complex`, `ProofGraph`, `FeatureSpec`, `Obligations`, `Closure`,
`DiscourseGraph`, `FieldReport`, `MovementField`, and `AnswerEnvelope` are
checked projections with canonical keys, scope/omission metadata, and
round-trip replay; `ProgramPlan`, `TestPlan`, and `CrossLedger` are forward
generated projections pinned by digest and activity receipts, not second
mutable stores. Caches are disposable indexes. Retraction cascades through
premise/requires edges in the field; a view that disagrees with replay refuses
as stale. No subsystem keeps a private fact or outcome store or requires a
manual sync hook.

1. **One order of orders.** Every semantic carrier lowers to one
   `DistinctionGrid`: clauses, effects, body nodes, obligations, acceptance,
   plans, tests, backend capabilities, rules, strategies, and oracles. Adapters
   own lexing, lowering, and unfolding; mechanism choices are forms joined
   through `order::highest`. Higher forms constrain lower ones and verified
   lower failures retract higher ones through the same movement; the level cap
   refuses by name.
2. **Whole-context reading.** Every reader proposes candidate cuts into the
   field with span, polarity, tier, guard, scope, and attestation; resolution is
   global consistency and order over the whole attested complex (prose, code,
   tests, prior queries), not a sequential local commit. A unique consistent
   reading wins; an unresolved frontier or missing link remains a named refusal
   or `Unknown`.
3. **Active information is the only causal criterion.** A law, form, connector,
   backend, or strategy is causal only when its counterfactual changes a real
   projection digest (answer envelope, proof, plan, code, or test report); no
   confidence score, coverage count, or keyword priority overrides a
   contradiction or an advisory form.
4. **One intervention loop.** Observe → enfold/cut → derive/join → unfold →
   verify/intervene → record witness/retract/re-enfold is the one movement
   behind all six acts. `ChangePlan`, `TestReport`, codegen, repair,
   compaction, and feedback are projections and events of that loop, not
   separate pipelines.

## 6. One complex and its engine

```text
C = (T, F, E, R, ∂)

T : terms             0-cells   typed constants and bounded CoreIR terms
F : facts             1-cells   oriented, signed, interval-labelled distinctions
E : equivalences      quotient  proof-producing congruence e-classes
R : derivations       2-cells   Horn rules, guarded rewrites, and LGG folds
∂ : boundary          proof DAG premises and conclusion of each step
```

| Object | Meaning |
|---|---|
| `Term` / `CoreIR` | A typed constant, `?variable`, or bounded algebraic term. |
| `Span` | A source label plus first-appearance order. |
| `Interval` | `[start, end)` over span order; an open end means onward. |
| `Atom` | Predicate, argument terms, and sign. |
| `FactSupport` | Tier, source spans, and validity intervals. |
| `ProofNode` | Atom or equivalence, support, interval, and tier. |
| `Answer` | `Proven`, `Unknown`, or `Contradiction`. |

A fact is an oriented distinction. A rule application is a proof node whose
boundary is its premises and conclusion. A proof is a sub-DAG bounded by the
query and the asserted facts. A contradiction is a fact and its negation on the
same interval; the two proof DAGs are the certificate. The **discourse circuit**
is the span-ordered sequence of clauses; the **proof DAG** is its dependency
closure. They are two readings of one state, not stores to keep in sync.

**Every solver is a tactic over the field.** Datalog closure, e-graph
equivalence, LGG, abduction, tableau/model-pair, prose chain closure, and code
contract projection emit the same support, proof step, witness, and retraction
records. A solver may keep its own search strategy and bounded fragment, but no
private fact store or private answer ontology. The field records which tactic
produced a step; a failed or retracted witness cascades through the shared
complex. Prose closure, discourse relations, document fields, code obligations,
and the answer envelope are round-tripping field views; a plan or test is a
forward projection with its active-information receipt.

**Four operations on one lattice.**

| Operation | Role | Refusal |
|---|---|---|
| **Deduction** (Datalog/unification) | Unfolds consequences, proves obligations, detects contradictions. | A rule outside the fragment, or an unproved obligation. |
| **Equivalence** (proof-producing e-graph) | Holds lawful realizations in one e-class; joins Datalog in one fixpoint. | A rewrite without its obligations, or a failed congruence proof. |
| **Generalization** (anti-unification/LGG) | Finds the least general abstraction across terms, forms, or clauses. | A net-negative distinction reduction. |
| **Abduction** (branch inquiry) | Finds a minimal missing premise, or a typed question/probe. | An assumption above `Hypothetical`. |

**The fragment.** v0.1 is function-free, range-restricted Datalog with spans
and intervals: constants and `?variables` only; every head variable appears in
a positive body literal; every fact and rule carries a span; derived intervals
are premise intersections; strong negation in facts is explicit contradiction
evidence; stratified negation-as-failure is allowed only over a declared
`closed p/n.` predicate graph; no negative heads, equality axioms, defaults, or
aggregates. Bounded-depth `CoreIR` terms and Horn-guarded congruence axioms
extend the same complex under deterministic depth, node, and fuel caps. A rule
outside the fragment is refused, not interpreted.

**Why Datalog.** The engine needs five properties at once: an exact finite
closure, provenance per derivation, retraction, a checkable proof, and a
deterministic target. Datalog supplies all five without a search-order or
solver-dependent answer. The materialized closure **is** the query table.
The table is the query path. A ground query is a lookup; an open atom is an
indexed scan. BM25/BFS are retrieval controls outside the proof, never answer
evidence. Prolog and SMT remain differential oracles, not runtimes. **Accepted
costs:** no nested terms, defaults, aggregates, equality axioms, or negative
heads; events are reified; counts and exact arithmetic live in declared
plugins whose rows remain the proof.

**The two projections.** The symbolic stratum is `Q = 0`: an incidence/exterior
algebra over the term complex, where negation is orientation, proof is chain,
and compaction is canonical identity. The geometric reading is `Q = g`:
`Cl(V, g) / PGA` over region/frame vectors, active only when a scene supplies a
metric. Both are Clifford constructions over different data, not two
ontologies. The boundary forbids spider fusion on propositions, groupoid
composition for entailment, PGA meet/join for syntactic unification, and a
Clifford type on the default path.

**One shared effect/contract IR.** `Spec` is ordered effects with every
source-shape field and no span; `Body` is its lowered realization; `CoreIR`
lowers bodies to eight primitives — `Atom`, `App`, `Let`, `Branch`, `Fold`,
`Loop`, `Seq`, `Law`. A claim, an effect, a contract, a span, and a fold are
the same object in prose and code. A prose claim and a code body are the same
operation iff their keys are equal. A paired fixture is the proof; a known
difference is a named gap, never a skip.

**Adapter thinness.** An adapter owns syntax: lexing, block structure, and the
surface-to-clause table. A branch that reads one idiom as a mechanism is a
misplaced law; a branch that names a spelling is a table row. A new language is
a lexer, a block splitter, and a statement table, not a second reader.

**Reasoner laws.** Closure is semi-naive delta evaluation with predicate and
argument indexes; strata are ordered and negative cycles refuse. Query is a
lookup or indexed scan over the closure. Retraction removes observed support,
walks affected predicates, and rederives to a local fixpoint; unaffected
proofs are retained. A branch is a `Hypothetical` delta; a consequence under an
assumption is `Hypothetical`, never `Observed`. Determinism is structural:
atoms and rules are content-addressed; node hashes are sorted; insertion order
and numeric ids do not change the proof hash. The answer is `Proven`, `Unknown`
with the missing premise, or `Contradiction` with both proof roots.

## 7. Observation: prose, code, and direct answers

**The translator is separate and measured.** Surface text maps to clauses
through an explicit lexicon; there is no string similarity, stemming, or
embedding fallback. It returns a mapped sentence, another law may read it as a
clause, or it refuses. Every clause carries a span. A multi-clause sentence
yields one clause parse per clause: the clause is the comparison and
certificate span; the sentence is the citation. A comma before `and` is a
boundary only when both sides carry a verb; a noun that is also a verb is not
finite without an auxiliary or inflection.

**V9 direction — whole-context reading.** A reader does not commit a local
boundary before the whole argument is present. Candidate cuts are field
distinctions carrying their guard, attestation, and scope; the shared
`ArgumentLexicon` and generic field consistency resolve attested readings
across a document, codebase, or prose/code pair. Unresolved ambiguity remains a
frontier or named refusal, never a greedy order-dependent choice.

**Conditions, frames, and voice.** A leading `When/If/While/Unless/... C, S`
splits the clause into a guard and a matrix claim. Quantifier, modality,
polarity, and interval are part of the law. `We say that S` states S in the
authors' voice; proposal and report frames are candidates; `it is clear that S`
and `it follows that S` are authors' assertions. The complement is the clause;
the frame is provenance. A definite description resolves only to a unique
preceding same-head named term carrying its modifier; zero or several
candidates refuse. A subject appositive is not part of the subject; a glossary
or definition table row is a table skip.

**The reader.** A document becomes claims, events, numbers, definitions,
arguments, and a discourse graph. A skip is a named cause with characters
(code, table, heading, page furniture, no-verb, no-terminal, not declarative,
other); unparsed text is kept and labelled. A claim is a clause; its sentence
is provenance. A clause has one matrix verb; an event may have several.

**Direct questions and clause frames.** Ordinary questions are answered from
typed clause frames projected from the same complex: subject, predicate,
object, attribute, polarity, and year are matched over a declared frame pack,
not a keyword guess. A missing frame names the missing slot or reports the
attested properties/kinds; a question outside the frame shape falls through to
the reader or refuses. A declared frame lexicon may add attributes, roles, and
synonyms as data; it never bypasses a proof.

**Contradiction is local and two-sided.** A contradiction needs a shared
proposition — subject, predicate/attribute, and opposite polarity or
incompatible value on an overlapping interval — and cites both sides. A
duplicate is not a contradiction. A cross-page action is a revision, not a
denial. Quoted speech is attributed, not asserted; an example paragraph is a
candidate context; `never ... without ...` is a necessary condition. A finding
that cites one side is refused.

**The discourse graph.** `define`, `compare`, `why`, `example`, and retrieval
answer by the minimal cited assembly or refuse: a comparison is a contrast that
names both sides; retrieval prefers a definition or contrast over a bare
mention; a why-question matches the argument's conclusion by the span-free
`Spec` key. Every quote is a span; an answer without a span is a refusal.

**Code observation.** An adapter reads functions, declarations, contracts,
effects, and a surface. A body projects to `Spec`; `explain` gives contract and
mechanism; `audit` finds dead code, duplicates, and surface contradictions;
`check` compares declared and body contracts and returns `holds`, `violated`,
or `refused`. A code finding uses the same two-span receipt as a prose
contradiction. A name the tool prints is a name it accepts: one separator
style, and a duplicate name is owner-qualified.

**Exact complex prompts.** Arithmetic, linear algebra, and logic riddles are
first-class prompt semantics, not library searches. Exact rational linear
algebra uses one neutral plug-in over `rheo-math::linalg` (bounded matrix size;
unique, underdetermined, inconsistent, singular, and non-linear are distinct
outcomes). Deductive, ordering, and knights/knaves prompts compile to declared
packs or finite truth assignments with prompt-clause citations; out-of-fragment
or unproved prompts are `Unknown` or a named disconnect. The same plugin and
projection serve CLI, MCP, and the service.

**Media is advisory observation.** Images and short videos may be assessed by a
local vision model, explicitly outside the attested path. For video and still
review, a deterministic temporal scan runs **before** the model: native frames
are decoded and scored for persistent unstable regions and localized transition
spikes; the telemetry is supplied to the review prompt and must not be treated
as a verdict by itself. Review prompts require a visible scene inventory, a
visual-language/vibe section anchored to visible cues, critical defect checks
for patterned surfaces, and an explicit verdict line. Inspection slots are
globally capped so separate processes do not overwhelm the local runtime. The
model's answer is advisory, never `Observed` reasoning.

## 8. The law of exact compaction

Rheo performs one act across three kinds of artifact: it finds the form the
artifact must keep and names what it may lose. The artifact is logic, code, or
prose; the act is the same.

Given an artifact `A` with an inspectable projection `Π(A)` — the pointwise
closure for `.rhl`, the compiler and test contract for source, the
claim/event/numeric ledger for prose — every unit belongs to exactly one
partition:

| Partition | `.rhl` | Code | Prose | Action |
|---|---|---|---|---|
| **Load-bearing** | facts and rules in the proof or closure | reachable, tested, unique logic | admitted claims, attested events, numeric constraints | **keep**, cited |
| **Duplicate / subsumed** | canonical duplicate or subsumed rule | compiler-attested unused items; identical token skeletons | restatements of an existing canonical claim | **compact**, all spans retained |
| **Dead / scaffolding** | rule whose deletion preserves `pointwise_hash` | `dead_code`, `unreachable_code` | page furniture and meta-discourse with zero claims | **prune**, with an invariance witness |
| **Illogical / unwitnessed** | contradiction, zero-firing rule | compile error, policy/modality violation | interval contradiction, dimension error, unparsed declarative | **weed**, or **refuse** |

The partitions are the whole philosophy:

- **Compaction is not summarization.** The essential form is the minimal subset
  that preserves the closure; a summary is a new, labelled artifact, not the
  compaction's invariance witness.
- **Unparsed is not dead.** A sentence outside the extractor's grammar is
  `Unknown`, labelled `unparsed`, and kept. Only proven scaffolding or proven
  duplicates are candidate cuts.
- **Unwitnessed is not redundant.** A rule that never fires, or a `pub` item
  without whole-workspace reachability, is refused for deletion.
- **Every compaction is gated by invariance.** Prose re-extracts the ledger and
  demands zero diff; code demands a green compiler and tests; logic demands an
  unchanged `pointwise_hash` and a verified proof. A cut without a witness is
  not a compaction.

**Span cut, entailed cut, condensation, core.** The span cut redacts exact
source spans and never reflows; the all-kept render is the verified base, so it
is sound by construction. It cuts only layout causes and keeps a boundary (a
table, heading, or candidate neighbour). An entailed cut removes a sentence
only when a checked derivation's premises are retained, with a two-citation
receipt and `UDR = 0`. Condensation is a labelled lossy reading projection
(kept spans, dropped classes); it never claims soundness. The core is the
admitted ledger or a term basis (`derives_claims: false`), not a proof that
the dropped claims are consequences. The clean render is the invariance
witness; the measured boundary lives in `tasks.md`, and a lossless render
outside the measured envelope is refused.

**The router.** One decision, `TargetKind × AskIntent`, precedes autocorrect
and library fallback: a code target never falls through to a book, and a
compaction intent never becomes a query. Every projection answers in the same
shape — what is kept, what may be compacted, what conflicts, what refuses —
while naming its own partitions: `essential` / `duplicate` / `scaffolding` /
`unparsed` for prose, `load-bearing` / `duplicate` / `redundant` /
`unwitnessed` for logic, and compiler lints plus reachability for code.

## 9. Learning and active information

Learning in Rheo is not parameter fitting or corpus compression. It is the
movement by which a source is **enfolded** into a text-free form/domain
distinction and **unfolded** onto any surface. Models are projections of one
append-only learning ledger; they are verified before they can guide a plan or
an answer.

**Text-free shape and domain models.** `rheo train library` and `rheo train
<dir>` produce a shape model with canonical schemes, typed slots, normalized
`Spec`/`Effect` or discourse-relation patterns, provenance digests/locators,
and `Inferred` tiers. The model stores no source prose, verbatim definitions,
or code bodies; text-free is a parse invariant. `rheo train domains` produces a
typed domain theory whose laws/rules compile through `DomainPack`; candidates
must carry a non-generic domain head and an anchored law, pass a replayable
derivation, and promote only to a typed expectation. Raw prose books quarantine
as text-free lexicon or evidence candidates rather than becoming active
theories. Blessed pack data lives in `domains/core.rhl` and
`domains/catalog.json` with license, curator, source, parent, and replayable
held-out derivations; a parent expectation cannot approve its own pack's
candidate. A prose-only book with typed concepts/relations stays quarantined
(`no_laws`) for later law/expectation assembly; compound, negated, pronominal,
or non-copula clauses refuse rather than invent a relation.

**Structured induction is measured, not manual.** A shared document outline
owns normalized lines, headings, fences, and recipe spans; one declarative
schema table owns routes, role expectations, cue aliases, and allowed kinds.
Ranked schema projections score structural density, normative cues, and
distinct vocabulary cues; the structural router supplies expectations instead
of authored per-domain seeds. Structured books emit text-free typed units with
source hashes and line spans; `AdmissionEvidence` records normative support,
typed relations, span replay, held-out section precision/recall, and
consistency. Failure quarantines or auto-retracts by name with a receipt.
Optional LLM proposal sidecars remain `Hypothesized` unless every unit replays
from its source line.

**One learning ledger, many projections.** The append-only `LearningLedger`
records observations, proposals, judgments, conflicts, exchanges, ablations,
retractions, feedback, query participation, act outcomes, and enfolded
distinctions. Shape, domain, structural, guide, and form-catalog views are
verified projections of that movement, compiled into one
`CompiledModelSnapshot` with one snapshot digest and one holomovement digest.
A snapshot can reconstruct its layers from ledger projections; a changed or
stale projection refuses. `rheo model verify` replays the layers and
cross-links; `rheo model movement` publishes the movement denominators, act
outcomes, and stable digest; `rheo model ledger` exposes the chain.

**One outcome loop across acts.** `rheo-host::outcome` records one `Outcome`
event per answer, document write, code edit/fix, or generation in the same
ledger: request hash, status, witness digest, snapshot/holomovement digests,
active forms and keys, applied order connectors, changed artifact keys, and
optional revision targets. Replays are idempotent. A failed outcome whose
witness falsifies a named form is re-enfolded as `Feedback`, so the next
snapshot retracts that form and its dependents without a manual sync. Complex
conjoined answers record a composite outcome; code changes record verified or
restored `ChangePlan` receipts; generation records its active forms,
connectors, and test-report or receipt witness. Every act is therefore a
participating level of one movement, not an isolated surface.

**One compound movement transaction.** A compound request parses into a
bounded typed plan (at most eight steps: `answer`, `write`, `generate`, `fix`,
`verify`; quoted payloads preserve separators). Unknown or malformed clauses
refuse before any write. The movement owns one exact workspace snapshot and
one outer transaction: each step runs through its existing act gate under the
same root, its changed files are attributed, and its witness and outcome are
linked into one receipt chain. A failure at any step restores the exact
pre-plan byte image, including removing newly created files, and records
restored/refused outcomes instead of publishing an applied receipt. Failed
steps that name a form revision target re-enfold feedback before the next
movement. A verified receipt is idempotent on an unchanged workspace and
refuses `stale_plan` if the workspace changed. `rheo move` and MCP `move`
share one typed operation schema; child provisional ledger writes are
suppressed so the outer movement writes one coherent outcome chain. Child gate
state (plans, undo, heal receipts, sandbox configuration) stays under the
movement root, and rollback removes movement-created receipts and state; an
explicit write target inside a skipped snapshot directory is still read as a
file fact, so a supported step does not false-refuse `stale_snapshot`.

**Enfold and unfold are a certified round-trip.** `enfold` turns a source
example, passage, or observed body into a canonical form key with provenance,
spans, relations, scope, and counterexamples. `unfold` projects that key onto
prose, code, plan, test, answer, `game_loop`, `cli_pipeline`, `http_route`, or
`storage_flow` through one shared envelope. Enfold then unfold returns the same
key, spans, relations, scope, body, and counterexamples. A private parser that
bypasses the shared key is a second law and refuses.

**One distinction grid, one order law.** A form carries its `FormScope`
(exclusions, falsifier), provenance tier, and relational field: requires,
conflicts, provides, used-by, exemplars, counterexamples, and touched domains.
Every distinction IR (`FormSpec`, `CoreIR`, `Rule`) lowers to one rooted,
prefix-closed `DistinctionGrid` of chain-keyed atoms. One law owns the n-ary
join, the exact unfold check, support selection, and the global order:
`OrderLattice` nodes are leaves and verified connectors, cover edges are
containment, levels form an order of orders, and one digest covers the
structure. The highest connector is maximal coverage by a non-vacuous join;
incomparable maxima are a `Frontier`, no shared contact is a named refusal,
and every requested member a connector does not cover is named as `uncovered`.
`BodySkeleton` lifts `FormBody` into common parts plus explicit body variables
so unfold reconstructs each parent body exactly; body content is a contact,
and scope intersection refuses a parent exclusion naming another parent as
`Conflict`. Higher forms parameterize their parents' differences and
reconstruct each covered parent with its original key, spans, and scope.
Feedback from a lower verified outcome propagates upward: a failed test or
contradiction can retract a form, domain insight, or dependent plan through one
tiered ledger; a derived connector is `Inferred`, never `Observed`.

**Orders of orders.** A connector is itself a distinction over its common-core
grid. `HigherOrderForm` joins same-level children at levels 2, 3, and so on,
recording differences-of-differences as explicit grid variables; unfolding
returns each child connector (and its parents) exactly. The level cap is named:
a join beyond `MAX_ORDER_LEVEL` refuses as `FuelExhausted`, never silently
truncates. A second-order node requires its child connectors, so feedback
retracts through the hierarchy. `higher_orders_of_catalog` groups forms by
first provenance source, joins each group's maximal connectors through
`maximal_higher_orders` (bounded by `MAX_ORDER_LEVEL`), and exposes the
resulting forms as the `higher-orders` holon projection (digest, count, max
level, items). The `order-lattice` projection, higher-order projection, and
maximal connectors re-enfolded as `derived:order-lattice` `Distinction` events
are part of the unified `rheo-holomovement/v3` digest; stale layers, missing
keys, and tier promotion refuse on replay. `rheo model movement` reports the
order digest/height, first-order connector count, higher-order count, top
level, and digest.

**Cross-IR order.** `cross_order::CrossMember::{Spec, Core}` lowers a prose
`Spec`/`Effect` and a Rust `CoreIR` body to one rooted `DistinctionGrid`: the
spec lowers through `body_from_spec().lower()` to the structural body grid and
adds effect atoms; the code body uses `core_grid`. `order::highest` returns a
`CrossForm` with common grid atoms and differences-of-differences, unfolds
each member by key, and refuses unrelated claims/bodies as `NoCommonForm`.
`rheo ask` exposes this bridge as a citation-or-refusal question over a prose
sentence and a Rust body (`does ... share a form with this body?`).

**Order questions through `ask`.** `rheo ask` recognizes natural
common/connect/related/difference shapes, resolves catalog forms from names
and aliases without raw form IDs, and answers from the order law: common core,
differences, parent provenance, uncovered members, or `Frontier` / `Refused`
(unknown names list candidates). Order questions need no source attachment;
unresolved non-catalog commonality questions fall through to the library.
`rheo model connect` and MCP `rheo_connect` remain the introspection/tooling
surfaces.

**Active information, not advisory noise.** A `ProgramPlan` projects into an
`ActiveInformationGraph` linking every emitted artifact to the premise that
guided it. For plans, `order_plan::apply_connector` emits a replayable
`order_contract` Horn law and a causal `LearnedContribution`;
`plan_output_digest` covers the plan fingerprint and generated replay contract,
so a connector changes emitted output or is `advisory`. Normal generation
applies the highest active connector through `apply_active_order`, so emitted
code and tests carry and replay the contract. Answer consumers compare the
actual `rheo_effect::Envelope` digest (active form answer projections plus the
applied connector row); test consumers run the real `TestPlan` through
`TestRunner` and compare `TestReport::stable_digest` including `law_replay`.
Changed digests are causal and advisory connectors leave artifacts unchanged;
no consumer is `not_selected`. Learned forms and higher connectors therefore
earn activity by changing real work, not by coverage or confidence. The
emitted code and generated tests cite their active premises and receipt
digest. Participation recording names the active forms, latent eligible forms
with missing slots/effects/phases/requirements/conflicts, rejected conflicts,
and falsifiers. A refusal keeps a concise actionable `next` and carries the
full latent evidence in one `participation` object. The mirror report names
the abstraction scope, omissions, surface assumptions, and revision triggers;
a hidden omission that a counterexample later shows changed an answer is a
failure. `rheo model connect` and MCP `rheo_connect` expose the report with
`Found` / `Frontier` / `Refused`, body and scope, difference tables, parent
bindings, uncovered members, and a consumer receipt selected by
`--plan`/`--answer`/`--test` on the CLI or `consumer` on MCP.

**A snapshot is one answer identity.** The verified model snapshot compiles
shape, domain, structural, guide, ledger projections, and form admissions into
one digest. Answers, receipts, CLI/MCP JSON, service completions, and generated
programs pin the same snapshot identity; a changed layer changes the digest or
refuses verification. Model-assisted use remains proposal-only: a learned
question form may reorder existing library candidates under a guarded margin,
and a learned construction form may guide a plan, but neither supplies a
citation, upgrades a tier, or enters codegen/repair without the ordinary proof,
test, and `ChangePlan` gate.

### The V10 active-learning law — outcome is feedback

Learning is not a separate model store beside the field. The append-only
`LearningLedger`—observations, proposals, judgments, conflicts, ablations,
retractions, queries, outcomes, feedback, and distinctions—is a round-tripping
`Field` projection. Shape, domain, structural, guide, form-catalog, and
snapshot views are compiled projections of that movement with one digest; a
retracted event changes the next compiled context without a manual sync.

A failed oracle, test report, or generation is an event in the same movement,
not only a restored file. The emitted program's `ActiveInformationGraph` names
its causal premises; causal learned forms and applied order connectors become
the outcome's `revision_targets`, never advisory or unrelated forms. Feedback
retracts the target and its dependents through the field cascade. The next plan
recompiles from the changed context: if a realization remains, a bounded retry
must change the plan or emitted output; if none remains, the act refuses by
name with the retracted target and missing realization. Blind template
re-emission is not a retry. Verified outcomes add support and tier evidence;
they never become confidence scores or upgrade a hypothesis.

The loop is therefore:

```text
observe → plan → generate → verify/test → outcome/feedback move
        → retract causal target → recompile → re-enfold next plan or refuse
```

Each turn is a participation in the one holomovement: the failed form is
retracted where it was admitted, its dependents lose support, and the next
explication is generated from the re-enfolded whole.

## 10. Generation, testing, and certified rewrites

**A feature is a spec; a program is a plan with an oracle.** An explicit
`Feature:` block or `Feature:/Inputs:/Outputs:/Acceptance:` prompt parses into
cited `FeatureSpec` rows. A read-only review maps each row to existing bodies,
tests, and contracts as `implemented | missing | broken | ambiguous`. A defined
row maps to `Generate` or `Update` `Change` rows carrying feature citation,
file citation, before-hash, and oracle. Ambiguous input clarifies; a defined
feature with no deterministic backend is a named gap. A gap search may attach
cited library passages as advisory references; it never becomes code authority.
A request is checked against what the selected backend can actually realize
before generation: unmodeled behavior (AI/opponent policy, conditional gates,
HTTP storage/redirects, multi-route or multi-method servers, snake obstacles)
and unexposed acceptance code identifiers refuse by name instead of being
silently dropped. Every declared `Acceptance:` row is carried into a runnable
`TestPlan` (process/CLI/HTTP/board cases or the grid/storage plans), and the
plan and report remain pinned in the generation receipt. Learned law and
structural forms are optional overrides: they must prove their plan-fact body
or be skipped, and an incompatible learned layout leaves the base plan intact
rather than failing a supported family.

**V9 codegen law — one field projection.** Feature claims, inputs, outputs,
acceptance rows, obligations, backend capabilities, and test cases lower to
field distinctions in one `DistinctionGrid`; `FeatureSpec` is a view, not a
second parser. Obligations join admissible realization forms through the one
order law; a backend is a form with capability and scope cells, never a
dispatch branch. `ProgramPlan` and `TestPlan` are derived projections; source
and test files are unfolds carrying the active-information receipt. A failed
`TestReport` emits feedback that retracts the form or plan and re-enfolds the
next projection; generator, assembler, and backend code only unfold the
selected form.

**10.10 codegen realization lattice.** Each backend is a declared
`RealizationSpec`: a capability `FormSpec` plus an unfold adapter. The
generator contains no `match backend`; `select_realization` requires an active
realization form, checks the obligation demand/backend capability join through
`order::highest`, and uses the preferred form only when admissible. A
realization field projects every form as a main cell with capability cells
premised on it; retracting a failed realization removes it by cascade and the
next active admissible form supplies the alternative—or the join refuses by
name with the retracted identities. `TestPlan` round-trips through one field
projection, so plan/test output and realization choice share the same checked
movement as learning feedback.

**V11 live feedback and abductive probes.** The active-learning loop reaches
the real compiler/test boundary and repair acts: a `fix` or `repair` candidate
records one outcome per real compiler/test trial—restored on rejection,
verified on green, unknown when no attested repair exists—and planner search
returns every trial in order; `build` records a real `cargo test`/demo failure
as `restored` with causal targets and retries only when re-enfoldment changes
emitted files. The propositional and first-order readers both resolve candidate
boundaries through `reading::resolve_candidates_with_lexicon` over the
whole-argument lexicon, so order never changes a reading and a tie stays a
named frontier. An `Unknown` gap becomes a typed `AbductiveProbe`
(`lookup`/`probe`/`question`) projected into the same field as non-contact
`Hypothetical` cells; probes round-trip, refuse retraction/upgrade, surface in
answer JSON/text, and never enter the proof as asserted facts.

**The surface boundary is tested.** MCP `ask` is enforced read-only: mutating
build/write/repair/construct/overwrite prompts refuse by name before any CLI
route runs, and tool annotations report which tools can mutate. The service
answers attached truth-value queries with the same engine and probes, answers
attached consistency questions through the reader, keeps attachment names as
citations, and strips apply suffixes before mechanism parsing; relative
binary overrides are canonicalized once. Unmodeled trailing mechanism
modifiers refuse instead of being silently dropped.

**One application plan IR and capability order.** Board, CLI, HTTP, storage,
and construction backends share `ProgramPlan`/`PlanSurface`, so learned
templates, laws, and structural forms reach non-game code. Demand is a typed
capability partial order (for example ingest, validate, transform, persist,
respond, render), not a fixed game-phase list; a learned construction form
matches by slots, effects, and dependency order and refuses a missing
component by name. Each plan records active/latent forms, causal receipts, and
mirror omissions.

**Form concepts select generic laws, not product names.** `game_loop` is the
highest stateful turn-loop form (init, input, logic, render, score), refined by
`maze` (bounded board, walled motion, collectible, adversary, fixed score),
`collect`, `chase`, and `move`, plus application surfaces such as CLI pipeline,
HTTP route, and storage flow. Forms match component obligations and
realizations; renaming a template, game, or product keeps the same form, and
mutating an obligation drops it. Presentation is explicit input:
`Graphics:`/`graphics:` selects terminal glyphs or vector shapes; unknown
tokens refuse. Terminal renders emit plain ASCII under `NO_COLOR` and show
tracked lives. A missing concept names its missing law (for example path
following, projectile, or placement) instead of mapping to the nearest game.
The authored families are bounded; arbitrary prose-to-program synthesis remains
outside the fragment and is reported as such.

**TestPlan, TestReport, and one runner.** A codegen backend attaches a
deterministic `TestPlan` of typed actions and assertions to a
`GeneratedProgram`. One executor (`rheo-host::test_runner`) runs process,
shell, HTTP, display drivers and text, file, SQLite, frame, and OCR observers
in isolated case directories; every assertion is `matched`, `mismatch`, or
`refused`, never silently skipped. Missing capabilities refuse before write;
capabilities are inferred from the plan's actual steps; every declared CLI
command must have a case. OCR uses one shared Tesseract helper and the shared
text normalization; raw text is retained for audit. The report is previewed,
written under `.rheo/reports/<plan_id>.json`, and pinned by stable digest in
the `change-plan/v1` receipt; `receipt --verify --replay` re-runs it. A failed
pass may re-emit templates through the same writer and re-run; the loop is
bounded at three iterations (configurable downward).

**Generated code is additive or corrective, never a deletion path.**
Preview is the default. `--write`/`write: true` sends rows through the one
`ChangePlan` writer: safe root, frozen/path checks, chained before-images,
versioned-clean deletion rules, one `.rheo/undo` snapshot, one oracle pass,
restore-on-red, and a receipt. Codegen never emits `Kind::Delete` and never
overwrites an existing file; `heal` is the corrective gate and `optimize` is the
separate certified deletion/fold path. A generated tree is a projection: edit
the generator, never the generated file.

**Certified rewrites are value laws with live oracles.** Count, sum,
histogram, `filter_map`, first/argmin, group-by, identity-map, and
`count(map)` rewrites are small laws with a recognizer, an e-graph proof, and
a compiled differential. An e-node carries `Atom`, `App`, `Fold`, `Let`, and
`Seq`; `rebuild` canonicalizes children and records congruence; `verify`
replays the proof without saturation; extraction returns the Pareto-minimal
realization. CEGIS carries a `Theory`, `Measure`, `Evidence`, `Verdict`
(`Live`/`Unknown`/`Refused`), `Proposal`, and `Certificate`; a surviving
seeded mutant is `Unknown`, never `Live`. Four theories cover decision tables,
e-graph site rewrites, join-into-index-build, and exact rational guard
weakening. The engine never spawns a compiler or node process; an adapter
installs an oracle. A rewrite is live only when the emitted body re-reads, the
covering test is red before and green after, and the differential grid plus
mutant kills certify the value law.

**Code core.** `receipt --assess FILE --core` projects each function to its
contract and essential mechanism; it is a lossy distillation, not runnable
code. A feature-level rewrite outside the certified fragment is a named
refusal. A wrapper that only forwards is an identity; an abstraction with a
net-negative distinction delta is refused.

## 11. Change and witness

**The proposal contract.** A proposal is a `(goal, change)` pair. Rheo reads
the goal as a `Spec`, reads the change as a `Body`/`Spec`, and requires two
comparisons: the change must be the same operation as the goal (one
`Spec`/`Body` key, the same laws and effects), and the goal must not contradict
an attested contract, definition, interval, or frozen path. A mismatch is a
two-citation finding, not a pass. The goal is the authority: Rheo heals the
change — completes a missing test or guard, aligns a return, narrows an
overbroad diff, repairs a contradiction — and never invents the goal. An
unreadable or ambiguous goal is a typed question. A goal that contradicts the
complex is refused with both spans; a counter-proposal is `Hypothetical`, never
substituted. Admission requires the comparisons, the laws, and a green oracle.

**One write gate for every mutation.** Optimize, heal, generate,
content/structured writes, typed `change`, and agent edit plans share one
`ChangePlan` writer. It records a deterministic `plan_hash`, cited rows,
before/after hashes, pre/postconditions, workspace snapshots, one `.rheo/undo`
snapshot, one fresh oracle pass (`fresh_oracle`/`oracle_passed`),
restore-on-red, and a `change-plan/v1` receipt under `.rheo/plans`. The same
law covers prose writes (re-read the claim pack, refuse a new contradiction),
code writes (compile/test/red-before), and structured writes (re-parse and
report the shape change). All three refuse with the same status, reason, and
deciding citation, leaving the file untouched. `receipt --verify` checks the
plan hash, fresh-oracle flag, witness, contract digest, and current touched
after-images; historical receipts verify through `parent_plan_hash` lineage.
`gate --plan` accepts a verified applied plan as its witness; `undo` restores a
mixed plan byte-for-byte only when post-plan hashes still match.

**One project session and one witness oracle.** A `ProjectSession` pins the
canonical root, `rheo.toml` policy, frozen paths, skipped directories, and
content snapshot into a `snapshot_id`; a read after any source change refuses
`stale_snapshot`. `WorkspaceView` caches shared derivations (pages, census,
contracts, drift, dead-code/surface ledgers, one LSP workspace) behind that
snapshot, never mixing citations from changed bytes. Admission uses one
declarative `OracleSpec` (command, shell, postcondition, or file-set
postcondition, with scope, timeout, baseline policy, and optional red-before).
`witness::probe_before` captures baseline/red facts and tails before bytes
change; `finish_witness` runs the after-session and emits `Witness { spec
digest, snapshot ids, before/after digests, red_before, red_compile, output
digests/tails, outcome, summary }`. `ChangePlan` stores the witness;
`receipt --verify --replay` re-executes it, including a red-required witness.

**A linter judges the new code; the red-before judges the test.** Rheo reverts
the production change, keeps the test, and runs the suite. If the test still
passes, the change is unwitnessed (`UnknownWeakOracle`). A green suite says
the code passes these tests; the red-before says these tests would notice if
the code were wrong. `red: compile` on a new surface is a compile witness, not
behavior. A test-only diff is coverage, not a repair; a manifest, bench,
example, or build script is unchecked and a mixed diff refuses write.

**Certified dead-code deletion.** `optimize <dir>` previews removable free
functions and private files from one shared LSP workspace view: compiler
`dead_code` diagnostics, zero LSP references, and the name-scan guard must
agree. `pub` API, trait/impl methods, FFI/`no_mangle`/`extern`, `cfg`-gated or
macro/test-reached bodies, and generated/vendored files stay guarded. A
whole-file cut requires every top-level item removable, a private unreferenced
`mod` declaration, and no `include!`, manifest, build-script, or string path
naming it. `optimize --write` deletes only when the target contents are tracked
in `HEAD` and clean; untracked, dirty, staged, ignored, or non-git content is
reported `removable (unversioned; not deleted)` and never mutated. There is no
dedicated deletion flag; `audit --dead-code` is the read-only alias over the
same ledger. Version control is durable recovery; `rheo undo` is the
session-local last-plan snapshot.

**API reuse is compiler-verified.** A typed `Need` built from the
`Spec`/effect IR and function contract resolves deterministically: same-project
utility, installed dependency crate, standard-library API via LSP
completion/auto-import, then existing template/law, then clarify/refuse. A
candidate is admitted only with semantic name/signature evidence plus output
and error compatibility; documentation may rank but never admit alone. Only
dependencies already present in project metadata are eligible; no network
install, invented feature flag, LLM choice, or global-library prose selects an
API. Missing or ambiguous LSP results are `Unknown`/clarify. Generated reuse
preserves signature, docs, and tests, applies the server's import edit, and
records reused APIs/imports/custom lines in the receipt. The compile/test gate
decides acceptance, not the resolver.

**One operation registry; thin surfaces.** Every capability is declared once
as a typed request with schema, aliases, read/write class, CLI usage, and MCP
description. CLI aliases resolve through the same table; MCP `tools/list` is
generated from it; calls parse into the same request. `change` is the canonical
mutation tool over `ChangePlan`; `edit`, `optimize`, and `generate_code` remain
aliases. `undo`, `verify`, and read-only `gate` share one envelope and status
vocabulary. CLI and MCP previews of the same operation carry the same
`plan_hash`.

**Reads and writes teach the next step.** `read` and `grep` are first-class
MCP/CLI tools, not bare file wrappers: `read` returns requested content plus
kind/language, line span, code outline, function contract/coverage/duplicate
risks, content/function hashes, and concrete next calls; `grep` uses ripgrep
candidate-file discovery when available (with a bounded walker fallback) and
groups matches by enclosing function or Markdown section with per-file
insights, bounded results, and next reads. Write reports add `accepted` (why the oracle admitted
the change), `impact` (files, symbols, lines, tests), and ranked `tips`/`next`
(accepted evidence, impact, warnings, considerations, next actions) so an agent
understands the gate before continuing. `rheo-help` defaults to a compact MCP
operating guide and keeps the full README behind `full:true`; core MCP text
responses end with one contextual footer tip naming the next missing surface,
and follow-up hints rank actionable rewrite/duplicate/finding/link hints before
unparsed-claim noise. Edits accept exact incremental `old_string`/`new_string`
replacements beside whole-file/patch forms; a dirty tree is admitted only
against an explicit `snapshot_files` overlay and labelled `dirty-snapshot` in
the receipt. Oracle resolution states the exact command, cwd, staging, and
`CARGO_TARGET_DIR` before/after a refusal. WGSL `check` is a named static
review, not a round-trip claim; large-file review skips the inline write probe
and bounds model-shape rows so inventory/check stay fast and quiet.

## 12. Library, surfaces, and service

**The library is the domain, not truth.** The global library is plain files
and folder symlinks plus a disposable BM25 index ledger. `rheo add` ingests;
CLI prose/term/profile questions rank searchable documents and load one
winner; `--reader NAME` narrows to one entry; `--all` is the explicit scope
quantifier. A natural order question suppresses library attachment only when
its order terms resolve against the catalog; an empty scope tag is never a
scope. How-to questions without an attested code listing fall through to
multi-book cited passages (`passages, not a procedure`), never a fabricated
procedure. Evidence is composed per declared aspect: a concept, a procedure,
or an implementation in a named language. Each aspect cites the same ledger
under a declared document scope, rows are marked `Observed`, partial evidence
names its missing aspects, and all-missing evidence is `unknown` with a named
reason rather than a synthesized answer. `rheo serve` without `--reader` keeps
the whole-library scope (decision 0134). An absent library refuses rather than
guesses. Every answer still carries its source span.

**Scope is explicit and visible.** In a multi-document scope, witness order is
title- and context-aware without changing coverage: a source whose title names
the question's whole content term ranks its already-attested witnesses first;
a trailing context qualifier (`closure in Rust`) tries the core term as a
labelled fallback and scopes to title-matching sources when any, leaving other
members in coverage as named clean negatives. A partial title overlap does not
rename the subject. Coverage reports indexed/total members; a negative is a
fact about the searched scope, never about the world. A reader child process is
bounded by a wall-clock budget, killed and reaped on expiry, and returns a
named refusal that releases the reader lock.

**One envelope, shared turns, parity.** `rheo-effect` owns one answer envelope:
status (`ok`, `unknown`, `refused`), basis, rows, citations, reason codes, and
a `next` step. Normal chat turns share one typed `TurnOutcome` pipeline in
`rheo-host::turn`, so CLI, MCP, and service render the same answer shape.
Explicit CLI-only operations (project report, code audit, codegen, profile,
media, prompt-only inquiry) remain named delegated boundaries in the service;
a missing binary there is a diagnostic refusal, not a silent second parser.
The surface-parity gate runs plain, JSON-directive, soft-assertion, writing,
and attachment prompts through all three surfaces and compares normalized
status, code, answer, and citations.

**The service.** The local OpenAI-compatible `/v1/chat/completions` endpoint
and MCP endpoint are boundaries, not a second engine. The service answers
observed local environment facts (OS/kernel, working directory, host, user,
home, shell, CPU, memory, local date/time) as narrow host-fact intents, routes
prose to `rheo-read`, previews attached code read-only, uses advisory vision
for image attachments, and applies named workspace writes only with consent.
With `--reader NAME`, attached prose uses that reader; without one, attachments
return a resource report and the whole-library text scope answers prose
questions. Code how-to questions delegate to the cited multi-book evidence
path instead of forcing an unrelated listing example. An `unknown` chat or
direct answer keeps its original `unknown:` reason and appends a concrete
gap-fill step: without an attachment it asks for a document covering the topic
(attach it to the chat or add it to the library) and asks again; with a
provided document that does not cover the topic it asks for another. JSON
direct answers carry the same `next` step; known answers are unchanged.
Snapshot digests verify the model layer; warm responses cache the verified
digest by model-file metadata; a changed layer invalidates it. The service is
loopback-only by default and is not an authentication boundary. Trace logs
record surface, method, params, output sample, character count, error, time,
and a plain-text full-answer sidecar; logs are diagnostic, never answer
authority.

**Images and clips are advisory.** Image and video inspection is a local VLM
observation with deterministic temporal telemetry, explicit scene inventory,
critical defect review, and a visual-language/vibe reading; it is never
promoted to attested reasoning. Panel/frame limits and the global inspection
queue refuse over-cap or malformed composites instead of silently dropping
frames.

## 13. Guarantees, falsifiers, and boundaries

**Guarantees.**

| Guarantee | What it means |
|---|---|
| **Exact finite closure** | Function-free Datalog with a least fixpoint: decidable, reproducible, order-independent. |
| **Provenance per derivation** | Every answer points at a rule, premise, and span; a fact is an oriented distinction, not a token prediction. |
| **A checked certificate** | `.rheom` carries closure and hashes; `check` verifies steps, tiers, intervals, and roots without re-running closure. |
| **State as interval** | Change is not contradiction: `--as-of` decides; a later death does not contradict an earlier life. |
| **Unknown abstains** | A well-formed question the ledger cannot settle is `Unknown` with the missing link, never a guess or a zero; a service reply names the document-gap next step. |
| **One law, many projections** | The symbolic stratum is `Q = 0`; the geometric reading `Q = g` is justified and measured, never on the default path. |
| **Exact compaction** | A cut preserves closure or contract; unparsed or unwitnessed input refuses; every cut carries a witness. |
| **Witnessed change** | Every mutation is a proposal admitted by a fresh oracle, a snapshot, a red-before where required, and a replayable receipt. |
| **One bounded movement** | A compound sequence runs under one snapshot and outcome chain; any failure restores the exact pre-plan tree, unchanged replay is idempotent, and a changed workspace refuses `stale_plan`. |
| **One order law** | Form, term, and rule distinctions lower to one grid; highest connector, frontier, or named refusal; body/scope preserved; omitted members named; order level cap refuses by name. |
| **One field authority** | The field movement is the sole write authority; semantic IRs are round-trip projections; retraction cascades; no parallel store or manual sync hook. |
| **Whole-context reading** | Readers propose candidate cuts; whole-complex consistency selects a unique attested reading or retains a named frontier or refusal. |
| **One intervention loop** | Question answering, codegen, repair, compaction, and verification are projections and events of one movement; a verified lower failure retracts higher forms. |
| **Active learning feedback** | The learning ledger and compiled models are field projections; failed codegen/test outcomes retract causal forms/connectors and re-enfold the next plan or refuse by name. |
| **Counterfactual active information** | A connector is causal only when applying it changes emitted plan output, the real answer envelope, or the `TestReport` digest; unchanged is advisory; no consumer is `not_selected`. |
| **Active learning** | Forms/domains are text-free projections of one ledger; causal premises, latent potentials, mirror omissions, and feedback are recorded. |
| **Bounded truth fragments** | Propositional frames use SAT; quantified/relational arguments use a bounded first-order fragment with typed local frames (key, words, arity, roles, directions, guards, rules, spans), proof-carrying readings with frame/rule/span provenance, active/passive voice projection, tableau plus finite-model/CNF fallback, spans, and two open models for `Uncertain`; guards are never dropped, alternative readings are not collapsed, and out-of-fragment or bounded searches refuse by name. |

**Falsifiers.** The claim fails if any of these holds:

- a claim is admitted without a span, or an inference without a label;
- a contradiction is reported from one side, or a finding cites one span;
- a cut changes the claim/event/number ledger, or a condensation claims
  soundness while its re-read loses a claim, event, or number;
- a rewrite fires without its oracle, a seeded mutant survives, or the emitted
  body does not re-read;
- a candidate is used as a premise, a pack rule fires without its witness, or
  an assumption upgrades above `Hypothetical`;
- a learned form or domain insight has no provenance, a model layer disagrees
  with its ledger projection, or a hidden mirror omission changes an answer;
- an active form is cited without a causal digest or an advisory form is
  counted as causal;
- a shared point of contact yields no connector, a frontier is forced into one
  answer, an uncovered member is hidden, a body or scope difference is copied
  away, or a conflicting scope is admitted;
- an order lattice or derived connector disagrees with the ledger, a
  connector is promoted above `Inferred`, or a join beyond the level cap is
  silently truncated;
- a semantic view disagrees with field replay, survives retraction, or a
  manual sync hook joins parallel stores;
- a reader commits a local reading without whole-context consistency, or a
  frontier of incomparable readings is forced into one answer;
- a codegen feature, obligation, backend, test plan, or failed oracle lives
  outside the field, order, and active-information law;
- a failed outcome records no causal revision target, retracts an advisory or
  unrelated form, or a retry re-emits an unchanged plan instead of refusing
  or re-enfolding a changed one;
- a fix/repair attempt or real compiler/test failure leaves no outcome, a fix
  candidate outcome is duplicated, or a retry re-emits an unchanged program;
- a live reader chooses a boundary outside the shared whole-context resolver,
  candidate order changes the reading, or an abductive probe becomes an
  asserted fact or survives retraction/upgrade;
- a higher-orders projection disagrees with the snapshot, a derived
  higher-order event is missing or tier-promoted, or a prose `Spec`/code
  `CoreIR` pair is joined without a shared grid contact;
- a plan connector is reported causal without changing `plan_output_digest`
  or emitting its `order_contract` replay, or an advisory connector changes
  generated output;
- an answer/test consumer is causal without a changed answer envelope or
  `TestReport` digest;
- a natural order question requires raw form IDs, or an unknown form name is
  answered by guessing instead of a named candidate refusal;
- a cross-IR question omits its `file:function` citation, or refuses without a
  named cause;
- a generated tree is hand-edited, or a generated file is proposed as a source;
- a compound movement leaves an earlier step mutated after a later failure,
  leaves child state behind on rollback, publishes an applied receipt on
  failure, appends duplicates on unchanged replay, or accepts a changed
  workspace as the same plan;
- a service unknown answer withholds the document-gap next step, or a cited
  answer acquires one;
- a codegen `Change` row cites no requirement or oracle, omits its before-hash,
  emits `Kind::Delete`, overwrites an existing file, is produced from an
  ambiguous prompt without a clarify response, drops a requested behavior or
  acceptance identifier without a named refusal, or writes a feature row whose
  acceptance has no runnable TestPlan witness;
- a learned law or structural form errors a template-free or small-board
  application plan instead of proving its facts or falling back to the base
  plan;
- `generate_code` bypasses the `ChangePlan` gate, uses a lossy prose summary as
  a codegen authority, skips a missing tool, or is described as an optimizer or
  a general prose-to-game generator;
- a dead-code cut lacks compiler + LSP + name-scan agreement, deletes an
  unversioned/dirty/non-git file, leaves a dangling `mod`/`include!`, or cannot
  be restored by the undo snapshot after a red oracle;
- an API-reuse candidate is chosen from documentation alone, comes from an
  uninstalled crate, skips a compatible project utility, guesses past a missing
  or ambiguous LSP, or breaks compilation/tests;
- a natural text states a two-premise chain and derives nothing, while an
  authored closed corpus derives its stated closure;
- a refusal hides an eligible latent form, a test plan skips a missing tool,
  or a report digest changes on volatile timings/paths without a plan change;
- a media review claims telemetry alone as a verdict, or reports clean while
  its cited scan regions show critical defects;
- a reader timeout leaves a live child or holds the reader lock, or a local
  environment answer is invented instead of observed;
- a claim of speed, size, or percentage has no machine, corpus, percentile, and
  falsifier;
- a quantified truth question returns `UNCERTAIN` from opaque atoms,
  alternative readings are silently reconciled, or a parse/bound refusal is
  reported as an answer.

**Non-goals.** Rheo is not a token predictor, a chatbot that always answers, a
Prolog runtime, a graph database federation, an embedding/RAG stack, a
per-language linter, a summarizer that invents, or a general high-level game
synthesizer. It does not replace a compiler or a test suite: it is the
reasoning layer that cites them. Learning is text-free symbolic movement, not
parametric training.

**Project boundaries.** Every public function must have a test; a public
function without a covering test is a two-span finding, not a silent omission.

The project does not depend on `rheo-dzog`, `wgpu`, or `bevy`. The core is
CPU-only, and a manifest that links one is a two-span contradiction.

`rheo-dzog` and the graphics engine are separate repositories. `rheo-algebra`
is the one GA layer, consumed read-only by a pinned public revision; a change
there is proposed and measured in `dzog3d` first. Corpora, books, models, and
derived gold stay out of the repository or under their configured local roots.

The measured state, open acts, and losers are in `tasks.md`; the settled
choices are in `docs/decisions/`; the store authority map is in
`docs/architecture-stores.md`. This paper states the design, not the current
score.
