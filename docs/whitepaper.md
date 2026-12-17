# Rheo — The Language Derivation Engine (LDE)

## One complex, two projections, one order, one ledger

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Deduction unfolds ($\sqcap$); Equivalence relates shadows ($\equiv$);
> Anti-Unification enfolds ($\sqcup$); Abduction probes the boundary ($\Delta$).
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains. A compaction is the smallest set of distinctions from which the
> rest is derived, and remains valid only while every witness still stands.

**Rheo is a Language Derivation Engine (LDE).** It is a partial function from a
prompt to a checked answer over one attested complex of prose and code:

```text
A(prompt) = (answer, support, status)
```

The prompt compiles to a goal; the engine observes, verifies, compacts,
summarizes, heals, or generates over the complex; `answer` is a projection of
that work, `support` is the spans and premises, and `status` is the claim's
provenance: `proved`, `supported`, `hypothetical`, or `refused`. The wire
envelope has its own status (`ok`, `unknown`, `refused`); a contradiction is a
`reason_code` with exit `2` (decision 0215). It predicts the derivation, not the token. No
language model is in the answer path.

An LLM is a large language model: a statistical function from a prompt to a
likely continuation. An LDE is a language derivation engine: a partial function
from a prompt to a **checked** answer. The LLM's authority is its training
distribution; the LDE's authority is the source. The LLM's failure is fluent
confabulation; the LDE's failure is a named refusal. The LLM generalizes by
interpolation in a pattern space; the LDE generalizes by lawful composition
over attested structure. The library is the domain; the laws are the reach.

The stance is **form over magnitude**. Repetition is not truth: a claim attested
five hundred times is one atom with five hundred spans. Identity is provenance,
not type: the engine branches on schema, relation, interval, and tier, never on
an entity's name or a document's genre. Two names are one entity when one's
token sequence is a subsequence of the other, both have at least two tokens, and
they start with the same token (`Sky Mexico` / `Sky Sports Mexico`): token
containment, not string similarity, never two different heads. A phrase with a
digit or more than four words is a **clause**, not an entity: a measurement
whose sentence names no subject binds to the document topic
(`The biggest attendance was 62,241fans` binds to the topic). Observation never
upgrades; an inference is labelled; a missing link abstains rather than guesses.

This is not a neural language model, a chatbot, a Prolog runtime, or a renderer.
A translator may **propose** a clause; a source/lexicon gate **admits** it; only
the proof speaks. The engine is CPU-only and executes no process — the CLI is the
impure boundary that reads documents, approves plans, runs commands in a sandbox,
and observes effects.

## The LDE contract

The engine answers in one shape, whatever the act:

- **Every claim is a clause with a span.** A fact is a distinction; repetition
  is not truth.
- **Every inference is labelled.** `Observed`, `Inferred`, `Predicted`,
  `Hypothesized`, `Hypothetical`, `Unknown`. Observation never upgrades.
- **Every act carries a witness.** A proof, a two-citation receipt, a re-read
  ledger diff of zero, a green suite, a compiled differential, or an oracle
  verdict. An act without a witness is refused.
- **The support is part of the answer.** `answer` without `support` is a
  hypothesis; the caller can reject it.
- **A prompt outside the declared domain is a refusal.** The engine does not
  guess to be helpful.

## The six acts

One engine, six acts, one epistemic contract. Each act names its operation, its
witness, and its refusal.

| Act | The question | The operation | The witness | The refusal |
|---|---|---|---|---|
| **Observe** | What does the source say? | Read prose and code into claims, laws, events, definitions, arguments, and spans. | Every clause has a span; unparsed input is kept and labelled. | A sentence outside the fragment is `Unknown`, never paraphrased into a fact. |
| **Verify** | Is it consistent and supported? | Contracts, contradictions, certificates, reference oracles, surface ledgers. | A two-citation receipt, a checked proof, a green oracle. | A claim without support is refused; a finding cites both sides. |
| **Compact** | What is the smallest set of distinctions? | Span cuts, duplicate cuts, proof-carrying cuts, condensation. | The re-read ledger diff of zero, or the suite and the oracle. | A cut without a witness is refused. |
| **Summarize** | What is the essential form? | The reading render, the essence, the discourse assembly. | Exact spans; the summary is a labelled lossy projection, not the invariance witness. | A paraphrase or an invented quote is refused; a summary is never called sound. |
| **Heal** | What is the minimal repair? | Lint fix, drift repair, red→green, revert on red. | The covering test red before and green after; the suite. | A fix without a test is refused. |
| **Generate** | What body realizes the spec? | Feature document/prompt → reviewed `FeatureSpec` → deterministic generator → cited `Generate`/`Update` rows; prose → spec → code or route; spec → prose. | A cited `FeatureSpec`, `Change` row with feature/file citations and an oracle, and the project suite; a paired `Spec`/`Body` key for value laws. | A generator that invents a body, deletes code, overwrites a file, or guesses an ambiguous requirement is refused. |

**Observe** is the reader and the census: a document becomes claims, events,
numbers, definitions, and a discourse graph; a codebase becomes functions,
operations, contracts, and a surface. **Verify** is the contract checker, the
consistency checker, the certificate checker, and the reference oracle.
**Compact** is the cut: the interior is removed only when the surface and the
ledger are unchanged. **Summarize** is the labelled lossy reading render and
the cited essence; it is a new artifact, never the compact act's invariance
witness. **Heal** is the repair: the lint fix,
the drift repair, the red→green covering test. **Generate** is the inverse: the
spec becomes a body, a route, or a sentence, and the same `Spec` key proves the
pair.

The acts are not a pipeline. A query may observe and verify in one pass; a
repair may compact and generate; a summary may observe and assemble. The engine
is one complex; the acts are projections of the same law.

## The six acts' laws

Each act is one law with a witness and a refusal. The detailed sections follow;
the measured receipts are in `tasks.md`.

**Observe.** A clause is a sentence-span claim; a code body is a `Spec` of
effects; the discourse graph keeps the author's relations (definition,
argument, contrast, example, question, claim) with the paragraph as the
enfoldment unit. Unparsed input is kept and labelled; a clause without a span is
not admitted; a sentence outside the fragment is `Unknown`, not a fact.

**Verify.** A certificate is checked, not trusted; a finding is a two-citation
receipt (doc/body, guide/manifest, or a contradiction pair); a satisfied pair is
a proof, not silence; the reference and behavior oracles are the cut gate. The
Rust reference oracle asks rust-analyzer for the symbol's references and
returns `Live` with the cites, `Dead` with zero-reference evidence, or `Unknown`
with a named reason when the server is absent; a missing server never becomes a
dead guess, and the name scan is the labelled fallback. The **cut
certificate** is the recorded form: the removed and retained spans with their
exact text, the oracle or suite, the measured reduction, and a digest over
every field. `check cut <cert.json>` replays the record against the post-cut
sources without re-running the detector, the LSP, or the suite; a changed
record is `Tampered`, a changed source `Stale`, and a missing oracle or suite
`Refused`. The project `report` prints the same surface classes over the guide
and code: `contradicted`, `duplicate`, and `inert`, each with the promise and
realization/declaration cites. A repeated guide promise is one atom with many
spans, not a finding; `duplicate` is two non-refusal realizations for one key.
A realization cite is the file line, and a test fixture's `fn run()` string is
not a CLI. A refusal is not a finding; a finding that cites one side is
refused.

**Compact.** The exact compaction law (above) partitions every unit into
load-bearing, duplicate/subsumed, dead/scaffolding, or illogical/unwitnessed. A
cut is legal only when the projection's ledger is unchanged; the span cut is
sound by construction; the reading condensation is labelled lossy; a cut
without a witness refuses. The project `report` carries the **cut ledger**: one
row per redundant duplicate body, naming the removed and retained spans, the
covering-test oracle, the suite, and the measured lines/chars; and one row per
compacted prose document, naming the first semantic cut's sentence and page,
the retained first page, the zero-diff render oracle, and the characters
removed. The ledger is a proposal; the write still needs the oracle.
The **lossless ceiling** is the measured layout boundary: the whitepaper's safe
span causes total 8.90%, the 40-doc gold mean 8.18%, and the aggressive
all-unparsed bound 17.37%; the candidate class is kept by rule 29, so a ≥40%
lossless render is refused (decision 0191). The larger reading condensation is
labelled lossy; the core-coverage target, not a ratio, is the direction.

**Summarize.** The reading render keeps paragraphs, headings, and antecedents;
the essence returns the source's own sentences; the discourse graph answers by
the minimal cited assembly (a definition, a contrast that names both, an
argument whose conclusion is the question's `Spec`, an example, or one
supporting passage) or refuses. The lossless render is the invariance witness;
the condensation is labelled lossy.

**Heal.** A finding is not a rewrite: a rewrite needs a covering test and an
oracle. The repair is the minimal edit; the covering test is red before and
green after; a frozen path is a digest commitment, re-read before the
`repair/v1` ledger is built (a changed frozen covering test refuses by name); a
real finding without a covering test is the named refusal `no covering test
names the authoritative side`.

**Generate.** The inverse is a paired `Spec`/`Body` key: a prose claim and a
code body are the same operation iff the key is equal. The writer re-reads its
emission; a generated body without a covering test is a proposal; the composed
spec and the route are seeds. A route spec may compose operations: a
`kind: composed` spec with a count+sum list synthesizes one SQL statement and
one witness from the same spec. A generator that invents a body or an operation
the spec does not state refuses. Feature-level codegen is the same inverse with
a cited `FeatureSpec` as the authority and the `ChangeSet` gate as admission;
it is additive or corrective and never a deletion path (see §9).

**The `Spec` key.** A `Spec`'s identity is its ordered effects, with every
source-shape field and no span; the claim sentence is provenance, not identity.
A prose claim and a code body's own rendered sentence are the same operation
when their effect keys are equal, and the `Body` key is the lowered
realization. A real production map+reduce
(`rheo-host/src/docdrift.rs::attestation_rows`) and an authored mapped-sum
claim share one `Spec` key and one `Body` key. The route compiler's prose
clause and the synthesized SQL body share a route key
(`sum|tiles|page_id|w`). The fixtures and the measured gate are in `tasks.md`.

The acts share one complex and one ledger; a change to one law lands in this
whitepaper and its measured receipt in `tasks.md`.

## What the LDE is not

- It is not a token predictor: no transformer, no embedding retrieval, no
  sampled paragraph in the answer path.
- It is not a chatbot that always answers: `Unknown` is an answer, and a
  refusal names the missing link and the next step.
- It is not a Prolog runtime or a graph database: one discourse complex, not a
  federation of stores with manual sync hooks.
- It is not a per-language linter: an adapter is a lexer, a block splitter, and
  a statement table; the law lives in the engine.
- It is not a summarizer that invents: a summary is a labelled lossy
  projection of attested spans, and the lossless render is the invariance
  witness.

## The law of exact compaction

Rheo performs one act across three kinds of artifact: it finds the form the
artifact must keep and names what it may lose. The artifact is logic, code, or
prose; the act is the same.

Given an artifact `A` with an inspectable projection `Π(A)` — the pointwise
closure for `.rhl`, the compiler and test contract for source, the
claim/event/numeric ledger for prose — every unit of `A` belongs to exactly one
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

The router is one decision, `TargetKind × AskIntent`, made before autocorrect
and before any library fallback: a code target never falls through to a book,
and a compaction intent never becomes a query. Every projection answers in the
same shape — what is kept, what may be compacted, what conflicts, and what
refuses — while naming its own partitions: `essential` / `duplicate` /
`scaffolding` / `unparsed` for prose, `load-bearing` / `duplicate` / `redundant`
/ `unwitnessed` for logic, and compiler lints plus reachability for code.

## The engine's guarantees

| Guarantee | What it means |
|---|---|
| **Exact finite closure** | A function-free Datalog fragment with a least fixpoint: decidable, reproducible, independent of insertion order. |
| **Provenance per derivation** | Every answer points at a rule, premise, and span. A fact is an oriented distinction, not a token prediction. |
| **A checked certificate** | `.rheom` carries the closure and its hashes; `check` verifies every step, tier, interval, and root without re-running it. |
| **State as an interval** | Change is not contradiction: `--as-of` decides the state; a later death does not contradict an earlier life. |
| **Unknown abstains** | A well-formed question the ledger cannot settle is `Unknown`, with a hint at what it does hold — never a guess, never a zero. |
| **One law, many projections** | The engine is the symbolic stratum (`Q = 0`); the geometric reading (`Q = g`) is justified and measured, not on the default path. |
| **Exact compaction** | An artifact's essential form is the minimal subset that preserves its closure or contract; every cut carries a witness, and unparsed or unwitnessed input refuses. |
| **Corpus-driven code** | A construction request resolves its book from the library and replays the book's own code and commands; rheo names no language. A compound request composes artifacts — the program and the template it cites — not one replay. |

## Philosophy

1. **Process before objects.** A thing is a stable pattern of activity, not a
   substance behind it.
2. **Active information.** Form organizes activity. The implicate order is the
   whole enfolded; the explicate order is its unfolded display. A claim is a
   distinction, an inference is a relation between distinctions, and a proof is
   the shadow the derivation casts.
3. **Form, not magnitude.** Repetition is not truth. A claim attested five
   hundred times is one atom with five hundred spans.
4. **Identity is provenance.** The engine branches on schema, relation,
   interval, and tier, never on an entity's name or a document's genre.
5. **One complex.** Facts, rules, proofs, time, and provenance share one law.
   A design that needs a manual sync hook between subsystems is split.
6. **Soundness before features.** A smaller exact fragment beats a larger one
   that guesses. A missing link is `Unknown`; a malformed one is `Refused`.

The engine is the symbolic stratum. The geometric reading is a projection of
the same complex, not a second ontology.

## 1. Purpose and boundary

The LDE is the one place truth is decided: a source becomes one canonical
complex, a query is answered over that complex, and a missing premise yields
`Unknown`. Everything else is a **proposer** or an **adapter**:

- the translator maps surface text to `.rhl` through an explicit lexicon, and is
  measured separately;
- the reader projects document evidence into claims, events, numbers, and a
  discourse graph;
- the CLI and service are impure boundaries that read documents, approve plans,
  run commands in a sandbox, and observe effects.

A model may propose; Rheo heals the proposal against its stated goal and the
complex; the gate admits; the proof decides. The engine is CPU-only and starts
no process.

**The proposal contract.** A proposal is a `(goal, change)` pair. Rheo reads the
goal as a `Spec`, reads the change as a `Body`/`Spec`, and requires two
comparisons: the change must be the same operation as the goal (one
`Spec`/`Body` key, the same laws and effects), and the goal must not contradict
an attested contract, definition, interval, or frozen path. A mismatch is a
two-citation finding, not a pass. The goal is the authority: Rheo heals the
change — complete a missing test or contract, align a return or guard, narrow an
overbroad diff, repair a contradiction — and never invents the goal. An
unreadable or ambiguous goal is a typed question, not a guess. A goal that
contradicts the complex is refused with both spans; a counter-proposal is
labelled `Hypothetical`, never substituted. Admission requires the two
comparisons, the laws, and a green oracle; the ledger keeps the original
proposal, the diagnosis, each repair, and the admission proof.

**The prose projection is the same contract.** A goal sentence and each
paragraph claim project to `Spec` keys; a mismatch is a two-citation finding,
not a paraphrase. The healed paragraph is the goal's own sentence, re-projected
to the goal key; a claim that contradicts the paragraph is refused, never
silently rewritten.

**The write gate is one law, three projections.** A write is a proposal: the
claim (prose), the goal (code), or the proposed document (structured data) is
the authority, and the artifact is the change. Code writes the healed body,
runs the crate suite, and restores on red; prose writes the claim, re-reads the
document's claim pack, and restores on a new contradiction; a JSON or YAML write
parses the proposed text, reports the shape change, and restores a document
that does not re-parse. All three refuse with the same receipt — status, reason,
and the deciding citation — and leave the file untouched.

**The division of labor is hemispheric.** An LLM is broad, fluent, associative;
it proposes explicate forms. Rheo is exact, structural, accountable; it keeps
the implicate goal and the witness. Neither is the whole agent: propose, heal,
admit. The metaphor names the two strengths, not a claim about brains.

**North star.** The aim is a domain master over prose and code: a feature
request becomes a spec and then checked code; a body projects to its contract
and its explanation; prose is judged by the laws that judge a body. Prose and
code share one representation, so the judgment runs both ways. The core is not
"the shortest text"; it is the smallest set of distinctions from which the rest
is derived. An abstraction may precede a corpus when it has a falsifier and a
bounded claim, recorded in the same work; the answer path still admits only
source-attested or oracle-proved facts.

## 2. One complex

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
closure. They are two readings of one state, not three stores to keep in sync.

**Shipped and target.** v0.1 ships the flat ground-term complex `(T, F, R, ∂)`
with semi-naive Datalog closure, validity intervals, `BranchView`, and `.rheom`
v3 certificates. Code and prose specs live in string-held IR modules. The target
v0.2 lowers both into the relational-equational complex `(T, F, E, R, ∂)` over
the 8-primitive `CoreIR`: `Atom`, `App`, `Let`, `Branch`, `Fold`, `Loop`, `Seq`,
`Law`. Every `Body` lowers to `CoreIR`; the key is the lowered term, and the
span is provenance. A new idiom is data in `App`, not a new primitive.

**The reasoning triad.** One complex supports four operations:

| Operation | Role | Refusal |
|---|---|---|
| **Deduction** (Datalog/unification) | Unfolds consequences, proves side obligations, detects contradictions. | A rule outside the fragment, or an unproved obligation. |
| **Equivalence** (proof-producing e-graph) | Holds lawful realizations in one e-class; joins with Datalog in one fixpoint. | A rewrite without its obligations, or a failed congruence proof. |
| **Generalization** (anti-unification/LGG) | Finds the least general abstraction across terms or clauses. | A net-negative distinction reduction. |
| **Abduction** (branch inquiry) | Finds a minimal missing premise, or a typed question/probe. | An assumption above `Hypothetical`. |

The four act on one lattice and one `CoreIR`, so a prose advance transfers to
code and back. Deduction proves, equivalence relates shadows, generalization
enfolds, abduction probes the boundary. The LLM is outside this loop.

## 3. Two projections

```text
Q = 0   symbolic projection   incidence/exterior algebra on the term complex
        negation = orientation; proof = chain; compaction = canonical id
Q = g   geometric projection  Cl(V, g) / PGA over region/frame vectors
        constraint = subspace; meet = ∧; join = ∨; transport = rotor
```

The metric is the projection. The symbolic stratum is the degenerate case
(`v² = 0`); the geometric stratum applies only when a scene supplies a metric.
Both are Clifford constructions over different data, not two ontologies.

The default engine is `Q = 0`: an incidence complex over integer ids and
bitsets. The first geometric bridge was measured and deleted; `rheo-algebra`
remains the one GA layer for a future measured case. The boundary forbids, by
construction: spider fusion on propositions (copy/merge applies to terms);
groupoid composition for entailment (proofs are a directed DAG); PGA meet/join
for syntactic unification; and a Clifford type on the default path.

**One shared effect/contract IR.** A claim, an effect, a contract, a span, and a
fold are the same object in prose and code. `Spec` is ordered effects with every
source-shape field and no span; the claim sentence is provenance. `Body` is the
lowered realization. A prose claim and a code body are the same operation iff
their keys are equal. A paired fixture is the proof: a prose sentence and its
adapter body are one operation exactly when `Body::key()`/`Spec` is equal. A
known difference is a named gap in the table, never a skip.

**Adapter thinness.** An adapter owns syntax: lexing, block structure, and the
surface→clause table. It does not decide mechanisms. A branch that reads one
idiom as a mechanism is a misplaced law; a branch that names a spelling is a
table row. A new language is a lexer, a block splitter, and a statement table —
not a second reader. Rust is the first code adapter, prose the first document
surface. A rule that only makes sense for one language belongs in a named
adapter with its own lexicon, corpus, and falsifier.

## 4. The fragment

v0.1 is function-free Datalog with spans and intervals:

```prolog
sort agent.
sort document.

pred possess(agent, artifact).
pred unsigned(document).
pred signed(document).
pred sign(agent, document).

fact @src("ch2:p03") possess(bob, seal).
fact @src("ch4:p19") !possess(alice, seal).
fact @src("ch4:p21") signed(treaty).

valid unsigned(treaty) @src("ch1:p14") .. @src("ch4:p21").

rule @src("ch2:p08") sign(?a, ?d) :- possess(?a, seal), unsigned(?d).
```

The fragment is deliberately small:

- **Function-free and range-restricted.** Constants and `?variables` only;
  every head variable appears in a positive body literal. Nested terms make the
  Herbrand universe infinite; reify events instead.
- **Every fact and rule carries a span.** A clause without a span is refused.
- **Derived intervals are premise intersections.** An empty intersection
  derives nothing.
- **Strong negation in facts** (`!p(...)`) is explicit contradiction evidence.
- **Stratified negation-as-failure** is allowed when the predicate graph has no
  negative cycle and the predicate/arity is declared `closed p/n.`. Absence is
  never inferred from an unclosed predicate.
- **No negative heads, equality axioms, defaults, or aggregates.**
- **Declared sorts** close the predicate vocabulary; constants and variables
  stay in one sort. Sorts are labels, not a runtime type lattice.
- **Quoted constants** are single terms; canonical keys quote every
  non-identifier constant.
- **Aliases are term-level.** `alias a b.` merges ground constants with a
  sort-aware gate; predicates, arities, variables, and negated atoms refuse.

In v0.2, bounded-depth `CoreIR` terms and Horn-guarded congruence axioms enter
under deterministic depth, node, and fuel caps with AC-canonicalization. The
fragment stays terminating, order-independent, and offline-checkable.

Anything outside the fragment is a **refusal**, not a guess. `Refused` means the
question is malformed; `Unknown` means it is well formed and the ledger cannot
settle it. Both are non-zero exits; only `Unknown` is silence.

## 5. Why Datalog

The engine needs five properties at once: an exact finite closure, provenance
per derivation, retraction, a checkable proof, and a deterministic target.

| Property | Datalog | E-graph | Prolog | ASP |
|---|---|---|---|---|
| Termination | Function-free | Capped + AC norm | Not guaranteed | Grounding |
| Closure | Least fixpoint | Joint Datalog + congruence | SLD search | Answer sets |
| Provenance | Per derivation | Horn proofs + Explain forest | Meta-interpretation | Meta-programming |
| Retraction | DRed / rederive | Rebuild affected strata | Not logical | Re-solve |
| Determinism | Canonical order | Canonical + Pareto rank | Search-order | Solver-dependent |

**Decision.** The truth core is function-free Datalog with a proof DAG,
stratified negation, explicit closure, intervals, and a materialized closure.
For v0.2, rather than bolting on a second runtime, Rheo extends the same complex
with proof-producing congruence closure and Horn-guarded equational axioms.
Datalog decides truth and proves obligations; congruence closure relates
equivalent realizations inside one fixpoint and one ledger. The materialized
closure **is** the query table; there is no second lazy or retrieval execution
path. A ground query is a lookup; an open atom is an indexed scan. BM25/BFS are
lab-only controls.

**Accepted costs.** No nested terms, defaults, aggregates, equality axioms, or
negative heads. Events are reified. Counts and exact arithmetic live outside the
rule engine; the counted rows remain the proof. A missing feature is a refusal,
not an interpretation. Revisit only with a measured trigger: a closure that
does not fit memory, a streaming update workload, a real defaults/aggregates
corpus, or a retraction bottleneck. Prolog and SMT remain differential oracles,
not runtimes.

## 6. The reasoner

**Closure.** Semi-naive delta evaluation with predicate/argument indexes. Rules
are stratified; a positive body edge requires `stratum(head) >=
stratum(body)`, a negative edge requires `stratum(head) > stratum(body)`; a
graph that still grows is a negative cycle and is refused. Strata run in order.
A derived fact's interval is the intersection of its positive premises.

**Compaction and propagation.** Fact hash-consing keeps one atom/interval with
a support set. Rule compaction alpha-renames, normalizes body order, removes
duplicate body literals, deduplicates canonical rules, and drops a rule only
when another rule has a proven substitution that subsumes it; the pointwise
closure is the gate. Unit propagation lifts ground `Observed` guards out of the
join and carries their intervals and proof roots as fixed premises. Canonical
structural hashes keep the certificate equal.

**Query.** The materialized closure is the table. A ground query is a lookup;
an open atom is an indexed scan with variable binding. `-p` with a constant is a
lookup; `-p` with `?var` prints every match with its binding and tier. A
negative query asks for explicit negative evidence; it does not prove the
positive atom.

**Retraction.** Remove observed support, compute affected predicates by forward
dependency BFS, and rederive only rules whose head is affected, to a local
fixpoint. Unaffected facts and proofs are retained. The predicate-local path
matches a full rebuild on state, pointwise, and proof hashes.

**Branches.** `Knowledge::branch` creates `Hypothesized` seeds without mutating
the base. A consequence under a hypothesis is `Hypothetical`; `Predicted` is
reserved for forecasts. For positive assumptions over positive rules,
`BranchView` borrows the base and stores only the delta. Retraction, negative
assumptions, and stratified negation use the snapshot path.

**Determinism.** Atoms and rules are content-addressed. Every distinct rule
support is retained; the displayed root is selected by tier, then structural
node hash. The proof hash is structural: atom, tier, interval labels, span,
rule, and sorted premise hashes; node hashes are sorted before the final hash.
Insertion order and numeric ids do not affect it.

**Answer.** `Proven { tier, certificate, spans }`, `Unknown { missing }`, or
`Contradiction { left, right }`. `Unknown` is an outcome, not a fact label; a
stale observed fact is still observed.

## 7. Reading prose

**The translator is a separate, measured stage.** It maps surface text to
`.rhl` through an explicit lexicon; there is no string similarity, stemming, or
embedding fallback. It returns a mapped sentence, `NotAPhrase` (another law may
read it as a clause), or a refusal. A predicate name is schema-defined; a
paraphrase maps to the same predicate only when the definition matches. Every
clause carries a span.

**A claim is a clause; its sentence is provenance.** A multi-clause sentence
yields one clause parse per clause, each carrying the clause and its parent
sentence. The clause is the comparison and certificate span; the sentence is the
citation. A ledger writes both. A comma before `and` is a boundary only when
both sides carry a verb; noun coordination stays one clause. A matrix verb has
one subject head and one object start; a noun that is also a verb is not finite
without an auxiliary or inflection.

**Conditions and signed claims.** A leading `When/If/While/Unless/... C, S`
splits at the first comma outside brackets and backticks: the clause is a
`guard` effect and the matrix is the claim. A signed claim normalizes the
subject, value, polarity, modality, and condition; the consistency detector
scopes a fact by its condition, so a conditional never pairs with an
unconditional claim. Quantifier (`all/some/none/the`), modality
(`is/must/may/must-not/is-not`), polarity, and interval are part of the Law.

**The reader.** A document becomes claims, events, numbers, definitions,
arguments, and a discourse graph. A skip is a named cause with characters
(code, table, heading, page furniture, no-verb, no-terminal, not declarative,
other); unparsed is kept and labelled, never paraphrased into a fact. A noun
phrase is a skip, not a predicate. A clause with no matrix verb is not a claim.
The clause is the comparison unit; the page is the citation.

**Frame, voice, and description.** `We say that S` states S in the authors'
voice; `we propose/suggest/assume`, a third-person report, and a passive source
are candidates; `it is clear/evident that S` and `it follows that S` are the
authors' assertion. The complement is the clause; the frame is provenance. A
definite description (`the <modifier> <head>`) resolves to the nearest preceding
same-head named term whose claim carries the modifier; zero or several
candidates refuse, and a candidate modifier makes the alias hypothetical. A
subject appositive is not part of the subject; a glossary or definition table
row is a table skip.

**Contradiction needs a shared predicate, not just a subject.** Two empty
states, or one empty object and one non-empty object, are different states. A
finding is a two-citation receipt (doc/body, guide/manifest, or a contradiction
pair). A satisfied pair is a proof, not silence. Quoted speech is attributed,
not asserted; a cross-page action is a revision, not a denial; a pedagogical
example paragraph is a candidate context; `never ... without ...` is a
necessary condition, not a denial; a deictic code example is page-local.

**The discourse graph.** It answers `define`, `compare`, `why`, `example`, and
retrieval with exact cites, or refuses. A comparison is the minimal contrast
that names both sides; a retrieval is one passage, preferring a definition or
contrast over a bare claim; a why-question projects candidate declaratives to
the engine's `Spec` and matches the argument's conclusion by the span-free key.
Every quote is a span. An unanswered question is a refusal.

**Prose operations.** `what is X` returns the definition plus wide evidence;
`claims` lists cited claims with spans; `overview` returns the reading render;
`compact` returns the ledger and the cut; `report` returns the project ledger.
A summary is a labelled lossy projection, never the invariance witness.

## 8. Derivation and compaction

**Closure.** A class closure reports `direct`, `derived`, `covered`, `top`, and
`pairs`. A derived link carries its two-premise middle (`a -> b via c`); an
absent link is `None`, a refusal. The transitive reduction reports the minimal
direct edges whose closure equals the full closure, plus the redundant stated
edges. A reduction cut is legal only when the rebuilt ledger is unchanged.

**Class and property laws.** `A is B` and `B is C` give `A is C` when B is a
noun kind-of bridge. `A is B` and `B has P` give `A has P`. `No B are P` and
`A is B` give `No A are P`. Cesare, Darii, Ferio, Festino, Baroco, and Dimatis
are the named forms; a particular quantifier is not a universal premise; a
universal premise does not entail an existential. A multi-word noun phrase is
judged by its head. The conclusion must be stated to be cut; an unstated
conclusion is a labelled derivation. A chain is a local theory: premises and
bridge are not conclusion lines and stay within one page spread.

**Conditional reasoning.** `When C, S` plus an asserted `C` gives `S` (modus
ponens); plus an asserted `not S` gives `not C` (modus tollens). A hypothetical
is not an assertion, and a conclusion marker is provenance, not a premise. A
full-clause `Either A or B` plus `not A` gives `B`; an elliptical disjunct is a
named boundary. A sentence's own `therefore` is a local derivation; a
cross-sentence substitution is refused unless the class is the same.

**The law of exact compaction.** Given an artifact `A` with an inspectable
projection `Π(A)` — the pointwise closure for `.rhl`, the compiler and test
contract for source, the claim/event/number ledger for prose — every unit
belongs to one partition:

| Partition | `.rhl` | Code | Prose | Action |
|---|---|---|---|---|
| **Load-bearing** | facts/rules in the proof | reachable, tested, unique logic | admitted claims, events, numbers | keep, cited |
| **Duplicate/subsumed** | canonical duplicate | compiler-attested unused; identical skeletons | restatements | compact, all spans retained |
| **Dead/scaffolding** | deletion preserves hash | `dead_code`, `unreachable_code` | page furniture, meta-discourse | prune with witness |
| **Illogical/unwitnessed** | contradiction, zero-firing | compile/policy violation | interval contradiction, unparsed declarative | weed or refuse |

Compaction is not summarization. Unparsed is not dead. Unwitnessed is not
redundant. Every compaction is gated by invariance: prose re-extracts the ledger
and demands zero claim/event/number diff; code demands a green compiler and
suite; logic demands an unchanged `pointwise_hash` and a verified proof.

**Span cut, entailed cut, condensation, core.** The span cut redacts exact
source spans and never reflows; the all-kept render is the verified base, so it
is sound by construction. It cuts only layout causes and keeps a boundary (a
table, heading, or candidate neighbour). An entailed cut removes a sentence only
when a checked derivation's premises are retained, with a two-citation receipt
and `UDR = 0`. The condensation is a labelled lossy reading projection (kept
spans, dropped classes); it never claims soundness. The core is the admitted
ledger or a term basis (`derives_claims: false`), not a proof that the dropped
claims are consequences. The candidate class is kept; a ≥40% lossless render is
refused. The lossless witness is the clean render, not the audit appendix.

## 9. Code reading and rewriting

**Reader.** An adapter is a lexer, a block splitter, and a statement table. The
reader returns functions, declarations, contracts, effects, and a surface. A
body projects to `Spec`; `explain` gives the contract and mechanism; `audit`
finds dead code, duplicates, surface contradictions; `check` compares the
declared contract with the body and returns `holds`, `violated`, or `refused`.
A name the tool prints is a name it accepts: one separator style, and a
duplicate name is qualified by its owner.

**Contract proof.** A doc guard and a body guard are compared by the contract
oracle; a `Violated` verdict projects to the same two-span receipt as a prose
contradiction. A satisfied pair is a proof, not silence. A code finding must not
need a prose-only field.

**Line laws and text oracles.** Counts, sums, histograms, `filter_map`,
first/argmin, group-by, identity-map, and `count(map)` rewrites are small laws
with a recognizer, an e-graph proof, and a compiled differential. A law is
gated by its oracle, not only tested by it: the emitted body is compiled and
compared with the reference over a grid, and seeded mutants must die. A rewrite
is live only when a covering test names the site, the emitted body re-reads, and
the red-before digest is recorded. A rewrite preserves the value, not the body
spelling; the differential grid is the proof.

**E-graph.** `ENode` carries `Atom`, `App`, `Fold`, `Let`, and `Seq` with child
ids. `rebuild` canonicalizes every child and records congruence; `verify`
replays the proof against nodes and shapes without re-running saturation.
`first(sort_by(xs,k)) = argmin(xs,k)` fires only under stable-sort, pure-key,
and order-unobserved obligations. Extraction returns the Pareto-minimal
realization; a dominated member never wins. A tampered step fails.

**CEGIS and the four theories.** One synthesis law has a `Theory`, a `Measure`
(distinctions and resource), `Evidence` (exhaustive/compiled/replayed), a
`Verdict` (`Live`/`Unknown`/`Refused`), a `Proposal`, and a `Certificate`.
`Live` requires evidence; a surviving seeded mutant is `Unknown`, never
`Live`. The theories are:

- **Table:** a finite boolean cascade lowers to a decision table; the minimum
  decision is emitted from an exhaustive truth table.
- **E-graph:** a rewrite site builds its terms, saturates under the site's
  obligations, verifies, and extracts; the certificate names the site.
- **Join:** two loops with one equality key and a count/push body become an
  index-build plus probe plan. The six obligations are independent inner, pure
  keys, total key equality, no aliasing mutation, no control escape, and the
  order-preserving probe; the output order is the nested loop's order.
- **Math:** two same-subject affine guards are compared with exact rationals;
  an implied weaker guard is removed. A float-only bound is not exact.

The engine is process-free. The compiled differential lives behind an adapter
oracle (`RustOracle`, `NodeOracle`, `install`, `judge`); the engine never spawns
`rustc` or `node`. A process installs one oracle per language.

**The write gate.** A write is previewed first. The host runs the certified
rewrite, re-reads the emitted function, runs the covering test, keeps the
red-before digest, and restores on red. A frozen path is a digest commitment,
not a flag. A finding is not a rewrite; a rewrite needs an oracle and a red→green
test. A peephole line count is not a code core; a round trip is not a
reduction.

**Code core and generated code.** `receipt --assess FILE --core` projects each
function to its contract and essential mechanism; it is a lossy distillation,
not runnable code. A generated tree is a projection: edit the generator, never
the generated file. A duplicate operation is cut only with a one-definition
oracle; a wrapper that only forwards is an identity; an abstraction with a
net-negative distinction delta is refused. A 25–50% code core needs a
product-level target, not this engine's own code.

**Generated code is additive, reviewed, and gated.** `generate_code` is
additive or corrective code generation, not compaction or optimization. A
document's explicit `Feature:` blocks, or an explicit `Feature:`/`Inputs:`/
`Outputs:`/`Acceptance:` prompt, parse into cited `FeatureSpec` rows. A
read-only review maps each row to existing bodies, tests, and contracts as
`implemented | missing | broken | ambiguous`. A deterministic backend — the
existing `ProgramPlan`/`assemble` families and typed constructors, with no LLM
in the generation decision — maps a defined row to `Kind::Generate` or
`Kind::Update` `Change` rows carrying the feature citation, file citation,
before-hashes, and an oracle command. Preview is the default. `--write` (CLI)
or `write: true` (`generate_code` MCP) sends the rows through the shared
`ChangePlan` writer: safe root, frozen/path checks, chained before-images,
versioned-clean deletion, one `.rheo/undo` snapshot, one oracle pass,
restore-on-red, and a `change-plan/v1` receipt under `.rheo/plans`; no surface
owns a second write ledger. Codegen never emits `Kind::Delete` and never
overwrites an existing file; deletion stays `optimize`'s certified path, and
`heal` remains the corrective `Update` gate. `receipt --verify` recomputes the
plan hash and after-images, `gate --plan` accepts a verified applied receipt as
its witness, and `undo` restores a mixed plan byte-for-byte when post-plan
hashes still match.
An ambiguous prompt or document returns a clarify response; a defined feature
with no deterministic backend returns a named gap, never a template guess. For
such a gap the CLI/MCP report searches every indexed library book for the
missing concept and attaches cited passages (document, page, quote) from all
matching books to the feature row; the passages are advisory references, never
code authority or truth, and the gap stays refused until a declared law or
template can discharge it. Implicit-library how-to questions use the same
multi-book retrieval and cite passage witnesses per document; a book-backed
code example tries candidate books in order until a matching listing is found.
An explicit folder, reader, or file scope keeps its named target.

**Certified dead-code deletion is one ledger.** `optimize <dir>` previews
removable free functions and private files from one shared LSP workspace view:
compiler `dead_code` diagnostics, zero LSP references, and the name-scan guard
must agree; witness, span, references, guard status, and refusal reason travel
per candidate. `pub` API, trait/impl methods, `#[no_mangle]`/`extern`/FFI,
`cfg`-gated or macro/test-reached bodies, and generated/vendored files are
refused. A whole-file cut requires every top-level item removable, a private
unreferenced `mod` declaration, and no `include!`, build-script, manifest, or
string path naming it; the wiring update and deletion share one transaction.
There is no dedicated deletion flag (`audit --dead-code` remains the read-only
alias over the same ledger). `optimize --write` deletes only when the
target file's current contents are tracked in `HEAD` and clean (no staged or
unstaged difference); untracked, dirty, ignored, or non-git files are reported
`removable (unversioned; not deleted)` and never mutated. Before bytes are
captured in `.rheo/undo`, `cargo test` is the oracle, and a red tree restores
the cut. Version control is durable recovery; `rheo undo` is the session-local
last-plan safety net and restores only when the post-plan hashes still match.
`codegen`/`heal` never emit `Delete` and never enter this path.

**LSP-backed API reuse is compiler-verified.** A typed `Need` built from the
`Spec`/effect IR and the function contract is resolved deterministically:
same-project utility via workspace symbols and signature compatibility, then an
installed dependency crate, then a standard-library API via LSP
completion/auto-import, then an existing template/law, then clarify/refuse. A
candidate is admitted only with semantic name/signature evidence plus output
and error compatibility; documentation may rank but never admit alone. Only
dependencies already present in project metadata are eligible; no network
install, invented feature flag, LLM choice, or global-library prose can select
an API. Missing or ambiguous LSP results are `Unknown`/clarify, never a guessed
call. Generator and `heal` reuse emits a call with the server's import edit (or
a thin adapter for a close signature), preserves the original signature, docs,
and tests, and records `reused_apis`, `imports_added`, and custom lines in the
receipt; the compile/test gate decides acceptance and restores on red, and the
old template remains the labelled fallback. The global library remains advisory
only, never code authority.

**One project session and one witness oracle.** A `ProjectSession` is the
single root/policy/frozen/skip/content view: it snapshots file hashes into a
`snapshot_id`, refuses a read after any source change (`stale_snapshot`),
merges `rheo.toml` frozen paths into every `ChangePlan`, and supplies the root
for the resident MCP session cache; plan receipts, heal projections, and MCP
envelopes pin the snapshot. `WorkspaceView` wraps one session snapshot and
caches the shared derivations (texts, pages, tested/contracts, doc drift,
census/members, dead-code and surface ledgers, one LSP workspace); cache hits
verify the snapshot is still current, so a report never mixes snapshot
citations with changed bytes. Admission uses one declarative `OracleSpec`:
command, shell, postcondition, or file-set postcondition, with scope, timeout,
baseline policy (`strict` or `new-failures-only`), and optional red-before.
`witness::probe_before` captures baseline/red facts and tails before bytes
change; `finish_witness` executes on the after-session and emits
`Witness { spec_digest, snapshot ids, before/after digests, red_before,
red_compile, output digests/tails, outcome, summary }`. `ChangePlan` stores the
witness in `change-plan/v1`; `receipt --verify` rechecks its spec, hash,
after-images, and snapshot (and `--replay` re-executes it, including a
red-required witness); `gate --plan` requires a passed witness. The same law
covers optimize, dead-cut, heal, generate, structured/content writes, the
worktree green/red pairs recorded in `content/v1`/`diff/v1` receipts, legacy
prose/WGSL/construct/fix writes, and the MCP `change` tool.

**One operation registry; CLI and MCP are thin skins.** Every capability is
declared once as a typed request with a schema, alias table, read/write class,
CLI usage, and MCP description. CLI aliases resolve through the same table and
help prints the registry; MCP `tools/list` is generated from it, calls parse
into the same typed request, and the resident server executes operations
in-process (with an explicit `RHEO_BIN` diagnostic override for timeout tests).
MCP returns both text and `structuredContent`; `change` is the canonical
mutation tool over `ChangePlan`, while `edit`, `optimize`, and `generate_code`
remain aliases; `undo`, `verify`, and read-only `gate` share the same
envelope and status vocabulary. CLI and MCP previews of the same operation
carry the same `plan_hash`.

**The testing planner is codegen's per-case oracle projection.** A codegen
backend may attach a deterministic `TestPlan` (`rheo-code::test_plan`) of
typed actions and assertions to its `GeneratedProgram`. One runner
(`rheo-host::test_runner`) executes process/shell/http/display drivers and
text/file/sqlite/frame/OCR observers in isolated case directories and emits a
`test-report/v1` of matched/mismatch/refused observations; missing tools refuse
before write and a skipped assertion is not a pass. OCR reuses the PDF
Tesseract helper (`scripts/ocr-image.sh` + `rheo-host::ocr`) and the existing
OCR normalization for HUD text. The planner consumes the same `ProgramPlan` components, obligations,
realizations, declared controls, start cell, and score step the assembler
consumes, and selects a scenario from the core form concepts
(`rheo_reason::form`): `game_loop` for any stateful turn loop and its refinement
`maze` for bounded-board/wall-blocked/collectible/adversary/score plans. Forms
match obligations, not template or product names, and select generic trace
contracts rather than game-specific pixels. Required capabilities are inferred
from the plan's own steps, and every declared CLI command must be covered by a
case. The whole report is
previewed before write, stored under `.rheo/reports/<plan_id>.json`, and pinned
by digest (including observations) in the `change-plan/v1` receipt so
`receipt --verify --replay` re-runs the plan and compares the stable
projection. A failed pass may re-emit templates through
the same writer and re-run, capped at three iterations. A generated SQLite KV
CLI matched its three derived cases and replayed from its receipt; a rendered
Pac-Man probe matched render/input/pellet cases after fixing a piped-input race
in the loop template. These are bounded authored capabilities, not general
prose-to-program synthesis.

**Game-codegen denominator and boundary.** The authored positive corpus has two
deterministic families. A Pacman feature document with 8 explicit `FeatureSpec`
rows (1 whole-program row selecting the maze family; the other 7 rows kept as
named gaps until covered by the generated crate) generates 17 non-test bodies
and 9 passing tests, and reviews 8/8 implemented. A paddle-ball-brick prompt
selected by behavior components (`paddle` + `ball` + `brick`, never the name
"Breakout") generates 11 non-test bodies and 8 passing tests covering paddle
movement, edge reflection, brick collision/scoring, win and loss. A frobnicator
with the same behaviors has the same plan and shape; a request that only says
"breakout" still names a missing motion component. Each generated crate is
gated by its own suite and demo before write. These are bounded authored
fixtures, not a general prose-to-game generator: pong's bouncing-ball motion
remains a named missing law, arbitrary game prose is not a `FeatureSpec`, and a
manual `tmpagent` tree is not the oracle.

## 10. Domain packs and the global library

**A domain pack is data, not a second engine.** A `DomainPack` compiles
aliases, laws, terms (`kind(term, kind)`), functional keys (`key(relation)`),
partitions (`partition(name, member)`), bindings (`prose -> symbol`), declared
relations, model facts, and rules. The canonical body is hashed; an empty witness
or a property outside `associative|commutative|idempotent` refuses; a tampered
body/header refuses on parse. A pack may bootstrap from a document's admitted
definitions; it names no domain. A pack alias is a premise in the one graph; a
pack rule is a cited law (`inherits(P,C)`), so a stated `X C` is entailed by a
stated `X P` only with the pack's witness. A rule with unbound body variables is
a named gap, never a guessed premise.

**The global library is the domain.** The library is content plus one JSON
ledger; plain files and folder symlinks are the source of truth, and the caches
are deletable. `rheo add` ingests a file or folder; `ask` stat-syncs and ranks
every searchable document. A CLI term comparison, profile question, or normal
prose question ranks the searchable documents and loads one entry; it does not
answer from the whole library by default. `--reader NAME` narrows the pool to
one entry; `--all` is the explicit scope quantifier for a multi-document scope.
The service is the exception: `rheo serve` without `--reader` keeps the
whole-library scope (decision 0134). An absent library is a refusal, not a
guess. The library is the domain, not truth: every answer still carries its
source span. Within a multi-document scope, witness order is title- and
context-aware without changing coverage: a source title naming the question's
whole content term ranks first, and a trailing context qualifier (`closure in
Rust`) scopes title-matching sources while other members stay in coverage as
named clean negatives (decision 0225). Reader child processes are bounded by a
wall-clock budget and killed/reaped on expiry, so a slow source cannot hold
the reader lock forever.

**The shape model is derived form, not source text.** `rheo train library`
  and `rheo train <dir>` learn the `rheo-shape-model/v1` model in the ignored
  local `./models/shape-model.rheom` (or `$RHEO_MODEL_DIR`) with a companion
  `shape-model.manifest.json` cache of trained source hashes and extractor
  version. A shape is a canonical scheme, typed slots, normalized
  `Spec`/`Effect` or discourse-relation pattern, provenance digest/locator,
  relation edge, and tier `Inferred`. The model never stores source prose,
  verbatim definitions, or code bodies; text-free is a parse/invariant check.
  Each shape gets a structural relation (`binds_surface` to the vocabulary
  anchor, plus admitted edges), and verification replays shape hashes and
  relation endpoints. Training is append-only: unchanged files skip by hash,
  same-shape evidence merges provenance, and a changed model links its
  `parent_id`. Model-assisted use is proposal-only: a learned question shape
  may reorder existing library candidates for that form and pin its `model_id`
  in the answer envelope, but it never supplies a citation, upgrades a tier,
  or enters codegen/repair without the ordinary proof, source, test, or
  `ChangePlan` gate. The reorder is guarded: form ratio must be at least 0.5
  and improve over BM25's winner by at least 0.15, so a thin shape-mix lead
  cannot turn an attested answer into an `unknown`. `check --json` projects source shapes as `known`/`unknown`
  with model witnesses and typed slots; `generate` projects generated-code
  shape/slot proposals with `model_id` without changing the generated rows or
  the oracle gate. `rheo train usage --root DIR` reads only applied
  `change-plan/v1` receipts whose witness passed and learns a `change_plan`
  shape from row kinds/oracle scope/baseline; diffs and command text never
  enter the model, and restored or unwitnessed receipts are named refusals.
  **Construction shapes** add a `construction` scheme over the nested
  `CoreIR`/role skeleton with typed slots, phase constraints, surface-binding
  tables (manual loop vs event callback), and witnessed relation edges. LGG
  generalizes loops only when both witnesses specialize back; an incomplete
  loop or narrative "loop" never admits as `game_loop`. The bounded codegen
  consumer matches a learned `game_loop` to a request, refuses a missing role
  by name, emits one deterministic Rust crate through the existing
  `ChangePlan` gate, and verifies init-once/input/resolve/render tick tests;
  the measured fixture kills one mutant per phase.
  Source documents add slotified `rule`/`law`/`equation` form shapes and a
  bounded section index (`source`, hash, line range, form counts) carrying no
  prose. Domain extraction reads `rule`/`law`/`equation` sections when the
  index exists; absent an index it falls back to whole-source extraction. The
  form index proposes where to look and never promotes a domain by itself.

**The domain model is a scoped theory, not copied prose.** `rheo train domains
  library` and `rheo train domains --root DIR` write `domain-model.rheom` plus a
  manifest. A domain candidate must have
  typed concepts/signatures and a non-tautological law or rule compiled through
  `DomainPack`; the gate requires a replayable derivation (`lawful` and any
  extracted rule head) and refuses `no_typed_vocabulary`, `no_laws`,
  `description_only`, `tautology`, `no_derivation`, or a cross-source
  `counterexample`; prose-only typed books quarantine as text-free lexicon
  candidates (`no_laws`, terms/relations only) and incoherent candidates refuse
  (`no_typed_vocabulary`, `incoherent_theory`, `description_only`) rather than
  becoming active domains. Quarantine preserves the lexicon for later
  law/expectation assembly but never answers or promotes it. A bounded natural
  prose reader lowers single `If/When <copula/has atom>, then <atom>`
  conditionals into canonical ground `classified_as`/`has_property` rules and
  unconditional copula/has sentences into ground facts; promotion still
  requires a `DomainPack` derivation witness and a typed expectation. A
  candidate must carry a non-generic domain head and at least one law anchored
  to that head or a declared concept/kind; generic heads and rule-local
  examples refuse (`untyped_domain_head`, `unanchored_theory`). Learned
  conditional forms guide extraction only and never create domain expectations
  by themselves; construction roles and declared `requires` relations supply
  typed expectations. `rheo model retract` appends a durable retraction receipt
  that removes a domain from answers while preserving it for replay. Compound,
  negated, pronominal, and non-copula clauses refuse rather than reconstructing
  an elided subject or inventing a relation. Library folder PDFs train through their converted text
  mirrors, while model provenance stores one representative witness per
  source/shape pair (not every repeated sentence). Candidates promote only when
  they fill a typed expectation
  from existing domain or construction-shape knowledge and pass witness/rights
  gates; the `ModelPlan` receipt names the expectation, witness, and source
  digest. Unexplained candidates remain quarantined (`no_expectation`,
  `type_mismatch`). Movie/narrative text stays out of shared domains; explicit
  fictional rules are scoped `Declared` packs and never answer as shared
  knowledge. Model-only answers render the canonical structural definition
  labelled `Inferred` with `model_id` and source digests; a verbatim quote
  without a licensed source refuses `no_licensed_source`. Domain updates are
  append-only and replay refuses a version that drops an old domain, theory, or
  promotion, so an old supported answer survives. Shape-derived expectations
  record their origin shape ID and shape-model version; promotions that fill a
  construction-shape role add explicit domain→shape `CrossLink` records. Model
  verification checks both artifacts and refuses dangling or stale cross-links
  when a shape model is present. Both models share the `rheo_host::learn`
  substrate for model dirs, canonical IDs, atomic pair saves, cache checks,
  shared library/directory source collection with PDF text mirrors, and
  line-form/section parsing; schemas, verifiers, admission gates, and replay
  remain separate.

**Blessed core and branch packs are authored data, not untrusted prose.**
`domains/core.rhl` supplies upper-ontology types, relation vocabulary, core
rules, and typed `expects/3` expectations. `domains/catalog.json` requires each
blessed branch pack to name its license, curator, source, parent, and at least
one `held_out` derivation that the loader replays against the parsed pack;
library-derived entries also require a source URL, and every parent must exist
in the catalog. Branches are formal logic (forall x: Calgary, CC BY 4.0),
mathematics, calculus (OpenStax Calculus Volume 1, CC BY 4.0), Clifford
algebra, common law (Blackstone, public domain), constitutional law (US
Constitution, public domain), and WGSL (`tour-of-wgsl.md`, BSD-3-Clause).
Parent packs may declare `expects/3` roles for child branches; a pack's
expectations carry that pack's origin and cannot approve the same pack's
candidate. Blessed packs pass the same anchored-theory, `DomainPack`
derivation, expectation, verification, and retraction rules as learned domains;
skill-level external text ingestion remains separate from the canonical facts
stored in the model. `rheo train library` trains both shape and domain models
by default (core and catalog when present); raw prose books remain quarantined
or refused rather than promoted on form alone. OCR normalization and named
noise-line refusals run before text extraction so corrupted glyphs or page
furniture do not become axioms.

**Structured books are admitted by measured evidence, not manual review.**
Format-aware ingestion lowers recipes, page-form outlines/prompts, page-form
technical language headings/code declarations, generic markdown
headings/bullets/declarations, and numbered theory outlines with explicit
definition/axiom/theorem/proposition/proof/article/section blocks and
reference-style element/attribute entries into text-free typed units with
source hashes and line spans; explicit theory claims
are counted separately from recipes/signatures. Shared code-region spans
(fences and page-form code blocks) bound JS/TS and page-language declarations
so embedded examples and mathematical notation do not become declarations. Training emits source-index/current-source/auto-accepted
progress events for library runs; JSON stdout remains clean. A shared document outline owns normalized lines,
headings, fences, and recipe spans; one declarative schema table owns routes,
role expectations, cue aliases, allowed kinds, detection vocabulary, and the
built-in relation vocabulary. A deterministic structural router scores ranked
schema projections from structural density, normative heading cues, and
distinct vocabulary cues; the highest structurally supported projection
supplies schema expectations (`markup`, `language`, `shell`, `logic`,
`mathematics`, `law`) rather than authored per-domain seeds. Projection scores,
components, and cues are recorded in the admission evidence receipt; secondary
projections inform scoped cross-domain contributions. Compatible duplicate
candidates link to an existing domain as content-addressed `covered_by`
contributions without overwriting gold theory; scoped `uses_term`,
`example_instance`, and `implements_contract` links carry cross-domain evidence
without entering target packs, and explicit theory claims emit an
`asserted_claim` rule alongside the anchored `uses_component` fallback.
Shape-model sections guide domain claim exploration (`shape_forms` evidence),
and domain-discovered generic forms flow back as append-only domain-neutral
shape records/provenance while the shape model remains free of domain
semantics; multi-source shapes rank ahead of single-source witnesses without discarding
them; repeated family shapes generalize with witnessed
`generalizes`/`specializes` edges and supported cues feed form retrieval;
`--model-only` exposes trained domain answers beside a nonempty library;
retractions are append-only ledger events verified against the domain model;
canonical findings unify terms, claims, forms, and code contracts over exact
spans, and library documents attach evidence to the same finding ids;
canonical term and claim/rule fingerprint ledgers aggregate distinct-source
support with exact source spans across active domains, and conflicts become
named receipts (never silent overwrites), duplicate sources resolve to verified
`covered_by` witnesses by name or evidence overlap; training is ordered by
curiosity and admits proposals only through held-out/counterexample gates with
recorded ablations and two-way model exchanges; one append-only content-
addressed learning ledger records the events and exports model/report views
where wired; cache hits cite source observation events and verify replays
projection checks (full model-id fold tracked in tasks §3); per-source training rows record
admitted/covered_by/quarantined/refused or no-structured-surface partitions
with named causes. Automated admission records `AdmissionEvidence`
(normative blocks/sections, typed relations/rules/signatures/recipes/claims,
span replay, held-out section precision/recall from training-only roles/types,
precision bps, consistency)
once in a content-addressed model evidence ledger; candidates and domains
reference the evidence id. A pure admission-plan function decides quarantine,
retraction, expectation matching, and supersession; replay, held-out, and
precision floors gate admission, and a failed or stale domain is quarantined or
automatically retracted with a receipt. Optional `<source>.proposals.json` sidecars accept LLM proposals
outside the answer path only when each unit replays from its source line;
failed proposals remain `Hypothesized`. License metadata is provenance, not an
admission gate, because the model stores normalized logical form only.

**Local derived data.** The public tree ships authored data only. Derived
lexicons live under the user's config (`RHEO_LEXICON_DIR`), and book-derived
gold lives under `tests/golds/untracked/`; both are git-ignored. The
`derived-lexicons` and `derived-gold` features enable the local gates, and
`scripts/install-lexicons.sh`/`scripts/install-golds.sh` create the ignored
links. A book-derived corpus is never committed.

**Complex questions and logic riddles.** A prompt-only complex question is an
inquiry over declared semantics, not a library guess. Exact linear algebra and
bounded linear word-problem templates run through `plugin-linalg` over
`rheo-math::linalg` (rational RREF/determinant/rank/inverse/product/solve;
unique, underdetermined, inconsistent, singular, and non-linear are distinct
outcomes); deductive prompts compile to facts over `logic.rhl`, ordering
prompts to the transitive `order.rhl`, and knights/knaves prompts enumerate
finite truth assignments (at most 8 entities). Every accepted answer cites its
prompt clauses; an unproved inference or out-of-fragment riddle is `Unknown` or
a named disconnect. The CLI, MCP, and service preserve the full prompt and
share the same projection (decision 0222).

## 11. Surfaces and the envelope

**One contract, four surfaces.** The CLI is the composition root; `rheo-read`
is the reader binary; `rheo-serve` is the OpenAI-compatible HTTP/MCP boundary;
the MCP server exposes the same read/write/demo tools. The engine links no
plugin implementation; the CLI owns integration.
`rheo-read` does not build the LSP or bash clients.

**The envelope.** `rheo-effect` owns one answer envelope: status (`ok`,
`unknown`, `refused`), basis, rows, citations, reason codes, and a `next` step.
The CLI and service return the same key set; a sibling reader older than the
host is a `stale_reader` refusal with a remedy, not an old-shape envelope. A
refusal has a next step by construction: a command or a question. A preview
writes nothing; a write needs `--write`/`--yes`.

**How-to questions and book examples.** A contextual how-to that names a
literal file (`In bash, how do I make a file x?`) remains that file action. A
book-backed code example must match the request's artifact words (two for a
multi-word artifact, one for a single-word artifact; a generic "hello world
output" request may use the document's canonical example); a listing that
merely shares a word in its heading is refused, never replaced by the
document's opening example. A prose line after a code block ends that listing,
so extracted prose never leaks into a generated heredoc. An unmatched how-to
refuses by name instead of proposing the book's first listing. Multiple books
may answer one implicit-library how-to when each contributes a cited passage;
the answer is labelled as passages, not a procedure, and an explicit
folder/reader/file scope is never widened.

**The service.** OpenAI `/v1/chat/completions`, SSE streaming, tools/resources,
uploads, and MCP aggregation. An uploaded code document is previewed by its
adapter and is read-only; a named workspace file is written only with consent.
The service is a boundary, not a second engine: it delegates exact questions to
the engine and prose to `rheo-read`.

**The CLI by task.** `ask` routes a prompt; `report` is the read-only project
inventory; `optimize`/`compact`/`simplify` do the code work; `condense` is the
prose/project ledger; `check` verifies a target; `heal` previews/applies a
corrective repair; `generate` previews/applies cited additive codegen (and
`generate --review` is the read-only feature review); `serve` starts the
service; `doctor` checks inputs and next steps. The MCP server exposes the
same write gates as `edit` (`heal`), `optimize`, and `generate_code`
(`generate` with `document`/`prompt`, `root`, `write`; preview default). A
naked `simplify` is the local project; a naked `report` is `.`. The verb
decides the route, not a guessed intent.

## 12. Provenance, tiers, and certificates

**Tiers.** `Observed`, `Inferred`, `Predicted`, `Hypothesized`, `Hypothetical`,
`Unknown`. Observation never upgrades; an inference is labelled; a missing link
abstains. A hypothesis is not a fact, and a suppressed or speculative claim is a
candidate, not an admitted distinction.

**Spans and intervals.** Every clause has a span; a derived interval is the
intersection of its premises; `--as-of` decides state. A change is not a
contradiction. A repeated claim is one atom with many spans.

**Certificates.** `.rheom` carries the closed model, the roots, and hashes.
`check` verifies every rule step, support, tier, interval, root, and hash
without re-running the closure; a tampered step fails even if the header is
recomputed. A cut certificate records removed/retained spans, the oracle or
suite, the measured reduction, and a digest; `check cut` replays it against the
post-cut sources and reports `Tampered`, `Stale`, or `Refused`. A repair ledger
records the red/green/edit digests, the frozen covering test, the undo, and the
live witness. The illogicality receipt is one shape for a prose contradiction,
a duplicate cut, a code contract finding, and a set cut: two citations, a
derivation, and soundness.

## 13. Falsifiers, non-goals, and dzog3d

Every public function must have a test; a public function without a covering
test is a two-span finding, not a silent omission.

The project does not depend on `rheo-dzog`, `wgpu`, or `bevy`; the core is
CPU-only, and a manifest that links one is a two-span contradiction.


**Falsifiers.** The claim fails if any of these holds:

- a claim is admitted without a span, or an inference without a label;
- a contradiction is reported from one side, or a finding cites one span;
- a cut changes the claim/event/number ledger, or a condensation claims
  soundness while its re-read loses a claim, event, or number;
- a rewrite fires without its oracle, a seeded mutant survives, or the emitted
  body does not re-read;
- a candidate is used as a premise, a pack rule fires without its witness, or an
  assumption upgrades above `Hypothetical`;
- a generated tree is hand-edited, or a generated file is proposed as a source;
- a codegen `Change` row cites no requirement or oracle, omits its before-hash,
  emits `Kind::Delete`, overwrites an existing file, or is produced from an
  ambiguous prompt without a clarify response;
- `generate_code` bypasses the `ChangeSet` gate, uses a lossy prose summary as
  a codegen authority, or is described as an optimizer or a general
  prose-to-game generator;
- a dead-code cut lacks compiler + LSP + name-scan agreement, deletes an
  unversioned/dirty/non-git file, leaves a dangling `mod`/`include!`, or cannot
  be restored by the undo snapshot after a red oracle;
- an API-reuse candidate is chosen from documentation alone, comes from an
  uninstalled crate, skips a compatible project utility, guesses past a missing
  or ambiguous LSP, or breaks compilation/tests;
- a natural text states a two-premise chain and derives nothing, while an
  authored closed corpus derives its stated closure;
- a claim of speed, size, or percentage has no machine, corpus, percentile, and
  falsifier.

**Non-goals.** Rheo is not a token predictor, a chatbot that always answers, a
Prolog runtime, a graph database federation, a per-language linter, a
summarizer that invents, or a general high-level game synthesizer. It is not a
replacement for a compiler or a test suite: it is the reasoning layer that
cites them.

**dzog3d.** The graphics engine is a separate project. `rheo-algebra` is the one
GA layer, consumed read-only by a pinned public revision; a change there is
proposed and measured in dzog3d first. The core is CPU-only: no `wgpu`, no
`bevy`, no `rheo-dzog`.

The measured state, the open acts, and the losers are in `tasks.md`; the
settled choices are in `docs/decisions/`. This paper states the design, not the
current score.
