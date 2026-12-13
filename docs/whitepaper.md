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
| **Generate** | What body realizes the spec? | Prose → spec → code or route; spec → prose. | A paired `Spec`/`Body` key and the project suite. | A generator that invents a body is refused. |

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
the spec does not state refuses.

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

## 1. Purpose and boundary

The LDE is the one place truth is decided: a source becomes one canonical
complex, a query is answered over that complex, and a missing premise yields
`Unknown`. Everything else is a **proposer** or an **adapter**:

- the translator maps surface text to `.rhl` through an explicit lexicon, and is
  measured separately;
- the reader projects document evidence into facts and event rows;
- the CLI and the service are impure boundaries that read documents, approve
  plans, run commands in a sandbox, and observe effects.

A model may propose; Rheo heals the proposal against its stated goal and the
complex; the gate admits; the proof decides. The engine itself is CPU-only and
executes no process.

**The proposal contract.** A proposal is a `(goal, change)` pair. Rheo reads
the goal as a `Spec`, reads the change as a `Body`/`Spec`, and requires two
comparisons: the change must be the same operation as the goal (one
`Spec`/`Body` key, the same laws and effects), and the goal must not contradict
an attested contract, definition, interval, or frozen path. A mismatch is a
two-citation finding, not a pass. The goal is the authority: Rheo heals the
change — complete a missing test or contract, align a return or guard, narrow
an overbroad diff, repair a contradiction — and never invents the goal. An
unreadable or ambiguous goal is a typed question, not a guess; a goal that
contradicts the complex is refused with both spans, and a counter-proposal is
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
document's claim pack, and restores on a contradiction the document did not
already prove; a JSON or YAML write parses the proposed text, reports the shape
change against the existing file, and restores a document that does not
re-parse. All three refuse with the same receipt — status, reason, and the
deciding citation — and all leave the file untouched on a refusal. The gate
never admits an unreadable claim, a fragment, a malformed document, or a new
contradiction; a duplicate is a labelled cut, not a refusal.

**A class property is inherited; a comment is not a relation.** A definition
`A is B` and a class-level property `B is P` give `A is P`, with both premises
cited; a subjective adjective (`interesting`, `important`) is not a class
property and does not inherit. A class-inclusion cue (`is a kind/special/
particular/limiting case of`) is a definition `A is B`, and a reduction
(`X is important as a particular case of Y`) states `X is Y`: the comment is
not the relation. The derived property is read-only; a stated conclusion is
cut, an unstated one is a labelled derivation. A definite description (`the
<modifier> <head>`) resolves to the nearest preceding same-head named term
whose claim carries the modifier; zero or several candidates refuse, a
candidate modifier makes the alias hypothetical, and the alias never upgrades
a tier.

**A frame's complement is the claim; the voice is its tier.** `We say that S`
states S in the authors' voice; `we propose/suggest/assume`, a third-person
report (`Bohr says that S`), and a passive source (`it is implied by current
physics that S`) are candidates; `it is clear/evident that S` and `it follows
that S` are the authors' assertion. The complement is the clause, the sentence
with its frame is the provenance; a relative postmodifier is stripped, and a
`while`/`whereas` contrast is its own claim. A proposed class edge or property
is a hypothetical premise: the closure may derive from it, labelled
`hypothetical`, never as a stated distinction; the stated closure and the cut
core do not change.

**The division of labor is hemispheric.** As an engineering metaphor, the LLM
is the right brain: broad, fluent, associative, a proposer of explicate forms.
Rheo is the left brain: exact, structural, accountable, the keeper of the
implicate goal and the witness. Neither is the whole agent. The LLM without
Rheo is a draft without a witness; Rheo without the LLM is a gate with nothing
to admit. The union is the contract: propose, heal, admit. The metaphor is not
a claim about brains; it names the two strengths the system needs.

**One law, many surfaces.** The engine's object is a requirement folded over
attested spans — a claim, an effect, a contract, a constraint — not a language.
Rust is the first code adapter; prose is the first document surface. A rule that
branches on a language's syntax is an adapter rule and carries its own lexicon,
corpus, and falsifier. The judgment is the same in every surface: unify the
requirement across spans and folds; a contradiction is a counter-fold that
names the two supports; a missing support refuses.

**North star.** The long-term aim is a **domain master**: a Language Derivation
Engine that observes, verifies, compacts, summarizes, heals, and generates code
and prose from attested reason — Commander Data-inspired intelligence over
Rust, code in general, and prose, without an LLM or transformer in the answer
path. Rheo is neither a conventional compiler nor a
prose summarizer: when it optimizes or condenses an artifact, the core is not
"the shortest text," it is the **smallest set of distinctions from which the
rest is derived**. Prose and code share one relational-equational-inductive
complex and one 8-primitive algebraic contract IR (`CoreIR`), so the judgment
runs both ways: a whitepaper or feature specification projects into checked,
optimal code, and code projects back into its irreducible contract, architectural
proofs, and prose laws. Because humans and LLMs habitually overcomplexify
solutions by "divide and conquer" — multiplying local branches, copy-pasted
helpers, and repetitive prose paragraphs — Rheo is designed to ascend to the
highest common laws and fold scattered surface forms into their purest optimal
realization. The **consumer rule is relaxed for this goal**: an abstraction may
precede a corpus when it has a falsifier and a bounded claim, recorded in the
same work. This does not relax the answer path: it still admits only
source-attested or oracle-proved facts, and a projection without a rule refuses.

## 2. One complex

```text
C = (T, F, E, R, ∂)

T : terms             0-cells   typed constants & bounded algebraic CoreIR terms
F : facts             1-cells   oriented, signed, interval-labelled distinctions
E : equivalences      quotient  proof-producing congruence e-classes (v0.2; S1)
R : derivations       2-cells   Horn rules, guarded rewrites, & LGG folds with spans
∂ : boundary          proof DAG premises and conclusion of each derivation step
```

> **Boundary of what is shipped vs. planned.** In **v0.1 (shipped today)**,
> `rheo-reason` implements the flat ground-term complex `(T, F, R, ∂)` with
> semi-naive Datalog closure, validity intervals, `BranchView`, and `.rheom` v3
> certificates, while code and prose specs live in separate string-held IR
> modules (`spec.rs`, `synth_body.rs`, `optimize.rs`, `rheo-read/ops.rs`). In
> **v0.2 (the authoritative target architecture, stages `S0`–`S5` in
> `tasks.md`)**, code and prose lower into **one** relational-equational complex
> `(T, F, E, R, ∂)` over the 8-primitive `CoreIR` so the formal symbolic engine
> drives both code super-compilation and prose reasoning directly.

| Element | Meaning |
|---|---|
| `Term` / `CoreIR` | A typed constant, `?variable`, or bounded algebraic term (`CoreIR`, v0.2). |
| `Span` | A source label plus first-appearance order. |
| `Interval` | `[start, end)` over span order; an open end means onward. |
| `Atom` | Predicate, argument terms, and sign. |
| `GroundAtom` | Canonical content id: `pred(arg,arg)` or `!pred(...)`. |
| `FactSupport` | Tier, source spans, and validity intervals. |
| `EClass` | Congruence equivalence class of lawful realizations with proof-forest edges (v0.2). |
| `ProofNode` | Atom or equivalence, fact/rule/rewrite support, interval, tier. |
| `Answer` | `Proven`, `Unknown`, or `Contradiction`. |

A fact is an oriented distinction. A rule application is a proof node whose
boundary is its premises and conclusion. A proof is a sub-DAG bounded by the
query and the asserted facts. A contradiction is a fact and its negation on the
same interval; the two proof DAGs are the certificate.

The **discourse circuit** is the span-ordered sequence of clauses. The **proof
DAG** is its dependency closure. They are two readings of one state; there is no
separate circuit, knowledge graph, and trace to keep in sync.

### 2.1 The Reasoning Triad and Epistemic Boundary (v0.2 Architecture)

Super-intelligent symbolic reasoning across arbitrary domains — without learned
weights — requires more than forward deduction alone. A system that can only
deduce cannot see that two different algorithms realize the same operation,
cannot factor ten copy-pasted handlers or paragraphs into one higher law, and
stalls passively when a premise is missing.

Rheo resolves this with **one triad** over a single lattice of distinctions —
plus one boundary operator that turns `Unknown` into active inquiry:

```text
   Deduction (Unification / Datalog, ⊓)
       ⋈  Equivalence (Proof-Producing Relational E-Graph, ≡)
       ⋈  Generalization (Plotkin Anti-Unification / LGG, ⊔)
       +  Abduction (Counterfactual Branch Inquiry, Δ)
```

Each component has one precise mathematical role, one provenance discipline, and
one synergy with the others:

1. **Deduction — Unification / Datalog ($\sqcap$, the Meet / Unfolding).**
   - *What it is:* Bottom-up semi-naive Horn-clause entailment with syntactic
     unification, stratified negation-as-failure, validity intervals, and
     canonical proof DAGs (`rheo-reason`, shipped in v0.1; extended to whole-program
     code and signed prose facts in `S0`).
   - *What it achieves:* Unfolds explicate consequences from implicate laws
     (`Law + Context ⊢ Instance`), detects contradictions with two-span proofs,
     and — crucially — **proves the side-condition obligations** required by
     equational rewrites and refactorings (`pure(f)`, `total_order(k)`,
     `exact_int(T)`, `order_unobserved(xs)`, `panics(f)`, whitepaper↔code
     architectural invariants).
   - *Why alone it is not enough:* Deduction unfolds known rules; it cannot hold
     multiple algebraically equivalent realizations of an operation in one
     structure, nor invent a missing higher abstraction across scattered code
     or prose.

2. **Equivalence — Proof-Producing Relational E-Graph ($\equiv$, the Implicate Quotient).**
   - *What it is:* Native, CPU-only, fuel- and node-capped congruence closure
     over the 8-primitive `CoreIR` inside `rheo-reason` (`S1`, zero external
     solver crates), backed by a **Proof-Producing Union-Find (`Explain`
     forest)** and **AC-canonicalization** (deterministic sorted n-ary forms for
     commutative/associative operators to prevent exponential blowup). Every
     rewrite axiom is **Horn-guarded**:
     ```text
     LHS ≡ RHS   :-   dlog_obligation_1, ..., dlog_obligation_k
     ```
     An equation fires **if and only if** Datalog discharges every obligation on
     the current complex; merging two e-classes updates canonical term IDs in
     the Datalog complex, unlocking further deductions in one shared fixpoint
     (the Egglog relational e-graph synthesis).
   - *What it achieves:* An e-class is the **implicate order** of a computation
     or claim — holding all lawful explicate forms enfolded together (imperative
     loops, iterator chains, `sort_then_first`, `argmin`, per-class rescans,
     single-pass histograms, active/passive prose voices, quantifier duals
     `No A is B ≡ Every A is not B`, exact dimensional conversions). **Pareto
     `ResourceProfile` extraction** acts as the observer idempotent, projecting
     the asymptotically optimal realization (`O(n log n) → O(n)`,
     `O(C·n) → O(n + C)`, `k` passes `→ 1` pass) together with a flat,
     $O(|\text{proof}|)$-checkable equational certificate verifiable offline in
     `.rheom` without re-running saturation. This retires brittle per-idiom
     source-text splicers and replaces them with language-neutral axioms.

3. **Generalization — Plotkin Anti-Unification / LGG ($\sqcup$, the Join / Enfolding).**
   - *What it is:* The exact mathematical dual of unification (`S2`). Where
     unification computes the Most General Unifier (specializing laws onto
     instances), **anti-unification** computes the **Least General
     Generalization (LGG)** across e-classes of `CoreIR` terms or `Complex` Horn
     clauses — even when two implementations are spelled differently on the
     surface (e.g. a `for`-loop and an iterator chain that share an e-class).
     Every candidate abstraction is scored by **Distinction Core Reduction
     ($\Delta R_{\text{dist}}$)** under the irreducible-basis measure, and
     net-negative abstractions ($\Delta R_{\text{dist}} < 0$) are refused; a
     break-even abstraction is admitted and a positive one is the target.
   - *What it achieves:* Directly defeats the "divide-and-conquer" overcomplexity
     of human and LLM artifacts. In **code**, it discovers parametric higher
     laws (turning $k$ near-duplicate functions or structs into one generic
     abstraction + $k$ minimal parameter bindings, or $k$ repetitive handlers
     into one dispatch law + one data table). In **prose**, it separates two
     strictly typed outcomes:
     - *Lossless finite-domain factoring (`Observed`/`Inferred`):* collapses
       repetitive clauses over a declared finite set into one quantified law
       plus a data table with zero ledger diff.
     - *Open-world rule induction (`Tier::Hypothesized`, never auto-admitted):*
       proposes candidate universal laws (`P(?x) :- C(?x)`), immediately scans
       the complex for counterexamples (`!P(y)` rejects outright), and surfaces
       unattested instances as explicit `Unknown` verification obligations.
4. **Abduction — Counterfactual Branch Inquiry ($\Delta$, Probing the Boundary).**
   - *What it is:* Backward minimal-premise computation over forked
     `BranchView`s (`S2.4`). When Deduction returns `Unknown`, or when an
     e-graph axiom or induced law lacks an unproved obligation (`pure(f)`,
     `associative(op)`), Abduction computes the smallest consistent missing
     distinction set $\Delta$ such that `BranchView(Complex ∪ Δ) ⊢ Q` with zero
     contradictions — without mutating the base complex.
   - *What it achieves:* Turns `Unknown` from a dead end into active,
     Commander Data-style epistemic inquiry. Rather than guessing, Rheo emits a
     typed verification action: a targeted document/code lookup, a sandboxed
     falsifying property probe (e.g., testing associativity on adversarial
     inputs before admitting a domain fold law), or a single precise question
     naming the missing distinction. Unverified $\Delta$ never upgrades above
     `Hypothesized`.

**What the Triad Achieves Together.** Because all four operators act on **one
complex** and **one 8-primitive `CoreIR`**, every advance in prose reasoning
transfers directly to code condensation and vice versa:

```text
  Prose Docs / Whitepapers ──┐                             ┌──▶ Optimal Synthesized Code
  Rust / TS / Python ASTs  ──┼──▶ 8-Primitive CoreIR ──────┤    (Pareto E-Graph + table.rs
  DomainPack Axioms        ──┘         │                   │     + Datalog + rheo-math)
                                       ▼                   ├──▶ Higher-Law Refactorings
                         ONE Complex C = (T, F, E, R, ∂)   │    (Anti-Unification, ΔR_dist > 0)
                         Deduction (⊓) ⋈ Equivalence (≡)   ├──▶ Irreducible Prose Core
                         ⋈ Generalization (⊔) + Abduction  │    (Axioms + Data Tables)
                                       │                   └──▶ Two-Span Contradictions &
                                       ▼                        Offline Certificates (.rheom)
                         100% Live Mutant-Kill Oracle
                         (else UnknownWeakOracle refusal)
```

| Triad Stage | Prose Projection | Code Projection |
|---|---|---|
| **Relational Lowering (`S0`)** | Signed clauses, quantifiers, modals, definitions, intervals, spans. | Types, call graph, CFG/effects, doc contracts, `CoreIR` terms, spans. |
| **Deduction ($\sqcap$)** | Definitional + normative chaining (`A is B`, `when B, must not C` ⇒ `A must not C`); cross-doc contradictions. | Whole-program `pure`/`panics`/`order_unobserved` propagation; whitepaper↔code architectural law verification. |
| **Equivalence ($\equiv$)** | Paraphrase/voice/quantifier/unit e-classes (`No A is B ≡ Every A is not B`). | Loop fusion, deforestation, `sort_then_first → argmin`, `rescan → histogram`, dead-arm collapse via Pareto extraction. |
| **Generalization ($\sqcup$)** | Repetitive paragraphs factored into 1 axiom + data table; counterexample-checked `Hypothesized` rules. | Copy-pasted / divide-and-conquer bodies factored into 1 parametric abstraction or table-driven law (`R_dist > 0`). |
| **Abduction ($\Delta$)** | Names the minimal missing premise or unattested scope that would settle `Unknown`. | Designs a sandboxed falsifying probe or targeted doc/user query to discharge an unproved rewrite obligation. |
| **Domain Adaptation (`S3`)** | Self-bootstraps a span-attested `DomainPack` (definitions, exclusives, functional keys) from any domain's texts. | Self-bootstraps domain types, traits, symbol bindings, and probe-verified algebraic laws into the same `DomainPack`. |
| **Decidable Synthesis (`S4`)** | Emits minimal, contradiction-free specification tables from tangled policy prose. | Connects `CoreIR` to four terminating synthesizers: `table.rs` (minimal decision trees), `egraph.rs` (pipelines/loops), `reason.rs` (relational joins), and `rheo-math` (exact affine/MILP guards) — all gated by **100% Live Mutant-Kill (`OracleVerdict::Live`)**. |

## 3. Two projections

```text
Q = 0   symbolic projection   incidence/exterior algebra on the term complex
        negation = orientation; proof = chain; compaction = canonical id
Q = g   geometric projection  Cl(V, g) / PGA over region/frame vectors
        constraint = subspace; meet = ∧; join = ∨; transport = rotor
```

The metric is the projection. The symbolic stratum is the degenerate case
(`v² = 0`); the geometric stratum applies when a scene supplies a metric. Both
are Clifford constructions over different data, not two ontologies.

The default engine is `Q = 0`. Its implementation is an incidence complex over
integer ids and bitsets; the Clifford reading is the justification, not a
runtime cost. The first geometric bridge was measured and deleted: it added runtime cost with
no simplicity win. `rheo-algebra` remains the one GA layer for any future
measured case.

This boundary forbids, by construction:

- spider fusion on propositions — copy/merge applies to terms;
- groupoid composition for entailment — proofs are a directed DAG;
- PGA meet/join for syntactic unification — a separate stratum;
- a Clifford type on the default path.

**A dispatch table is one law and a row table.** A dispatch whose arms repeat
one operation is one parametric law plus a finite table of the values that
differ. The adapter owns the spelling; the engine proves the shared operation,
refuses a duplicated key or a net-negative distinction, and refuses an item
that grows under the formatter. A write is gated by a covering test; a preview
is read-only. The fold is a distinction reduction, not a line win.

## 4. The fragment

v0.1 is function-free Datalog with spans and intervals:

```prolog
sort agent.
sort document.
sort artifact.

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
- **Stratified negation-as-failure** is allowed in bodies when the predicate
  graph has no negative cycle and the predicate/arity is declared
  `closed p/n.`. A negative literal reads only completed lower strata. Absence
  is never inferred from an unclosed predicate.
- **No negative heads.** No unbounded equality axioms. No defaults. No aggregates.
  In **v0.2 (`S0`–`S1`)**, bounded-depth algebraic `CoreIR` terms and
  Horn-guarded congruence axioms (`lhs = rhs :- obligations`) enter the complex
  under deterministic depth, node, and fuel caps with AC-canonicalization —
  preserving guaranteed termination, order-independent hashes, and
  $O(|\text{proof}|)$ offline certificate verification.
- **Declared sorts** close the predicate vocabulary when any `sort` is present;
  constants and variables must stay in one sort. Sorts are labels, not a
  runtime type lattice.
- **Quoted constants** are single terms with `\\`, `\"`, `\n`, `\r`, and `\t`
  escapes; canonical keys quote every non-identifier constant.
- **Aliases are term-level.** `alias a b.` merges ground constants with a
  sort-aware gate; predicates, arities, variables, and negated atoms refuse.

Anything outside the fragment is a **refusal**, not a guess. `Refused` means the
question is malformed; `Unknown` means it is well formed and the ledger cannot
settle it. Both are non-zero exits; only `Unknown` is silence.

## 5. Why Datalog

The engine needs five properties at once:

| Requirement | Why it matters |
|---|---|
| Exact finite closure | The answer set is decidable and reproducible. |
| Provenance per derivation | Every answer points at a rule, premise, and span. |
| Retraction | Removing a premise removes exactly its dependents. |
| Checkable proof | A certificate verifies without re-running the closure. |
| Deterministic target | A translator can be constrained and scored. |

Datalog delivers these with a least fixpoint. Prolog's SLD search adds
expressiveness the core cannot audit; standalone `egg` preserves equality rather
than truth, intervals, or provenance; ASP is the natural extension when defaults
or aggregates become central, but answer-set semantics and provenance are
harder; a differential-dataflow engine is the right choice only when frequent
updates, not proof, dominate.

| Property | Datalog | Relational E-Graph (v0.2) | Prolog | ASP | Standalone `egg` |
|---|---|---|---|---|---|
| Termination | Guaranteed when function-free | Guaranteed (depth/node/fuel cap + AC norm) | Not guaranteed | Guaranteed grounding | Rewrite-dependent |
| Closure | Least fixpoint | Joint Datalog + congruence fixpoint | SLD search | Answer sets | Equality saturation |
| Provenance | Carried per derivation | Horn proofs + `Explain` forest | Meta-interpretation | Meta-programming | Not a truth notion |
| Retraction | DRed / counting / rederive | Rebuilds affected strata/e-classes | Not logical | Re-solve | Not applicable |
| Determinism | Canonical order | Canonical order + Pareto rank | Search-order dependent | Solver-dependent | Extraction-order dependent |

**Decision.** The v0.1 truth core stays a function-free Datalog fragment with a
proof DAG, stratified negation, explicit closure, intervals, and a materialized
closure. For v0.2 super-compilation (`S0`–`S1`), rather than bolting on a
second external runtime (`egg`), Rheo extends this single complex natively with
**proof-producing congruence closure** and **Horn-guarded equational axioms**
(the Egglog relational e-graph architecture): Datalog decides truth and proves
side-condition obligations, while congruence closure relates algebraically
equivalent `CoreIR` realizations inside one fixpoint and one proof ledger.
The materialized closure **is** the query table; there is no second lazy or
retrieval execution path. `Knowledge::query` resolves open atoms by indexed
scan, and a ground query is a closure lookup with a stored proof.

**Measured evidence.** At 10k facts the table uses **46.9–47.4 MB** memory-only
and **47.7–48.1 MB** with the broad query/truth harness; build is **82–96 ms**,
selective p95 **0.36–1.15 µs**, broad p95 **8.7–10.0 ms**. The lazy/SLG slice
built 5× faster and saved ~3–5% RSS but was 6–8× slower per selective query and
had no proof path, so it was deleted. BM25/BFS remain lab-only controls.
Predicate-local retraction on 10k facts is **23–27 ms p95** with state,
pointwise, and proof hashes equal to a full rebuild.

**Accepted costs.** No nested terms, defaults, aggregates, equality axioms, or
negative heads. Events are reified. Counts and exact arithmetic live outside
the rule engine; the counted rows remain the proof. A missing feature is a
refusal, not an interpretation.

**When the choice changes.** Revisit only with a measured trigger:

- a corpus whose closure does not fit the memory budget;
- a streaming workload where update maintenance, not query, dominates;
- a real defaults/aggregates corpus that the fragment cannot express;
- a retraction workload where predicate-local rederive is the measured
  bottleneck.

For defaults, evaluate ASP before Prolog. For frequent updates, evaluate a
DBSP/differential-dataflow design; DDlog is archived and is not a new dependency.
For an embedded evaluator, `Ascent`/`datafrog`/`Nemo`/`Cozo`/Soufflé` are
candidate substrates, but each would require rebuilding the proof, interval,
tier, and canonical-root semantics that are the point of this engine. Prolog
remains a differential oracle on small function-free programs, not a runtime.
An SMT solver is the same kind of oracle for contract verification: the binary
runs from an ignored differential test, no crate or dependency is added, and it
is never the answer path.

## 6. The reasoner

**Closure.** Semi-naive delta evaluation with predicate/argument indexes. Rules
are stratified; a positive body edge requires `stratum(head) >= stratum(body)`,
a negative edge requires `stratum(head) > stratum(body)`; a graph that still
grows is a negative cycle and is refused. Strata run in order. A derived fact's
interval is the intersection of its positive premises; absence is global to the
completed lower strata, not an interval complement.

**Compaction and propagation.** Fact hash-consing keeps one atom/interval with
a support set. Rule compaction alpha-renames, normalizes body order, removes
duplicate body literals, deduplicates canonical rules, and drops a rule only
when another rule has a proven substitution that subsumes it; the pointwise
closure is the gate. Unit propagation lifts ground `Observed` guards out of the
join and carries their intervals and proof roots as fixed premises. A partially
guarded rule may choose a different premise order, but canonical structural
proof hashes keep the certificate equal. On the 35-rule fixture this cuts join
nodes **19,283 → 2,119 (9.10×)** with equal pointwise and state hashes. The
reference path `Propagation::Off` remains for the gate.

**Query.** The materialized closure is the table. A ground query is a lookup; an
open atom is an indexed scan with variable binding. The CLI exposes both: `-p`
with a constant is a lookup, `-p` with `?var` prints every match with its
binding and tier. On the 117-atom case bank (`cases.rhl`, best of three wall
times, one process each): six open scans return 79 matches in 7–12 ms; the same
atoms as 117 ground queries cost 1,009 ms. A negative query asks for
explicit negative evidence; it does not prove the positive atom.

**Retraction.** Remove observed support, compute affected predicates by forward
dependency BFS, and rederive only rules whose head is affected, to a local
fixpoint. Unaffected facts and proofs are retained. The predicate-local path
matches a from-scratch rebuild on state, pointwise, and proof hashes.

**Branches.** `Knowledge::branch` creates `Hypothesized` seeds without mutating
the base. A rule consequence under a hypothesis is `Hypothetical`; `Predicted`
is reserved for forecasts. For positive assumptions over positive rules,
`BranchView` borrows the base and shares fact/proof pages, storing only the
delta. Retraction, negative assumptions, and stratified negation stay on the
snapshot path. A 100-branch, 20k-fact run costs **0–16 KB** live and **49.3 MB**
peak instead of **1.946 GB / 1.99 GB**, with equal state/pointwise/proof hashes.

**Determinism.** Atoms and rules are content-addressed. Every distinct rule
support is retained; the displayed root is selected by tier, then structural
node hash. The proof hash is structural: each node is hashed from its atom,
tier, interval labels, span, rule, and sorted premise hashes; node hashes are
sorted before the final hash. Insertion order and numeric node ids do not affect
it. FNV-1a is the current hash; a stronger hash is a later hardening decision.

**Answer.**

```text
Answer = Proven { tier, certificate, spans }
       | Unknown { missing }
       | Contradiction { left, right }
```

`Unknown` is an outcome, not a fact label. A stale observed fact is still
observed.

## 7. Architecture today

The workspace is split so the engine stays a library and the CLI is the primary
composition root; the service and the simplification router are the other
impure boundaries.

| Package | Role | Depends on |
|---|---|---|
| `rheo-reason` | parser, closure, proofs, certificates, shared support status, engine tools | `rheo-algebra` only |
| `rheo-host` | query sessions, answers, documents/resources, certificates, command help, bash plans | engine, library, plugin-bash |
| `rheo-effect` | one answer envelope, `Basis`, page/effect/fragment IR, the artifact catalog | `plugin-api` |
| `rheo-build` | typed Goal → Artifact solver, HTML/Rust renderers | `rheo-effect`, `rheo-read` |
| `rheo-serve` | local HTTP/OpenAI/MCP adapter and `rheo-serve` binary; `/mcp` aggregation | engine, host, `rheo-tool` |
| `rheo-tool` | exact-name tool catalog, `ToolCall`, bounded planner (`Shape`), MCP registry, policy | `rheo-effect` |
| `rheo-code` | language-neutral code reader, program assembly, span-certified transforms, proposal IR | `rheo-effect`, `rheo-reason`, `rheo-ts`, `rheo-py`, `rheo-rust` |
| `rheo-simplify` | `TargetKind × AskIntent` router, compaction projections, and safe save | engine, `plugin-api`, `plugin-lsp` |
| `rheo-cli` | `rheo` binary, `ask`, `agent`, `serve` wrapper, plugin host, repair, library | engine, host, `rheo-tool`, `rheo-code`, plugins, library |
| `rheo-read` | document reader library + `rheo-read` binary; rows carry a support tier | engine, `plugin-api`, `plugin-formalities`, `rheo-effect`, calc/LP, math |
| `plugin-api` | capability traits, contexts, open plan steps, verifier types | no runtime crate |
| `plugin-bash` | shell clause compiler and sandbox executor | `plugin-api` |
| `plugin-lsp` | LSP client, code model, edits, discovery, language profile | `plugin-api` |
| `plugin-calc` | exact arithmetic and units | `rheo-math` |
| `personality-plugin` | declared persona: name, identity, traits, preferences | `plugin-api` |
| `world-plugin` | UTC time, date, day, year (civil-from-days) | `plugin-api` |
| `plugin-lp` | robust LP/MILP prompt projection | `rheo-math` |
| `rheo-probability` | exact probability spaces and seeded rolls; `pre` plugin | `rheo-math`, `plugin-api` |
| `rheo-math` | `BigRational`, units, `Spec`, MILP | pure Rust |
| `rheo-library` | global library and BM25 ledger | pure Rust |

```text
rheo-reason  ←  rheo-host  ←  rheo-cli  →  plugin-*  →  plugin-api
     ↑              ↑  ↖          ↘
  rheo-algebra   rheo-read  rheo-serve   rheo-simplify
```

The dependency rule is strict: **the engine does not link a plugin**
*implementation*. `plugin-api` is the shared capability-traits leaf — an
API, not a plugin — and the engine may link it (decision 0204), as
`rheo-effect` already does. The CLI package owns tool integration; the
reader package owns document extraction and query.
`rheo-read` does not build the LSP or bash clients.

Three data flows:

```text
.rhl source ── parser ── closure ── proof/certificate ── CLI answer
text ── translator (lexicon + candidates + gate) ── .rhl
document ── CLI extraction ── rheo-read (profiles/discovery) ── typed Reply + row support
prompt ── CLI plugin host ── Claim/Plan ── approval ── StepHost sandbox ── verifier
OpenAI/MCP client ── `rheo serve` ── engine query or workspace resource
artifact + prompt ── rheo-simplify (TargetKind × AskIntent) ── projection ── invariance gate ── keep / compact / prune / refuse
```

**One contract, two answer projections.** The CLI and reader share `plugin-api`
contexts and capability traits, but they are separate processes with separate
registry instances. The CLI's pre/fallback answer is `PluginAnswer`
(text/JSON/exit); the reader's answer is a typed `Reply` carrying verdict, rows,
scope, proofs, and a support tier. `rheo-reason::support` owns the shared status
vocabulary (`supported`, `provenance`, `unknown`); the profile reader adds
polarity, attribution, and modality on top, while `rheo-read` checks roles and
mentions only. A single registry would have to flatten proof-bearing
answers or merge the reader's document pipeline into the CLI; the split is
deliberate. A shared registry is only worth it if the capability sets overlap
substantially or the projections drift.

**Persona and world.** A profile question (`what is your name`, `who are
you`, `what do you like`, your traits) is answered before any ledger by
`personality-plugin`, whose profile is declared — name Rheo, genderfluid,
precise, literal, honest about uncertainty, no appetites, a preference for a
precise question and a well-formed proof. A clock question (`what
time/date/day/year`) is answered by `world-plugin` from the system clock in
UTC via civil-from-days, with no network. Unrelated prompts fall through; the
matcher requires a question form, not a bare word (`creation date` is not a
clock question). Neither plugin calls a model.

**A courtesy is not a claim.** A leading courtesy (`hello`, `greetings`, `good
morning`, `thank you`, `please`) is stripped before routing, so `Hello, what is
Germany?` reaches the ledger as `what is Germany?`. A prompt that is only a
courtesy is answered as a `Remark`: it carries no span, no row, and no claim.
The cue list is closed and lives in `plugin-formalities`, so the CLI persona
and the reader answer the same way.

**Probability is a count; a roll is a sample.** A finite *space* is one or more
independent, equal-likelihood coin or die trials, possibly mixed (`1d6 + 1d8`,
`2d6 and a coin`). A probability question is answered by exhaustive enumeration
over that space, in exact rationals, and the answer names `favorable/total` and
the reduced fraction; the enumeration cap is 1,000,000 outcomes, above which the
question refuses rather than samples. An event is an atom (face, sum, or
all-equal), a count range (`exactly k`, `at least k`, …, with one/any/all as
special cases), or a Boolean composition (`not`, `and`, `or`). A bare space is a
roll; `space: event` is the canonical probability form. A roll is drawn from the
same space by a seeded generator (SplitMix64 with rejection for an unbiased
face), prints its seed and a replay line, and is labelled a sample, not an
observation. A repeat lives in the sentence (`roll 3d6 5 times`, `roll 2x 3d6`);
`--seed N` is the reproducible flag. A stated seed (`Seed 42.`, `the seed is
42`) is a session soft fact: it is removed from the prompt and appended to a
later probability or roll prompt that states none, so the conversation's own
history is the memory. It is not persisted. The surface grammar is closed —
nouns, `NdM`, number words, parity, comparisons, lists, sums, doubles, counts,
and Boolean composition — so an unmapped phrase falls through and an ambiguous
face (`two dice show a 1 or 2` without a scope) refuses with lawful rewrites. The
plugin runs before `calc`, and the service's pragmatic path calls the same
`answer`, because a dice prompt is not arithmetic. One code projection composes
the law: a typed page is text, effect, and fragment parts, and a Rust server
carries one page plus an optional route. The chance row renders a std-only server
that rolls per request and carries the seed in an HTML comment; the page's space
and the prompt's roll are one space. Decision
[`0161`](./decisions/0161-probability-and-rolls.md).

**A law pack is the only learning, and it is offline.** A pack is a
digest-pinned list of laws — each with its obligations, the measurement that
admits it, and its measured reach — built from named corpora and loaded
read-only. It carries *form* (reason, logic, laws), never content: no sentences,
no identifiers, no user data. A tampered body refuses by digest, and a law the
corpus never exercises stays `0` and is counted as unmeasured rather than
hidden. There is **no runtime store**: no bundle identity, session, epoch, LRU,
or promotion daemon; a clarification stays `user_attested` for its session.
An LLM quantises common patterns into continuous weights and answers by
similarity; the pack quantises reason, logic, and laws into an inspectable
symbolic form and answers by proof — a law can be cited, disputed, and revoked;
a weight cannot. Decision [`0205`](./decisions/0205-offline-law-packs.md).

## 8. Translator

The translator is a separate, measured stage:

```text
translate(schema, lexicon, subject, text, span)
    -> Clauses | Candidates | Ambiguous | Refusal
```

The translator is **per surface**. A phrase maps to the sentence the target
adapter actually reads; an idiom of another language (`*value`, a tuple,
`iter().enumerate()`) is not a TypeScript sentence, and emitting it as one
produces code that does not compile. A shape the adapter has no sentence for
refuses by name rather than borrowing the other adapter's spelling.

A clause is never asserted without a span. Predicate names are schema-defined;
a paraphrase maps to the same predicate only when the definition matches,
otherwise the translator refuses. There is no string similarity, stemming, or
embedding fallback.

**A claim's identity is its clause; its sentence is provenance.** A multi-clause
sentence yields one clause parse per clause, each carrying both the clause and
its parent sentence. The clause is the comparison and certificate span; the
sentence is the citation. A ledger writes both, and an older ledger with only a
quote reads that quote as the clause. This is what lets coordination
(`..., and ...`) be read without conflating two claims: the clauses share a
citation, not a truth value.

The translator is also the gate between a natural phrase and a clause
sentence. Its answer is **three-way**: a mapped sentence, `NotAPhrase` (no row
matched, so another law may read the sentence as a clause), or a refusal for a
phrase it *recognised* but cannot map. Only `NotAPhrase` reaches the raw
clause projector; a recognised refusal is final, so plain English can never be
re-read as an invented clause. The rows that are language-neutral (a count
class, a non-name subject) refuse in every adapter, so a language without the
row cannot silently invent one.

A definition discovered in the document can license a new constant:
`discover_definition(sentence, predicate, evidence)` parses `X is/means/refers
to Y`, and `DefinitionalGate::from_discovered` attests the
`(predicate, constant, span)` pair. A declared `DefinitionCues` table
(`cue<TAB>predicate`, longest cue wins) infers the predicate when the caller
does not supply one: eight real Go definitions yield eight predicates and one
gate; five real Rust definitions yield five predicates and one gate. Measured:
8/8 and 5/5 held-out subjects, 8/8 and 5/5 unlisted refusals, precision =
recall = 1.0. A definition licenses its value; a new value refuses. A **value
synonym** is licensed by a separate lexicon row, not by the gate:
`discover_value_synonym` parses `X means Y`, and
`Lexicon::add_constant_synonym` maps `Y -> X` under a declared predicate.
`discover_value_synonym_auto` infers that predicate from the lexicon: the
canonical value must be a constant under exactly one predicate; no value,
several predicates, or no cue refuses. On the real sentence “Tantra means
continuum.”, `continuum` becomes a surface for `tantra` and `is_a` is derived
from `constant is_a "tantra" tantra`; 6/6 held-out positives and 6/6 unlisted
refusals. A second real definition, “the basic root of the word implicit means
‘enfolded’” (*The Undivided Universe*), licenses `enfolded` for `implicit`
under `names`. With the Dzogchen definition in one lexicon the family spans
**two predicates, 6/6 positives and 6/6 unlisted refusals**; the article frame,
quotes, and trailing clause are normalized, and a cupless frame refuses. A
surface already mapped to a different value refuses. `DefinitionalGate::from_labeled_text`
derives category/context constants from a document plus the lexicon's relation
labels. On the full HTML5 book it heals PDF line wraps and skips quoted/prose
fields, reproducing exactly the committed 16 `(predicate, constant)` pairs;
measured with the derived gate, 12/12 held-out positives and 5/5 undefined
refusals. The gate is evidence, never a similarity vote.

A candidate is `Hypothesized` with a basis:

```text
Basis = Lexicon | Definitional { predicate, constant, evidence }
```

`admit` validates the predicate, arity, constants, and subject. A `Lexicon`
candidate is exact evidence. A `Definitional` candidate is admitted only when
the source-attested gate names the same `(predicate, constant)` with non-empty
evidence. Admission promotes the clause to `Observed`; a rejected candidate
leaves no fact.

The closed 300-record HTML5 lexicon scores P = R = F1 = **1.0000**, with every
clause span-attested. The held-out 287-record split, the definitional gate, and
the local-model proposer are measured separately; the proposer is never the
authority. Details are in
[`decisions/0005`](./decisions/0005-translator-gold.md),
[`0009`](./decisions/0009-heldout-translator.md),
[`0012`](./decisions/0012-definitional-gate.md), and
[`0013`](./decisions/0013-model-proposer.md).

## 9. Reader

`rheo-read` is the document layer. It owns document reading, profiles,
no-profile discovery, entities, events, roles, scopes, claims, question shapes,
and reader certificates. It returns a typed `Reply`; every answer row has a
page/quote proof or an event id.

Current capabilities:

- profile-driven entity, relation, role, scope, and narrative questions;
- no-profile discovery over indexed text;
- definition claims, passages, consensus/abstention, first/count/threshold,
  yes/no, comparison, and counterfactual question shapes;
- procedural passages from exact/articulated phrases or a local 12-token
  content window; a matched entry expands to its local section and a
  next-page `Example` block is cited as its own row; trailing `with`/`in`
  context falls back to the attested core and is named as unattested; no
  procedure is invented. Where one source region attests an ordered
  imperative or enumerated sequence, the steps are cited verbatim in
  attested order (numbering, sequence adverbs, adjacency) attributed to
  the source, with any numbering gap named — never bridged, and never
  restated in the reader's own voice;
- exact calculation and LP/measurement answers through `plugin-calc`,
  `plugin-lp`, and `rheo-math`;
- `reader 1` certificates and check-authenticity verification (the old rebuild
  flag is gone; the check verb verifies every step without re-running it).

**Nine inference forms, one fragment.** A guarded claim (`When C, S` or
`If C, then S`) and an asserted condition `C` derive `S` (modus ponens); the
same conditional and an asserted `not S` derive `not C` (modus tollens). Two
stated conditionals `A -> B` and `B -> C` derive the chain `A -> C`
(hypothetical syllogism); both premises are rules, not conclusions, and the
derived conditional is a rule, so it never cuts a stated claim. Contraposition
derives `not B -> not A` from a stated `A -> B`; the receipt cites the
antecedent guard and the consequent claim, and a negative or fragment side is a
named refusal. A constructive dilemma (`A or B`, `A -> C`, `B -> D`) gives
`C or D`; all three supports are cited, the third in `extra_spans`, so the
receipt never loses a premise. A destructive dilemma (`A -> B`, `C -> D`,
`not B or not D`) gives `not A or not C`; the negative disjunct is matched by
its positive base, and all three supports are cited. Exportation
(`(A and B) -> C`) gives `A -> (B -> C)`; the guard is a two-part conjunction.
Material implication (`Either not A or B`) gives `A -> B`; the disjunction is
the premise. Double negation (`not not A`) gives `A`; a negative factive frame
(`It is false that S` / `It is not the case that S`) projects the negation of
`S`, so a double negative yields the positive. A contracted inner (`it's`) is a
normalization gap.
A
proposition's identity is its subject and its predicate object; the auxiliary
(copula or modal) carries tense and mood, not identity, so `will bark` and
`did not bark` are the same proposition `the dog barks`. A negated subject, a
content-verb negation (`cannot crack`), a negated consequent, or a conclusion
line is a named refusal, never a premise. Each derivation carries the
conditional's span, the premise's span, and its form; a repeated rule is one
atom with many spans, and a premise in another paragraph is another argument.

**A sentence's `therefore` is a local derivation.** `A is B, B is C, therefore A
is C` is one sentence with two premise clauses and a conclusion clause: `,
therefore` (and `, thus`, `, hence`, `, consequently`) is a clause boundary when
both sides carry a clause, including a copular clause the verb lexicon does not
list. The conclusion is provenance, not a premise; a local `therefore` is a one-premise
derivation, and a two-premise class chain is checked by `definitional-chain`.
It is marked entailed only inside the sentence; a different subject, or an object
before the marker, does not derive. A natural
text that states its closure is sparse; the measured state is in `tasks.md`.

**A parenthetical closure and an NBSP are surface, not a new claim.** A
parenthetical that contains `therefore` is its own clause context (`as in:`,
`e.g.,`, `for example,` stripped), so the surrounding prose keeps its claim and
the closure is read inside the aside. A non-breaking space is a space, so a
label colon (`Premise 1:` followed by an NBSP) splits like an ASCII label.
Neither invents a premise; an example block still owns its premises under the
example law.

**A purpose and an evidential frame are premises.** `In order to C, ... would
require that S` is a necessary condition `C -> S`, and `It is clear that S`
asserts `S`; the evidential frame is meta-discourse, not the claim. A
parenthetical adverb inside a negation (`not, in general, X`) and a reference
adjunct on the subject (`X as given in (11.2)`) are provenance, not identity.

**A demonstrative implication is the nearest claim plus a stated
implication.** `This implies that S` takes the nearest preceding complete
declarative claim as its antecedent; a relative-clause fragment or an
imperative is not a claim, so the antecedent refuses. The antecedent is the
nearest sentence, not a resolved semantic referent, and the page states the
implication. The matrix verb is the content verb before `that`, not the
auxiliary inside the complement (`This implies that the particle can ...` is
about `implies`).

**A requirement is a distinction, not a hedge.** The claim class's candidate
gate is epistemic (`would`, `could`, `might`, `perhaps`, and reported/thought
frames); a deontic `must`/`shall`/`should` asserts a requirement, so it is
admitted. The event projection still treats a modal event as hypothetical,
because a requirement is not an observed event. The candidate class itself
stays visible, not admitted (rule 29); this law only refines which sentences
are speculative.

**A public function's name verb is a promise.** Its body is the realization:
a `get`/`read`/`find`/`is`/`count` name over a writing body, or an
`add`/`remove`/`set` name over a read body, is a two-citation `contradicted`
row. A local accumulator (`sum +=`) is a reduce, not an external add. The
declaration line and the first body line are the two citations.

**Public-function coverage is the CLI's code scan.** `report <dir>` reads the policy's “every public function must have a test” obligation, scans the workspace through the LSP code model, and joins each untested function at `file:line`. The reader does not link `plugin-lsp`: `rheo-read --public-tested` refuses and points to `report <dir>`. A cross-file call with several definitions is ambiguous and refused, never resolved by coincidence; a scoped obligation is refused rather than widened.

**Essential signatures across prose and code.** A documentation sentence
(`The first_word function takes a string and returns the first word`) and a
source declaration (`fn first_word(s: &String) -> usize`) both state name,
arity, and return kind. `signature::compare` derives both and reports a match,
a field mismatch with two citations, or a refusal when a type is outside the
declared kind table (`string`, `number`, `bool`, `unit`). A method receiver (`&self`) is not an
argument, and `returns nothing` / `()` is the unit kind. A tuple or pair
(`(relpath, score)`, `(rewritten, count)`) is its own structural kind when a
cue word (`tuple`, `pair`, `triple`, `quadruple`) or a **matched** parenthesis
group with a top-level comma states it; a call (`f(a, b)`) and two separate
groups (`e^(self), (…)`) are not tuples. The
prose kind is read from a capitalized `Returns`/`Return` clause only, cut at the
sentence break; kind cues are tokens, not substrings. An `Option<T>` or
`Result<T, E>` source agrees with a prose summary that names the payload `T`
(the doc names the success value, not the wrapper). A declaration's return is
read **after** the parameter list, so a `FnMut(..) -> bool` bound cannot supply
the return; an explicit `` `Result` `` in the clause beats a `Some` in a
callback clause. The automatic corpus is an **agreement** measure, not an
illogicality detector: 327 stated docs, 266 agree, 3 disagree, 58 refuse. Of
the 3 disagreements, audit finds **one** true doc/code contradiction
(`Wtf8::as_str` says `None`, the declaration returns `Result`) and two forms
the cue table does not read (a tuple stated in a preceding summary; a tuple
stated by conjunction). A payload-kind check was
measured and deferred: it exposes one false agreement in 326, and that case is
a tuple-cue artifact, so the term-level payload is a structural unification
rather than a numeric gain. The same bridge runs over
the repository's and the toolchain's doc comments: the name comes from the
adjacent declaration, the prose supplies only the fields it states, and a
stable hash splits the pairs. This is the smallest
prose↔code correspondence: it reasons about the function's essential shape, not
its body.

**The body is a third projection.** `signature::kind_from_body` reads the
value a body constructs: a literal, `Some`, `Ok`/`Err`, a tuple, or `()`.
A field, a call, or a control-flow expression refuses, and every `return` must
agree with the tail. A body kind confirms the prose only under the payload law
(a doc that names `T` agrees with `Ok(T)`). The yield is the finding: of 2,648
documented functions, 326 state a kind and **10** have a body the scan can
classify; all 10 agree (held-out 4/4). Real prose states an essential function
the construction does not repeat, so this is a smoke test, not the 100+ pair
benchmark; that set needs hand labels or new prose, not a wider scan.

**The code surface is one law.** A function's name is the name the tool
prints: a name that occurs once stays bare, a repeated method is
owner-qualified (`Item.label`), and a bare duplicate refuses with the qualified
forms the adapter can see, never with a dead end. The source's own terminator,
not a method's name, decides whether a call is a step or the body's value: a
method's name is not its return type. A write re-reads its own emission and
refuses if it states a different sentence than the one it was given. A
directory that reads no file with an adapter refuses rather than reporting
zero, because a silent omission is a false answer.

**A statement's terminator is form, not mechanism.** The IR carries a
`Terminator { Terminated, Open }` on a statement and a `tail_terminator` on a
sequence; the key and `CoreIR` ignore both. A reader records the source's own
terminator, a writer emits it, and a semicolon-free JavaScript block stays
semicolon-free. A fold or reduce is a declared translation, not a terminator
loss; a writer that cannot state the terminator refuses rather than guessing a
`;`.

**A document sentence is a predicate effect.** A declarative sentence projects
to one `predicate` `Effect`: the surface subject, relation, and object, and a
line `Span`; `render` is its own sentence. The reader is line-aware — a
heading, table row, code fence, question, claim-free sentence, or a subject
crossing a hard wrap is a named `Skip`, never a silent omission. The relation
is the caller's verb lexicon, with one preference: an auxiliary or copula
(`is`, `are`, `was`, `has`, `do`, a modal) is the relation when the sentence
has one, so a plural noun that is also a finite verb form (`models`) never
becomes the relation ahead of `are`. The lexicon supplies a content verb only
when no auxiliary occurs. The engine supplies no verb table of its own, so a
lexical misparse is still `Observed` and keeps its span. A hard wrap or a run
of space is layout: the claim is the canonical sentence and the span is its
first line.

**Documented contracts.** A doc block's `# Safety` and `# Panics` sections are
pre/postconditions. `# Safety` (an exact heading that states an obligation:
`must`, UB, a valid pointer, the caller) requires `unsafe fn`, with two
sound scopes. A section whose first sentence makes the *call* safe and places
the obligation on the result (`wrapping_offset`: "This operation itself is
always safe, but using the resulting pointer is not.") is not a caller
precondition, so a safe declaration is consistent. A private declaration's
`# Safety` is an internal invariant, not an API contradiction: it is `Unknown`,
not a violation. `# Panics`
requires a panic-capable site in the body — a macro (`panic!`, `assert!`), a
failing `unwrap`/`expect`, or an index — or a callee that does. A body with no
explicit site but with arithmetic or an unread macro is `Unknown` (the panic may
be an overflow or a macro expansion), never a violation. A
same-file call resolves directly; `self.`/`Self::` prefer the file; a call
whose name is unique across the workspace resolves cross-file; a struct-field
call (`self.data.reserve`) resolves the field's base type from the owning
`struct`, then `impl Type { fn name }`, and **not** a same-named method on an
unrelated type: a `Vec` method in another file is not evidence for
`self.vec.reserve`, and `Vec::with_capacity` is not `String::with_capacity`; a
type-qualified call resolves by `(type, name)`; a `type Alias = Target;`
canonicalizes the field type before the lookup. A call is evidence only when **every** possible target reaches a
panic; a name with a quiet alternative refuses, and a name with several
definitions is satisfied only when all of them panic. Reachability is a least
fixpoint, so recursion terminates. The doc span names the documented
definition, so a same-named overload in the same file is not its subject. A
method call targets an `impl` function only; method syntax prefers an inherent
method over a trait method, a type-qualified call does not, and a module-path
field type (`base::HashMap`, which is hashbrown's type, not std's) refuses.

Types are **terms**: a name with arguments (`Option<Guard>`, `Vec<T>`, `slice`).
A receiver expression is a term — `self`, `self.field`, a typed local, or a
call whose unique target declares a return term with the impl's parameters
substituted (`impl<T> Wrap<T> { fn get(&self) -> T }` with `Wrap<Guard>` gives
`Guard`). A chained call `w.get().reserve()` therefore resolves on `Guard`. A
path (`base::HashMap`), a deref (`**self`), a range, and an associated call are
not terms and refuse.

Scope is a projection of its own. A parameter or a `let` binding is **not** a
workspace function: a call to a local name never resolves by name, so an
unrelated free `f` cannot satisfy a call to a local closure. A local with a
written type (`buf: Buffer`, `let inner: Buffer`) resolves that type's method —
and only that type's method: a same-named method on another type is not
evidence for a local call. A tuple destructuring binds each name. A lowercase `receiver::name(..)`
is a module call, not a type call, and resolves to a free function; a
`workspace_name` node keeps its `impl` owner so its own `self.` calls still
resolve. Three receiver forms are typed without a written declaration:
`let x = &self.field` takes the owning struct's field type, so the local's
methods resolve; a tuple-struct body gives fields `0`, `1`, …; and `[T]` /
`&[T]` map to the `slice` owner, the type whose `impl<T> [T]` block holds the
method. A struct's generic list is skipped before the body delimiter, so an
`Fn(..)` bound is not read as a tuple field. A `#[should_panic]` test is a witness, across
files when the name is unique. An unresolved field type, a callback value passed
to a callee (`T::lt`), or a declaration-only function refuses. `# Safety Note` and “this method by itself is safe” are
informational, not contracts. The law is lexical and sound: it witnesses that a
documented failure shape exists, not that its condition is the one that fires.

**Subject-verb-object negation.** When a verb has no state projection, or its
projection belongs to the object, the claim is a relational fact keyed by
`verb + object head`: `X causes Y` and `X does not cause Y` contradict. The
same scope and quality laws apply. A quantified subject keeps its quantifier
(the verb path had stripped `some`); an active transitive with a `by` is left
alone, and a prepositional adjunct (`married in 1995`) is not an object.

The verb selector is syntactic. A noun form followed by a **finite** verb
(auxiliary or inflected, detected with the lexicon's lemma) or by a preposition
with a later verb belongs to the subject (`cracking one's knuckles causes`,
`eating amounts of soy does not cause`). A gerund or participle followed by a
content head and then a verb is a compound modifier (`swallowed chewing gum
takes`). Noun lemmas come from WordNet's noun index and exceptions, cached with
the verb sets; the cache format is versioned.

**One clause, one matrix verb.** A noun that is also a verb form is not finite
without an auxiliary or an inflection. The clause reader selects the matrix by
its subject and object shape, not by the verb inventory alone: the subject must
end in a noun, pronoun, or name; the object must begin a noun phrase; a copula
owns its clause, and a noun before the copula belongs to its subject. A
sentence may carry several serial predicates, so the **event projection keeps
every candidate** while the **claim projection keeps one matrix relation per
clause**. The distinction is a projection of one parse, not a second grammar.

**Scope and quality are laws, not word filters.** A claim is compared only
with the same proposition: a quantified subject (`some`, `most`, …), a
superlative comparison class (`largest hot desert` vs `largest desert`), a
dose or amount qualifier (`in large doses`, `at low doses`), and a version
scope are not the same claim; a subjective adjective (`best`, `beautiful`,
`boring`, …) is not truth-apt, so the sentence ends without a fact and the
document refuses. The copular state is the object after a determiner
(`the largest …` no longer reads as the state `the`). The laws must not
over-refuse: direct copular positives stay contradictions, and the original
40-pair gold stays exact.

**A copula's object is its own clause.** A depth-zero `;` ends it, and a
depth-zero `,` ends it when an independent clause follows (a copula in the
remainder). A list (`a tool, a language, and a library`) has no clause and stays
whole, so the head's negation never reaches a later conjunct: `A loop is not an
unknown shape, and a sequence is a body` is one negative claim, not a negative
claim about the sequence.

**A copula can be denied.** `X is not Y` is one negative candidate; the copula
is the denied predicate. A content verb after `not` keeps its own predicate
(`was not possessed by` is a passive, not a copular denial). A negative
candidate is visible and never a cut.

**A copula predicate has a kind.** A copula that is not the article/plural
definition is a **property** (a bare predicate adjective or hyphenated shape),
a **value** (a numeric or proper value), or a **state** (a clause complement or
progressive). Each is its own claim kind; a clause complement is never flattened
into a definition, and a bare noun is not a property. A predicate adjective is
checked against the adjective lexicon before the same surface is read as a
noun; a manner adverb before a determiner (`is understandably a welcomed
addition`) is a comment, not a definition. A contrast apposition
(`X <verb> Y, not Z`) reads the positive clause and adds one negative candidate
with the same predicate.

**A relative clause is part of its subject span.** In `All that is clear about X
is that ...`, the relative clause belongs to the subject and the matrix copula
is the one after it; a complementizer `that` after a copula (`The risk is that
it is wrong`) is not a relative subject. A coordinated subject keeps its
leading determiner (`a and b`, not `and b`). The subject is one named span, not
a prefix of convenience.

**A subject appositive is a modifier, not the subject.** In `The implicate
order, a holistic order, is universal`, the matrix subject is `implicate
order`; a content verb does the same (`... unfolds the whole` -> `implicate
order | whole`). The appositive is neither part of the subject nor a second
claim. A coordinated subject (`the cat, the dog, and the bird are`) is not this
shape: the matrix verb after the second comma is the guard.

**A glossary/definition table row is a structural skip.** A row separated by a
tab or a column gap is data, not a clause; the reader records it as `table row`
and admits no claim. The row is kept in the render, like any other table row.

**A contradiction needs two claims.** One sentence that yields both a positive
and a negative fact (a `no` subject and an affirmative clause) is not evidence
against itself; the report would quote one span twice. The pair requires two
distinct claims.

**Quoted speech is attributed, not asserted.** A quote with an attribution, or
a reporting state, is not truth-apt; two dialogue lines by one speaker are not a
contradiction. A past-tense action with no year across pages is a **revision
candidate**, not a denial: the narrative may have moved between the spans. A
genuine state contradiction is not downgraded without an interval.

A **pedagogical example** has the same shape: a heading (`Invalid example`,
`Valid example`), a cue block (`Here is an example:`), a list heading (`Ten
Examples ...`), a paragraph-tail cue (`Recall this one:`), or a quoted example
owns the following premise/conclusion block, and the block's claims are
candidates, not factual premises. A reduction or chain must not use an example's
conclusion as a premise; a logic worksheet is a text *about* arguments, not a
closed factual spec. The natural core is illustrations and examples, not a
factual closed taxonomy: a factual closure corpus is the missing consumer, and
its measured state is in `tasks.md`.

**`never ... without ...` is a necessary condition, not a denial.** "A clause is
never asserted without a span" does not contradict "The clause is a span." The
negative fact is a condition on assertion, not a negative predicate; it is not a
polarity pair.

**A known true positive is the positive path of the receipt.** The consistency
gold pairs `The door is open.` with `The door is not open.` The check returns one
pair; the receipt names both spans, the positive/negative derivation, no cut, and
soundness. A contradiction is a finding, not a rewrite. A **multi-cut rewrite**
has one receipt per cut: the Rust book's sound render carries 14 two-citation
duplicate receipts and a cut ledger row for each.

**A code-like sentence is data, not a prose event.** A struct literal or worked
example can look like a subject-verb-object line; it is not an asserted event.
The event projection filters code-like sentences while the claim projection
keeps its measured set. The full Go book compacts soundly under this boundary.

**An escape is part of the string, not the arm boundary.** A match arm's quoted
value may contain an escaped quote and a comma; splitting there invents an arm
without `=>`. The syntax reader tracks the escape, and rheo explains its own
`separator_key` arm rather than refusing it.

**A page-local code example is not a document-wide subject.** "This code
compiles" and "this code does not compile" may describe two examples on two
pages; the deictic referent is local. A contradiction over a deictic sentence
requires the same page. Multiple duplicate cuts are each stored as their own
two-citation receipt.

**A fragment subject is not a contradiction; shell code is data.** A subject
ending in a function word (`own the`) is a parse fragment, not a term. Shell
statements are code-like, and second-person subjects are page-local. A table or
script that yields both "you own the file" and "you do not own the file" is two
branches, not a denial. A table/number compaction that loses a row is still
unsound; the refusal carries the counts and the first lost claim, event, and
number, and a clean document has no refusal.

**A sound render keeps an unproven cut.** The clean render is the source bytes
minus the cut spans for every page; reflowing a page to its kept sentences loses
table columns and line-sensitive rows. A table row is data: a sentence with two
or more column gaps is outside the invariance claim and number ledger, and a number's
identity is its unit, dimension, value, role, and subject, not the sentence that
carries it. A cut is legal only when the rebuilt ledger is unchanged. When it is
not, a duplicate, a meta-discourse sentence, or a table header is retained and
marked `kept: its cut changes the ledger`; a bare folio stays a safe cut. The
render keeps the duplicate rather than take a rewrite that changes a claim.

**A numbered title is not the next claim's subject.** A title line with no
terminator, ending in a noun, followed by a sentence that names its own subject,
is its own passage. Glued to the assertion it becomes the subject
(`1. Running TypeScript in Node.js` -> `running typescript`), and two sections
about different subjects look like one contradiction. A heading that supplies
the topic for a subject-less follow-up (`2.1 Classical ontology\nThis is ...`)
is not split, because splitting it would lose the claim.

**A condensation is a labelled, lossy projection.** The law core of a document
is its admitted claim, event, and number ledger. A condensation keeps the exact
spans of those sentences and drops candidates, unparsed prose, scaffolding,
duplicates, and entailed sentences, with a per-class drop receipt and
`lossy: true`. It never claims soundness: the lossless render remains the
invariance witness, and the condensation is a second projection of the same
ledger, not a stronger one. A kept claim keeps its citation; a dropped class is
counted and named.

**A law core is a bounded, lossy selection.** The condensation's essential
ledger still carries every admitted claim. A law core keeps definitions and
normative sentences (`must`, `invariant`, `contract`, `guarantee`, `law`,
`principle`), drops the rest, and carries the same per-class drop receipt. It
is a distillation, not a proof: a law without a cue is a named loss, and a
rhetorical "in principle" may survive. The core is a second projection and is
never `sound`; its selection is a **definitional term basis**
(`kind: term_basis`, `derives_claims: false`), not a proof: the broad
`definition` pattern can admit a copular classification, and a named
"principle" is a term, not a law. A **deductive core** — the roots of a checked
derivation relation — is `Unknown` until that relation exists.

A cue definition **with a definiens** (`we call X Y`) is a claim-level definition
`X is Y` and can seed a checked chain; a bare naming (`we call X`) remains a
0-cell. The term-basis *projection* still reports `derives_claims: false`; the
claim-level cue lives in the graph, not in the projection.

A **dictionary entry** is a definition claim under its own pattern
(`dictionary_definition`): a headword (or comma list of headwords) followed
by balanced pronunciation/etymology groups and/or one closed-class POS
abbreviation, then a verbless fragment, states `headword is fragment`.
Stress marks are stripped from the headword subject (`hyperten'sion` ->
`hypertension`); no fuzzy matching is admitted, so an OCR-garbled headword
degrades to labelled passages. At least one entry marker (group, POS token,
all-caps head, or bare-period head) is required, and a finite fragment or a
`see ...` cross-reference refuses the shape. The pattern is admitted for
answers but never seeds a class chain: the fragment is a description, not a
kind term. Segmentation suppresses a terminator only inside an
entry-shaped prefix (headword/pronunciation before the bracket, no finite
verb before it); a bare-period headword alone splits and degrades to
passages, a named boundary.

**A condensation is a reading render, not a byte dump.** It joins only the kept
sentences, heals a hyphen at a wrap, collapses the page's layout, and drops a
navigation page (contents, list of figures) as a named `navigation` class. The
lossless witness stays byte-preserving; the reading render keeps its page
citations in the sentence ledger. A kept sentence can still open with a
dangling `This`/`Nor`/`It`; antecedent binding is a separate semantic rule.

**A lossless span cut is a byte redaction of layout.** The span cut removes
exact source bytes for layout causes — code, page furniture, a sentence with no
verb or no terminal, non-declarative prose, and other non-claim layout — and
never reflows a page. It is the lossless counterpart of the reading render: each
candidate cut is verified against the rebuilt claim/event/number ledger, and an
unsound trial is a refusal, never a lossy render; a table, heading, or candidate
neighbour is a layout boundary that binds the cut. It never claims a ratio: the
cause-aware boundary and the measured corpus figures are in `tasks.md`.

**A shared branch is one proof graph with a base.** A branch that appends nodes
to a base graph is `ProofGraph::with_base(base)`; it is a view of one graph, not
a second body. The base is 0 for the main graph; the branch ids are virtual. A
second `OverlayProofs` is a duplicate operation, not a design.

**A code core is the assessed contract and mechanism, not the body.** The same
projection for code keeps each function's contract (arguments, return) and
essential mechanism, and drops the body. It is the assess report under a
`lossy: true` receipt with source/core characters, not a second parser and not
runnable code; a rewrite still needs a test oracle.

The mechanism is the **operations the body composes** — its local calls, its
effects, and the fold they realize — not its first loop binding. A binding
(`sets reduced over names`) says where a value goes, not what the function does;
when no dominant operation can be named, the core refuses rather than report a
step as the law. This is the code analogue of the prose core's boundary: a
distillation must name the operation, not a sentence that happens to be first.

**A contradiction needs a shared predicate, not just a subject.** Two empty
states, or one empty object and one non-empty object, are different states, not
a denial. An illogicality receipt carries the two cited spans, the kind, the
derivation, the cut when one exists, and the render's soundness; a clean
document reports `none`. The same shape is the projection of a code contract
finding — subject, predicate, polarity, doc span, body span — so prose and code
share one distinction, not two ledgers. A code guard finding (`the doc says
energy >= 1.8`, `the body says energy >= 1.75`) is that receipt; a check that
cannot read the doc atom is a named refusal with no citations, never a finding.

**A finding is not a rewrite.** A rewrite needs an oracle that chooses the
authoritative side and a red-before/green-after test: the covering test fails,
the edit lands, the same test passes, and the receipt carries the two citations,
the derivation, the cut, and the verdict. Without an oracle the answer is a
named refusal, and a frozen path is a digest commitment, not a flag. A real file
outside the workspace with no covering test is the same refusal: the finding is
cited, the edit is not guessed. An **authorized worktree** is a real oracle: the
test is red at the body threshold and green after the edit, and the same
two-citation receipt records the repair. The patch is pushed on a named branch, opened as a pull request, and merged;
the source main branch moves only through that PR.

**A cross-document set cut is a receipt.** The retained premise and the cut
conclusion are two citations; the derivation is the definitional rule; the cut
sentence is removed from the body and quoted only in the set ledger. A set cut
must leave **zero other claim diff** and a sound render, or it is not emitted.
The code contract receipt and the prose set-cut receipt are one shape.

**A duplicate operation is cut with a one-definition oracle.** Two identical
helpers are one operation; the adapter that already depends on the other keeps
the definition and the duplicate is removed. The covering test scans for one
definition (red before, green after), the receipt names the removed span, the
retained span, both frozen digests, and the derivation. A shared brace matcher
is syntax, not a language law; the engine owns it, the adapter API re-exports
it, and the adapters stay thin. A comment-aware matcher is a different law, not
another spelling of the same one. The same cut applies inside one file: two
identical predicates are one operation, and the one-definition test is the
oracle. It applies across cores too: the CLI page parser is the reader's
`pages`, not a second page grammar.

**Held-out measurements are in `tasks.md`.** The frozen contradiction holdouts, the verbatim and paraphrase corpora, and the semantic-normalization results are measurement records, not laws. The law is: the copular head is the noun or the adjective before a preposition; intransitive verbs are their own state; declared alternations are explicit; states agree up to a WordNet synonym. Exact wording, synonyms, and declared alternations are handled; general paraphrase and fresh wording are named boundaries, never claimed.

**External fact-check validation (negative, before the measurement frame).**
The first run over the VitaminC test pairs (verbatim claims, evidence, and
verdicts) used the negation law alone: 0/200 REFUTES, 0 false positives, 0
refusals. The contradictions are numeric ("under 23.5 million sales" vs "more
than 24 million"), which a lexical negation law cannot see. That negative
result motivated the subject-bound measurement frame below.

A quantity-range law was built and measured, then reverted. It read exact
scaled values, strict and non-strict bounds, percentages, and unit adjectives,
and compared two quantities with the same property. On the paired sample it
found **74/200 REFUTES (0.37) with 0 false positives**, but on the whole HTML5
book it produced **2,979 false conflicts**: the property is the next noun, so
unrelated numbers share it ("2 global" vs "81 global"). Restricting the law to
explicit units (physical units and percent) removed every book conflict but
left **21/200 (0.105)**, below the 0.18 keep bar. The law therefore fails the
keep rule: without subject binding, numeric comparison is not sound at
document scale. It is recorded here and not shipped. The engine remains a
checker of explicit lexical consistency and same-entity measurements, not a
general fact adjudicator.

A **subject-bound quantity frame** ships with a discourse-topic binding. A
definite description (`the film`) binds to the document's topic — its unique
proper-named subject — only when no rival name exists; two names leave the
description unbound and the comparison refuses. The frame binds each number to
the clause subject and one property (`X 's P is N`, `X has a P of N`), and
compares only equal entity and property with strict bounds. A measurement
carries the date its sentence states (`as of March 23, 2014`, or a bare year);
two measurements compare only when those dates overlap, so an earlier and a
later `as of` are a state change, not a contradiction. Grouped thousands are
one number (`1,735,880`), and a pre-verb auxiliary (`the album has sold`) is
not part of the subject. A fronted prepositional phrase ends at the last comma
before the verb, so `According to X, Y has`, `In London, the film has`, and
`As of March 23, 2014, the album has` all take the subject after the phrase.
The topic pass keeps the base span, so a name inside an adjunct does not become
a rival topic. A subject's proper name is its last capitalized run (`the film
Paranoia` → `paranoia`, `the YouTube channel ChuChu TV` → `chuchu tv`); a
pronoun (`it`, `they`) binds to the document topic; and the topic is the unique
named subject, or the unique descriptive subject when no name exists
(`the film`). A `Based on … ,` clause is a fronted adjunct like an attribution,
and a closed class of sentence adverbs and participles (`Furthermore,`,
`Averaged over … ,`) ends at the same comma; the description used for binding
is the same structural span. A month beside a number is a date, not the verb
`march` (`By 23 March 2014, the album sold …`). A currency amount takes its
measure phrase — the PP after it (`in North America` → `america`, `on its first
day` → `day`), else the fronted PP (`In its opening weekend, …` → `weekend`),
else `dollar`. A percentage is one property (`percent`) whatever noun frames
it, so `rate 76 %` and `a rating of 76 %` compare. A sentence with two years
states a range, not an event date. A **life event** is a separate law: the
same person, the same event (`born`, `died`), and two different dates cannot
both hold. The person is the sentence's leading proper-name run; a missing
name or date refuses. A document-internal **appositive alias** (`Stephen
Bruner, better known as Thundercat`) canonicalizes the alias to the full name;
an ordinal day (`18th`) and a date bound (`after`, `before`) are read so the
comparison stays sound. A number word from a closed table (`one`..`nineteen`,
the tens, and a hyphenated `twenty-three`) is the same number as its digits. A
review count is one measure however it is worded: `<bound> N critics reviewed
X` and `X was reviewed by <bound> N people` bind the count to the work as
`review`, `based on N critics` already binds to the clause subject, and a
critic's review is a review. Only an explicit bound is a total; a bare `N
critics gave` is existential and refuses. An audience count (`The biggest
attendance was N fans`) takes its property from the attribute before the
copula; a possessive attribute skips its modifier (`X 's biggest attendance` →
`attendance`). A verb candidate after a copula and a number is a noun in the
predicate, so the copula ends the subject; a description is normalized before
it binds to the topic. A noun inside a proper name (`YouTube channel Chuchu
TV`) is not the clause verb when a finite verb follows: the name's interior is
not the predicate. A fronted adjunct ends at its comma, so the topic is the
main-clause subject, and a unique sentence-initial capitalized subject
(`Blended was rated …`) is the discourse title a later pronoun binds to;
function words and numbers are not titles.

A measurement also carries an **`average rating of X/10`** property (the
denominator stays in the key), and a possessive topic takes its possessor
(`The Night Before 's average rating` → `night before`). A **type head** is not a name: in `<Name> <brand> <category>` (`T-Series
YouTube channel`) the brand and category are the type, and the name is
`T-Series`; a hyphenated proper name is one name. The topic uses the projected
name, so `T-Series YouTube channel` and `the YouTube channel` are the same
work. The document topic is chosen by priority: a **unique subject name**, then a
sentence-initial title, then a **unique proper name in object position that is
not a source or a person introduction** (`reviewed The Night Before` is the
work; `On Rotten Tomatoes` is a source), then a unique definite description.

**A differing value without an instant is a revision candidate.** Two values of
one property (`The family is 6 derived` … `5 derived`) are two claims in
discourse order: without a named instant the later may supersede the earlier, so
the pair is reported as a revision, never as a contradiction. A denial (`X is Y`
against `X is not Y`) is a contradiction. The reply's verdict is the same; the
report's label is what distinguishes them.

 A Markdown heading is a sentence of its
own so its words do not merge into the body, but it contributes no subject, no
title, and no proper name to the document topic: `# Gate` over `The suite is not
the scan` reads the subject `suite`, never `gate`. A heading names a section;
only the prose names an entity.

**A comment is not code, and a doc example is not a declaration.** The code
mask blanks line comments, block comments (which nest in Rust), and strings
before any declaration scan. A `fn` shown inside a `/** … */` example declares
nothing: bitflags' `traits.rs` declares 33 functions and its doc block declares
none, and reading the example once produced 18 phantom bodies in `base64`.

 A sentence inside a fenced code block is shown,
not asserted: the reader drops its span before any claim law sees it, so a
worked example that quotes two contradictory sentences is not the document
contradicting itself. One fence rule (`reader::fenced_ranges`) serves every
prose reader; no reader keeps its own copy.

**A description's string is the span that decided it.** The span that judges
"this is a definite description" is the span that supplies the string. Deriving
the string from a second span can yield a clause (`suite is not the 54` for `the
suite`), and a clause is not an entity: it never becomes the topic, and no bind
may adopt it as a subject.

A **release statement** with a date (`will be released on 25 November 2015`) is
a dated measurement of `release` on the document's topic; two different dates
for the same work contradict. A **coordinated sentence** (`while`, `but`, `;`) is measured clause by
clause, each with its own subject, so `The PS4 … run at 60 fps , while
PlayStation 3 … run at 60 fps` binds two platform sets independently. A comma
inside a phrase is not a split; the earlier comma split lost 27 rows. A closed
abbreviation table (`fps`, `mph`, `kph`) makes those units. A **temporal fronted phrase** (`In its opening weekend , …`, `By August 2015 ,
…`) ends at its comma: the main verb search starts after it, so a verb lemma
inside the phrase (`weekend`) is not the clause verb; a verb after `to` is an
infinitive, not finite; a copula after the phrase carries the subject. The
closed British/American property table (`theatre`/`theater`, `metre`/`meter`,
…) makes one property. A document that states the same **difference** with two different values is a
contradiction; the arithmetic of the underlying durations is not the judgment,
so two arithmetically wrong but equal statements stay consistent. A **noun
before `of`** names a currency quantity (`worldwide total of $26.3 million` ->
`total`, `budget of $25 million` -> `budget`); the fronted fallback never takes
a word from an earlier clause, so a worldwide total is not keyed by the North
America figure beside it. A **scaled currency amount in a temporal adjunct** (`$3.6 million on its first
day`) measures that unit (`day`); it is not the scale word or a nearby noun.
Only a temporal preposition (`on`, `in`, `during`, `by`) and a temporal unit
enter this frame, so `from its Thursday preview screenings` keeps its own
property. A **location adjunct keeps its preposition**: `outside North
America` and `other territories` are one `international` property, while `in
North America` stays the place itself (`america`). Without the preposition an
inside and an outside quantity would share a key and a true statement would be
refuted. An ordinal in a **rank frame** (`placed 42nd`, `the 43rd most subscribed`) is a
measurement of `rank`, not a date to skip; a bare ordinal (`the 25th`) or an
ordinal with a unit (`18th century`) stays outside the frame. The property
after a quantity is the **head** of its noun phrase, not its first word: the last
plural within four content tokens (`UEFA Champions League seasons` →
`season`), ending at a verb or a stopword. A singular noun after a quantity is
not a property unless it is a declared unit, so a score line (`1-1 draw`)
binds nothing. A **fronted participial phrase** ends at its comma when a
clause with a verb follows, so the clause subject is what follows it
(`Averaged over 100 critics , the film Paranoia rated …` -> `paranoia`); a
comma followed by an appositive (`Rotten Tomatoes , a review aggregator ,
reports …`) is not a clause boundary. A sentence-initial `Based on N reviews`
is a fronted review adjunct **without** a comma; the pronoun after it
(`it was rated 68 %`) is the subject and binds to the document topic. A rating score `N/10` is one property
whatever its wording (`average rating of 3.8/10`, `rated under 3.75/10`), with
the denominator in the key; a frame the sentence already names (`a score of
60/100`) owns the number, so a broad cue cannot override it. In
`<Source> reports that <clause>` the measured entity is a name in **object
position** in the clause (`given Paranoia a positive review`), not the source;
a name after a preposition (`died in Paris`) does not bind. `averaged over N
critics` is a phrasal verb, so `over` is not a bound there, while `rated over
N/10` keeps its bound.

The frame is sound where it applies and narrow by construction: it compares
only equal entity and property with overlapping dates, and refuses otherwise.
Numeric non-measurement predicates, a different property frame, and an alias
the document does not assert stay outside it; string similarity is excluded by
design. Current recall, precision, the HTML5 book count, and the miss classes
are recorded in `tasks.md`.

### The shared effect/contract IR

The contract work is one representation, not a code checker bolted onto the
reader. In v0.1, a `Spec` is an observed claim plus an ordered effect sequence
lowered through `Body`/`Block`; a code body and a prose mechanism project into
the same shape. In v0.2 (`S0`–`S1`), the fragmented v0.1 `Body` enum variants
and `Block` tree collapse via a strangler-fig migration into **one 8-primitive
algebraic `CoreIR`** lowered directly into the Datalog/E-Graph `Complex`:

1. `Atom(Lit | Var | Place)` — constants, alpha-canonicalized binders, and places;
2. `App(Op, args)` — pure algebraic and primitive operations;
3. `Let(binder, val, body)` — scoped binding (surface declaration spelling kept separate from semantic key);
4. `Branch(cond, then, else)` — unified total/partial conditional and pattern dispatch;
5. `Fold { iter, init, acc, elem, step }` — universal catamorphism subsuming reduce, map, filter, quantify, first, argmin, and join;
6. `Loop / Unfold` — bounded or imperative state transitions not yet proved to be catamorphisms;
7. `Seq / Effect / Opaque(span)` — explicit sequencing, mutations, returns, recovery, and unprojected source spans;
8. `Law { quantifiers, guard, body_or_claim, modality, interval, span }` — the **shared prose/code contract primitive**, expressing both a function's signature/guards/body and a prose norm/definition's scope/modality/interval.

Language adapters (`rheo-rust`, `rheo-ts`, `rheo-py`) remain thin syntax and
real-AST lowering tables (`tree-sitter` in adapters, keeping `rheo-reason`
dependency-free — Decision [`0163`](./decisions/0163-one-adaptation-fold.md)).
The directions are projections of that one IR, not separate engines:

```text
prose specification ──translate──▶ CoreIR ⋈ Complex ──synthesize──▶ optimal code
code body ──────────lower AST───▶ CoreIR ⋈ Complex ──check/fold──▶ prose contract & laws
whitepaper + code ──unify───────▶ CoreIR ⋈ Complex ──verify──────▶ two-span receipts
```

**One order, two projections.** The recent prose laws are not a prose reasoner
plus a separate code optimizer; each is the same order projected onto code:

| law | prose projection | code projection |
|---|---|---|
| definition | `A is B` claim | contract `f: A -> B` |
| chain / closure | `A is B`, `B is C` ⇒ `A is C` | contract composition `f; g` |
| transitive reduction | a stated link implied by a path | a forwarding wrapper or identity implied by its callee and its argument |
| cue definition | `we call X Y` → `X is Y`; a bare naming is a 0-cell | `type X = Y` / `use ... as` is a naming, not a body |
| assertion context | an example/section is shown, not asserted | a doc-comment fenced example is shown, not the contract; a test fixture is an example |
| closure answer | a class question with a two-premise proof | a contract question answered from the callees' contracts |
| algorithmic reduction | a per-class rescan of the same pairs | one histogram pass (`O(classes * n)` → `O(n + classes)`) |
| multi-sum fusion | a run of sums over one collection | one pass, one accumulator per sum |

The adapter is a lexer, a block splitter, and a statement table; the mechanism
(definition, chain, reduction, example) lives in the engine. A paired fixture is
the proof: a prose sentence and its adapter body are the same operation iff
`Body::key()` / `Spec` is equal. Every accepted operation is either paired or a
named gap with its reason; the table fails on an unpaired operation and on a
gap that has closed. A second code optimizer is not the design.

**One synthesis driver, four theories, one certificate.** A synthesis request is
a `Shape` — `Table` (a finite branch cascade), `EGraph` (a proof-producing
equivalence obligation), `Join` (a nested lookup or equi-join), or `Math` (an
exact affine guard) — passed to one `synthesize`; the result is one `Synthesis`
carrying a `Proposal` and one `Certificate` enum. The proposal names its
reader-minted **site** (the cascade conditions, the collection and key, the two
relation names, or the math subject), so the certificate is about the body
actually read, not a fixture. The one gate is `Synthesis::certified(theory)`
(equivalently `cegis::apply_synthesis`): the synthesis must be `Live` — its
theory's evidence (an exhaustive table, a replayed proof or grid, or a compiled
differential with its seeded mutants dead) — **and** carry the matching theory's
certificate, or no edit is emitted. A host that
receives a `CertifiedEdit` re-validates the same synthesis before it uses the
source, so an applier cannot bypass the gate. The boundary: all four theories
run on real Rust; the join theory also has one TypeScript applier (the
first-match lookup). TS table/e-graph/math appliers, real TS sites, and a nested
count/push production join are named stop-losses, and the current measurements
are in `tasks.md`.

**One intent vocabulary.** `rheo_effect::Intent` is the routing vocabulary (`Question`, `Compact`, `AuditLogic`, `Transform`, `Repair`, `Construct`, `Action`, `Unsupported`, `Refuse`, `Other`). A surface may carry its own payload, but it must not define a second intent enum: the CLI's local duplicate is deleted, and a classification is the same value on both surfaces.

**Uniform Inquiry.** A prompted problem — a similarity question, a choice, a spatial arrangement, a crossing plan, a story-logic deduction — is one finite-world inquiry over the same complex: premises carry spans, a `DomainPack` declares the finite domain (terms, keys, partitions, relations, actions), the host enumerates candidate worlds (assignments, paths, realizations) within declared bounds, and the engine decides each world. The answer is a projection over the survivors — entailment, an admissible action, an assignment invariant across survivors, an exact measure over them — grouped by the declared assumptions (frame, actor filter, objective) under which they survive. A non-answer is a disconnect receipt naming the closed seam where reasoning stops (contradiction, divergence, missing premise, presupposition, unbound term, out-of-bound, normative or generation gap), with one typed next step. Code is the same law: a candidate realization is a world, obligations and oracles are its filters, and the projection is Pareto over distinctions and resource — the synthesis driver still owns the verdict. Frames, packs, and objectives are data with hashes, cited per row; no surface form, entity, or puzzle name is a branch in the engine.

**One request input.** `rheo_effect::request` owns the `@path` normalizer
(`strip_targets`, `missing_target`): an existing file or directory is a target,
an email or an unresolved mention stays prose, and a path-like target that does
not exist is a named refusal. The CLI and the service share that grammar before
any parser; the typed `Request`/`Target` seam is the next step, while the
profile reader stays CLI-owned (the service passes its envelope through). A bare document name in a prompt resolves under `--root`; a transform keeps its request path as the citation, so the sandbox root never leaks into the answer.

**The human form is a verb.** `rheo tool read/grep/glob/plan/replace/download/fetch/search` lowers each verb to the same catalog call the wire form uses. The JSON `{"tool": ...}` and `{"lookup": ...}` prompts are the machine contract, not the person's interface; the simple surface is a projection, not a second executor.

**Every safety claim is a falsifier.** Out-of-grammar calls no tool; an undeclared tool, a private URL, a path that escapes the root, a resource method used as a tool, and text masquerading as an image each refuse by name; selection is deterministic, with no model in the path. The gate asserts them together against a real service.

**A download is validated bytes, not a socket.** The agent fetches; Rheo checks the URL is public, the body is at most the byte cap, and the content matches the target extension, then writes under the root and re-reads the file to verify the hash. A private URL, an oversize body, a text-as-image mismatch, or a path escape refuses by name and writes nothing. The result is `External`, with the file, size, and hash.

**A capability decides its executor.** `FileRead`, `Grep`, and `Glob` execute locally under the root; `WebFetch` and `WebSearch` become a call for the agent; `FileWrite` and `Shell` belong to the certificate and the harness, and the CLI refuses them `requires_agent`. One catalog selects, one executor runs, and a local read is an `Explicit` envelope.

**An unknown reasoner slot is a search premise.** When the reasoner answers `unknown` and exactly one `WebSearch` implementer is declared, the next step is that tool's query; its result is an `External` envelope. Selection is by capability, not by a product name, so the harness `websearch` and a configured MCP search are the same step. A literal `read` request first asks the client for the document; a `.rhl` file is the reasoner program, a prose document contributes its fenced `rhl` block, and the slot is answered before the search. A missing or ambiguous implementer falls back to prose, never a guessed call.

**The harness catalog is one table.** The local rows (`read`, `write`, `edit`, `glob`, `grep`, `bash`, `webfetch`, `websearch`) are declared once; the service receives them in `tools[]`, the CLI declares them locally, and both build the same plan envelope. A lookup plan is the same JSON on both surfaces, and the planner is the same pure function.

**Every tool request has an importance.** A step is `Primary`, `Secondary`, or `Ancillary`; the selection ranks by that order (stable within a rank), keeps the request budget, and defers the rest with a receipt. The same scale orders MCP lookups, web fetches, and any future capability, so the order of operations is a law, not an accident of declaration.

**A request fetches at most two URLs.** A third `webfetch` refuses `webfetch_limit` before the client is asked. The cap counts the fetches the payload already requested, so a long conversation cannot fan out. A tool result answers the turn that requested it; a newer user message starts a new turn and is not shadowed by the old result.

**A text transform is span-certified.** An exact-word matcher reads the spans (case-sensitive, bounded by a non-word character), one edit per span; applying re-reads the file, checks the content hash (`stale` refuses), verifies the postcondition (`old == 0`, `new == N`), and emits a zero-context unified diff. A truncated scan, a binary file, a failed postcondition, or a code path refuses by name; a code path delegates to the language adapter, never a blind replace. A refusal writes nothing. The service resolves the request under the workspace root, writes only after the check, and returns the certificate artifact (matches, before/after hashes, diff); a recognized-but-refused shape does not fall through to a shell `sed` plan. The CLI and the service share the certificate projection and citation, so the same request emits the same envelope on both surfaces; the citation is the path the request named, not the absolute root. A bare replace is a preview (`reason_code: proposed`); the file is written only when the prompt says `and overwrite`/`and save` or the CLI adds `--write`. The CLI and the service emit the same preview or written envelope, and the diff is the receipt either way.

**A phase is measured, not guessed.** `rheo-read --compact` reports its phases under `RHEO_PROFILE=1`: index, graph, entailments, and the render/condense path, with the invariance audit split. A profile that names the wrong phase is a recorded loser; the next optimization starts from the phase table, not from a likely-looking loop.

**A corpus the fragment refuses is not a core.** An external logic corpus measures zero when its claim forms (quantified, disjunctive, negative) are refused at admission; that is a claim-shape gap, not an entailment gap, and admitting the forms is a new fragment with its own soundness gate. The core is reported per corpus: a closed spec can be derived; expository prose is 0%.

**A lookup is planned from the request, not guessed.** The planner reads two slots the request states — a URL and a query — against the exact catalog and proposes at most two lookups, the URL fetch `Primary` and the search `Secondary`. A capability with no implementer is absent; a capability with two implementers is `plan_ambiguous`; a bound of zero is `plan_max_steps`; a plan with no lookup is `plan_no_lookup`. The plan is a read-only envelope (`steps`, `deferred`, `max_steps`, `tiers`); an explicit `lookup` request returns it. The human projection is the same selection with each step's arguments, importance, capability, and executor named; `--json` and the human line never disagree. The chat surface otherwise returns one tool call at a time, because the client executes its own tools: the fetch result is followed by the search call, bounded by the plan's length, and the terminal result is the answer. A capability miss is absent, never a fabricated step.

**MCP is a bounded lookup.** A request consults at most two MCP servers, chosen as the two most important lookups (`Primary` > `Secondary` > `Ancillary`); the rest are deferred with a receipt, never silently dropped. Discovery is one `tools/list` page: `initialize`, `notifications/initialized`, then `server__tool` rows that keep the server's own tool name for the call and the citation. A collision, an empty list, a malformed frame, a JSON-RPC error, or a timeout refuses by name. The result is `External`, like any other tool byte. A service-configured server is discovered at startup; an explicit `server__tool` is executed by the service, because the client cannot reach the operator's server, and answered as an `External` envelope. A client-declared tool stays a tool call for the client.

**An external tool result is External.** A catalog tool's bytes are quoted as
`Basis::External { tool, uri }`, never `Observed` or `Attested`; a tool result
never enters the document ledger or a `.rheom`. Selection is exact-name, the
arguments are schema-checked, and URL/path policy runs before the call; an
undeclared tool, a missing or mistyped argument, a private URL, or a path that
escapes the root refuses by name. The `/mcp` endpoint lists the native tools plus every discovered `server__tool`; `resources/list` stays a resource method and never enters `tools/list`. `plan::Shape` classifies a prompt as `Calls`, `Transform`, `Clarify`, or `Refuse` (distinct from `cegis::Shape`, the synthesis theory), and `ToolCall` is the one call record.

**The project is the same fold at the directory altitude.** A directory prompt
is not a new verb: `report ./` reads the project's own guide
(`README.md`, the whitepaper in the root or `docs/`) and prints the operation
basis and the duplicate groups; a code root (`./crates`) finds the guide at the
nearest manifest or `.git`. `optimize ./` keeps the per-file projection. The
guide is not a corpus to summarize; it is the acceptance spec the code is
checked against. The report is read-only; a rewrite is still one law at a time
with its covering test and `check`. A naked transformation verb is the local
project (`simplify` is `simplify .`); a proposal is a unified diff and is
read-only until `--write`/`--yes` or `and save` names the effect.

**The crawl is the guide, the entry points, then the source.** A project is
read as a human reads it: the README and the whitepaper, the root prose, then
each member's guide and entry point (`main`, `lib`, `index`, `app`,
`__init__`, `mod`), then the rest of the source. A member is a directory with a
manifest; the language is the adapter's, and Cargo's `[workspace] members`,
npm's `workspaces`, a flat `crates/`/`packages/`/`apps/`/`modules/` monorepo, or
a package root all name the same relation. Vendored and generated trees
(`node_modules`, `vendor`, `third_party`, `build`, `dist`, `out`, `target`) are
never proposed; they may be read for an interface, not rewritten. An attached
code document is previewed by its adapter as a unified diff; only a named
workspace file is written, and only with `--write`/`--yes`.

The guide is also a proof surface: its code-shaped backticked names (a
qualified name, a call, a snake_case identifier) are matched to the body basis,
and the report states both frontier sides — a declared name with no body and an
operation with no declaration. The match is a **class** check, not only a name:
an anchor that reaches an operation body is a checked law; one that reaches a
quoted/sequence/control body is a two-citation finding (guide path:line, body
file:name/class); one that reaches no body is a missing law. A prose word, a
type, a number, and a hash are not operations. The first measurement finds the
guide names functions the reader quotes or classifies, not the operation basis;
the finding classes (sequence, loop, quote, control, restate) are the next
law's partition, and the largest is the sequence composition. A matched name is
a review item, not a verdict.

**A cross-projection derivation is two citations.** A proof that joins a guide
or document claim to a manifest or a body is one derivation with a left and a
right span: a contract pair (doc guard versus body guard), a contract finding (a
violated guard, still two spans), an architecture contradiction (guide invariant
versus manifest dependency), a missing test (guide clause versus `file:name`), or
an invariant hypothesis (the claim versus the typed premise that would satisfy or
break it). `report <dir> --json` emits them as one `core.cross` object — `count`,
`udr: 0`, and one row `{kind, left, right, conclusion}` per derivation — from the
same projection that prints the human ledger. A one-sided derivation is a named
refusal, never a row: a claim without its body, a body without its guide, or a
manifest entry without an invariant does not count. This is **core coverage**
across the two projections, not a natural-prose derivation and not a cut; the
condensation and the natural core are separate projections, and their measured
state is in `tasks.md`.

**Comments are claims; drift names both repairs.** Function descriptor
comments and file-top scripter comments are factored like guide claims: each
sentence projects to `Law`s through the one clause law, the explained body
projects to the same laws, and the comparison is a proof (every doc law
stated), a finding (a shared guard stated with different values), a named
refusal, or a counted skip (no checkable law, or incomparable law shapes).
Drift is symmetric: the comment may be wrong or the code may be. Naming the
drift never chooses the side — updating a comment goes through the preview
gate with the suite as oracle, and updating code goes through the
covering-test gate; without an oracle that names the authoritative side, the
repair refuses by name. Both directions are prompt surfaces
(`fix drift comment|code <file>:<fn>`): a unified-diff preview by default, and
`--yes` applies through the same gates — a rebuilt comment must re-judge to a
proof or the file is restored, and a rewritten body must pass the crate's
tests or the write reverts. A finding's listing prints every finding (the
actionable class), while refusals and proofs are capped samples over
published counts. Choosing a side is the user's, made inspectable: a
directionless `fix drift <file>:<fn>` previews both repairs side by side and
refuses to apply without a direction word; where git history speaks, the
listing and the preview carry an evidence suggestion (the side that changed
more recently is the one that moved, leaving the other stale) — a suggestion
with its dates cited, never a silent choice. The target may be one function
(`<file>:<fn>`) or the whole file (every drifted descriptor): batch comment
repairs apply atomically behind one backup with every descriptor re-judged,
batch code repairs stay per-function gated with each outcome reported, and
every apply — preview or `--yes` — prints its diff first.

**A sequence is a composition, not a distinction.** A guide-named body whose
census class is a sequence is read through its composed prose into the one
`Spec`; its operation clauses are the distinctions and the sequence is their
derivation. A derived composition has at least two operation clauses; a single
recovers one operation the census classed otherwise; glue is a procedure with
no operation clause; a quote or an empty body is unprojectable. The smallest set
of distinctions is the operation basis, and the guide's named functions are
derived compositions of it — the code projection of the prose chain.

**A glue procedure is a state contract.** A guide-named sequence with no
operation clause is read as its state `Spec` (`retif`/`bind`/`match_value`/
`stmt`). The claim is the code's first doc sentence, then the guide line; it is
a law only when the claim is itself a state contract and equals the body, a
finding only when both are state contracts and differ, and a named gap when the
claim is a description or does not project. A one-effect description is never a
finding. The body states are read; the claim grammar — a pre/post state
sentence in the doc — is the next law.

When the doc/guide is silent, the body's guard is the contract: `report`
names a **body law** (the body states the pre-condition), not a claim law; a
body with no guard is a body gap. The condition key normalizes `is_none()` /
`has no` / `no` / `or` / `and`; a domain function is not a spelling, so a
differing claim remains a named semantic gap.

The glue procedure is the code projection of the prose state claim: the body's
guard is the pre-condition, the body's binds and returns are the post-state. A
real guard body (`avgdl_drift`) and a state claim share the guard; a conditional
value (`if_value`) and a guard-return (`retif` + `return`) are one operation in
the `Body` key (the guard-return folds to the value return in the key only; the
emitted body keeps its guard form; the `Spec` sentences keep their own forms),
and a 20-case differential is the value witness. A
claim law needs both sides to state the same guard; a body law needs only the
body, because the guide's silence is not a contradiction.

**An algorithmic reduction is derived, not authored.** The rescan → histogram
law reads a per-class rescan of two zipped masks — an intersection and a union
count for each class, then a mean — as one pass over an intersection/union
histogram. The guard is the whole shape: the seed accumulators, the class
variable, the same zipped pair, the `&&`/`||` predicates, and the mean
accumulation; a near miss refuses. The differential grid is the oracle: the
derived body must reproduce the independent per-class reference over the mask
grid, and the out-of-range labels are the same. A run of sums over one
collection is the same law at a lower fold: one pass, one accumulator per sum,
each keeping source order. The measure is the operation's cost, not the line
count.

**The reduction scan is measured.** The code projection of the transitive
reduction is `code_source::reduce_forwarders`: a private free function whose
whole body forwards its own parameters to another local function is a stated
edge implied by its callee, and one that returns its sole parameter is implied
by its argument. Both are elided and their code calls substituted. A public
function, a method, a statement body (`f(x);`), a reordered argument list, a
documented item, and a wrapper used as a value are refused, because each would
change a contract the source states. The test that covers the callers is the
oracle; `simplify` previews the removal and `and overwrite` applies it behind
the crate suite and the backup.

**Single-use is not the criterion.** A private helper called once is not thereby
redundant: a named predicate is a distinction, and inlining it into its one call
site makes the code longer and less legible. Only a body that names nothing new
— a forwarding call or a bare parameter — is a stated edge implied by its callee
or its argument. The count of calls is a candidate generator; the body's
semantic content decides. A method alias (`self.callee(...)`) is the same
mechanism but needs the receiver's type: the parser-only law refuses it, because
`x.get()` may name another type's method. An LSP-validated reference count is
the measurement oracle, not a runtime dependency.

**A key is a spelling-erased identity, not a rewrite.** An integer literal
added on the left of a name (`2 + sign`) is the same addition as the name plus
the literal (`sign + 2`) for the key; the emitted body keeps the source order.
A float literal, a string, a call, or a longer expression is not reordered: a
general commutative law is unsound. A plain sum/product/count fold and the reduce are
one operation in the key and in the operation identity; a fold with a tail or a
prefix is a different body. The paired table is exact; its current count is in `tasks.md`.

A line-law preview on a real product is not a 25–50% cut: local folds and
guards remove lines, not features. A 25–50% rewrite needs a redundant
**feature** and a covering test that names it; without that target the engine
reports the reduction it can prove, and the larger cut is a named refusal.

A cue is a **phrase between word boundaries**: `is on` does not match `is one`,
and `turns` does not match `returns`. A **command subject** is a code-like
token — backticked in the source and determinerless (`serve stop`, not
`the bug reports`). Only such a clause may be admitted alongside other active
clauses in one sentence; a determinerless compound is not evidence. A cue inside a prepositional phrase
(`the list of bug reports`) or across a coordination (`the value, and reports`)
is not the clause verb. A relation that carries an object
(`report temperature`) is encoded in the synthesized name when the body is a
guard, and the projection reverses the encoding; a cue followed by a comma is
a noun in a list, not a clause. A cue must also be a **finite verb**: not
a code fragment, not a particle predicate (`starts with`), not a noun in a
compound (`the bug reports start`), and not an unbound pronoun subject. A
temporal clause may supply the antecedent (`a repair before it starts` binds
`it` to `repair`, unless a comma breaks the subordination). A markup fragment is not a prose
sentence. Generation is deterministic from the IR; a model may propose outside
the answer path and is never the authority. Every clause and every effect carries a span,
and a generated artifact is accepted only when it compiles, its tests pass, and
the contract prover proves it or refuses by name. The implementation below is a
measured seed, not general synthesis.

**Contract/body projection (structural gate; value projection absent).** The
engine checks three documented contracts against the body: `# Safety` requires
`unsafe fn`; `# Panics` requires a panic site or a callee that reaches one,
with call reachability and alias-aware resolution; `# Errors` requires a
`Result` return, directly, through a `type` alias, or through a closed table of
std result paths (`io::Result`, `fmt::Result`, `thread::Result`), and only when
the section states a return obligation (a section about a later call, an
iterator's items, or **the returned value** — "when the returned iterator calls
`next`" — is not this function's return contract). An unknown return path
refuses rather than being called a violation. A `# Panics` claim is closed at
its crate root: a callee in another crate (allocation, ffi, a stranger's
type) is not visible, so the claim refuses instead of concluding quiet. On the
repository and toolchain corpus the gate satisfies or refuses every documented
contract and reports no violation; with no natural positive its precision is
vacuous, so the mutant set is the real falsifier. Alias-aware path resolution
turns a refusal into a checked return. The body-kind scan classifies only a declared subset of stated
kinds and agrees on that subset; the signature comparison yields matches,
refusals, and mismatches, one of them a true doc/code contradiction. Current
counts are in `tasks.md`.

**The declared contract is stated before the body.** `explain` prints the
declaration's own contract beside the mechanism sentence: the caller's
argument count (a receiver is not an argument) and the return type as the
source writes it. The language supplies its return form (Rust `->`, TypeScript
`:`); an annotation the source omits is named (TypeScript infers it), never
filled from the body. The kind table is the review's comparison, not a label
that hides a type behind a refusal: a container or a record is quoted, and a
comparison it cannot read refuses by name. The same parser (`declared`) serves
the review and the contract line, so their arities cannot differ.

A document claim that names a scalar return against a wrapper states the
payload, so the comparison checks the payload's kind: `Option<String>` agrees
with "a string", `Option<i32>` contradicts it, and `Option<Task>` — a payload
the kind table does not name — refuses rather than matching every scalar.

**The law is one; the surfaces are adapters.** The Rust adapter checks
`# Safety`/`# Panics`/`# Errors`; the Python adapter checks a docstring
`Raises:` entry against a raise site, refusing when the raise may be implicit
(a subscript raises `KeyError`, a call raises `ValueError`) or delegated (a
callee, a re-raise, a stub); the TypeScript adapter checks a JSDoc
`@throws`/`@exception` against a `throw` site. A throw inside a nested function
or callback cannot escape the outer call, so it is `Unknown`, never this body's
site. The same `Verdict` decides all three, so a second language is a corpus
and a syntax adapter, not a second engine.

A value postcondition (`returns a + b`, `never returns zero`) is **not**
checked. Asking the *prose* consistency gate instead of the contract gate is the
wrong path; that run is a recorded lesson, not a contract result. The
straight-line value evaluator reads literal arguments, literal borrows,
**unit enum variants**, `Some`/`None`, `Vec::new`, `String::new`, and
`Box::new`; a test's own `let` bindings at the function body's depth — including
a multi-line struct literal — are setup values, not guesses. The string
fragment runs `for` over a list or a string's chars, `if let`/`let … else`,
list literals, tuple values and tuple patterns, half-open ranges
(`s[..at]`, `s[at..]`), `find`, `trim_end`/`trim_start`, and an "any of"
pattern (`starts_with(['?', '.', '!', ',', ';'])`). A local the evaluator
cannot build (`&solution`) or an unknown struct is refused, never guessed.

**Shared specification IR (seed).** A `Spec` is an observed claim plus an
ordered effect sequence, each effect carrying a span (`assign`, `guard`,
`action`, `period`, `transform`). A **transform** maps one state to another
(`X turns absence into a failure`); it is a mapping, not a boolean state. The
IR stores **canonical identifiers** for subjects and objects (spaces to
underscores), so the prose and code projections compare by identity; every
clause still carries its surface span. A sentence that begins with a code
fragment is not a prose mechanism sentence. A **descriptive predicate**
(`X is Y`, `X has Y`) is a claim, not a mechanism: it projects into the IR but
the synthesizer refuses it by name — the reader may judge it, no program is
emitted for it. A
passive `X is <participle>` (`a courtesy is stripped`) is the same transform
with the agent suppressed: the patient is the input and the participle is the
resulting state. Code projects its evaluated trace as assignments; a prose
mechanism projects its guards and actions through a declared lexicon. Comparing
two `Spec`s decides satisfies, violates with the differing field, or refuses
when the mechanism is outside the lexicon. Every declared prose mechanism pair
(thermostat, pump, valve, cache, sensor, open/closed states) decides as
expected, and the code pairs project through the same shape. The corpus drives
the measurement: the prose rows of
`crates/rheo-reason/tests/gold/contract-body-holdout.tsv` are projected and
compared with no wrong and no refusal. A small dev set covers the added cues
(`on low/high`, `turns off`, `every N seconds`, `starts/stops`); an
out-of-lexicon sentence refuses rather than guessing. The lexicon is closed; a
new verb is a row, not a guess. Counts are in `tasks.md`.

**Spec → code (measured seed).** `synth` turns a mechanism `Spec` into a Rust
function and a generated test. A guard relation (`lt`/`gt`/`eq`) becomes an
`i64` comparison; a **boolean state guard** (`absent`/`present`) becomes a
`bool` predicate over one parameter (`tests skip when these resources are
absent` -> `tests_skip(resources: bool) -> bool { !resources }`); an action
becomes the function and state name (`on`/`off`, `open`/`closed`,
`running`/`stopped`, `skip`); a period becomes a seconds function; a no-guard
action becomes a constant or data function. Anything outside the
vocabulary refuses. Each unique contract from the declared mechanism pairs
**compiles with `rustc --test`, passes its generated test, and projects to the
expected code claim**; synthesized from both sides, the pairs compare exactly
(identical source satisfies, different source violates). This is a
deterministic seed, not general synthesis: the function is the mechanism's
guard, and the type/representation is a declared choice. Dogfooding on the
repository's own prose makes the boundary visible: a declared mechanism
synthesizes and round-trips exactly, and a real obligation whose action is
inside the lexicon does too (`a repair before it starts` names the repair: a
temporal clause's pronoun binds to the main-clause head, the same coreference
law as the prose engine). The rest refuse by name at the closed lexicon
(`turns … into`, `stripped`). A refusal is the seed's honest answer.

**Typed construction: a static web server.** The construction grammar now
declares one server target: `code a rust web server that returns a static
<page> page`. It renders a complete `src/main.rs` with a `std::net` listener,
a static HTML response, and two generated tests — one on `response()`, one that
binds `127.0.0.1:0`, sends a real `GET /`, and checks the page. Measured: the
generated project's `cargo test` passes 2/2 and a live `curl` returns
`<h1>Hello, world!</h1>`. A route, state, or a non-page target is outside the
template and refuses by name. A dynamic cue (`dynamic`, `counter`, `increment`,
`form`, `button`, `submit`, `post`, `route`, `endpoint`, `handler`, `session`)
is a named refusal, not a static page whose title repeats the request. State is
a catalog class, not a template family. A `counter` effect declares its static,
its handler, and a page fragment, and the page's own markup picks the trigger: a
page with a form increments on the visitor's POST and redirects; a page with no
form counts its own renders (GET) and carries a declared `MULTIPLIER`
(`multiplied by two`); another arithmetic modifier refuses. Because the count
is one page part, state composes with a value part: `hello [Roll 2d6] and
visitor [[views]]` renders one page with `page(seed, state)`, a fresh roll per
request and a count that only a POST moves. Sessions, databases, and multiple
routes refuse; it is a fragment of synthesis, not a second server. A trailing `page` is the type marker only when
the phrase before it can head one: `hello cats on the` ends in a determiner, so
`page` closes the content (`hello cats on the page`), not the target. The
service answers a recognized construction with the rendered artifact, not a
prose reading, and fences it by artifact kind. A code artifact carries its
**LSP language id** (`rust`, `go`, `python`, `typescript`, …) rather than a
variant per language, so the fence needs no new arm when a language is added.

**Feature request → code (measured seed).** `project_request` reads
`add a function [named X] that <mechanism>`; the wrapper is syntax, and the
mechanism is the same closed law. `request_loop` yields a named function, its
generated test, and the `render_prose` explanation; the requested name wins over
the synthesized one. A numeric threshold is a literal (`pressure < 10`), not a
parameter; a named threshold (`the limit`) is a parameter. A **causal report**
(`if X finds no Y, it reports E`) is a negative-existence guard plus a report
action whose pronominal agent binds to the condition's subject; it synthesizes
a conditional string (`if !y { "E" } else { "" }`) and projects back to the
same guard/action. The body projection scans balanced braces, so a conditional
body is read whole. `lsp_request`
rewrites the request into the quoted-source clause the guarded `add a function`
mutation already accepts; the function and its generated test are inserted, the
plan verifies with `cargo check`, and `cargo test` runs the generated test.
Measured on three authored requests in fresh crates: **3/3 exact, 0 wrong**, and
on the eight held-out Go mechanism sentences: **8/8 exact, 0 wrong**, each with
the generated test passing and the `render_prose` claim printed. The
quoted-source mutation honors backslash escapes, so a data function's string
literal travels as part of the quoted source. A request outside the mechanism
law refuses; a duplicate top-level name refuses.

**Compositional spec synthesis (P5.1 slice 1).** A multi-sentence spec about
one subject composes: `project_composed` projects each sentence through the
one clause law and refuses the whole conjunction by name when a clause does
not project, carries effects outside the composable shapes
(`guard`/`action`/`period`), carries no action (a guard-only clause names no
method), or changes the subject. `synth_composed` synthesizes each clause by
the existing clause law and seats the bodies verbatim as associated
functions of one marker struct, with one generated test per clause; a clause
that refuses or repeats a method name refuses the composition. Composition
adds no law the clauses do not state: each emitted method reads back through
`explain_function` to its clause's prose, and inverting any clause's
condition fails exactly its own generated test. The acceptance battery
publishes its denominator (accepted/refused counts, named refusals
included). This is the composition law over the existing shapes, not a wider
template catalog; a clause outside the lexicon refuses the spec, it is never
approximated. The CLI surface is the multi-sentence request (`add a function
that <clause>. <clause>. …`): the composed construct owns such prompts end to
end — the single-mechanism LSP rewrite is bypassed for them, a refusing
clause refuses the request by name, and a duplicate struct in the target file
refuses before verification. The same `ComposedSpec` spells in Rust, Python
(static methods of one class, carried unittests), and TypeScript (static
methods of one exported class): one composition law, three projections, each
with per-clause mutant batteries through its own runtime oracle.

**Code → prose (seed).** `code_prose::explain_function` reads a body by syntax: a
**conditional value chain** (`if <cond> { <then> } else if … else { <else> }`; a
plain `if`/`else` is the one-arm case), an **early return**
(`if <cond> { return <A>; } <B>`), a **guard chain** (two or more early returns
followed by a tail), a **match** over literal patterns with one-expression
arms, **`let` bindings** followed by any of those or a tail expression,
including a **tuple destructuring** whose pattern is quoted verbatim, a
**single expression** with no control (`true`, `"edit"`, `None`, a path, a
struct literal, a call chain; only a **top-level** boolean or comparison
operator makes it a proposition, so a comparison nested in a call argument is
still a value), a **statement sequence** (`a(); b(); tail`,
each statement quoted verbatim; a statement that is a binding or a control
block is explained by its own law and spliced, and a tail that is a block is
explained as a block, never quoted as a returned value), or an **accumulating
`for` loop**
(`for <p> in <xs> { <acc> += <e>; } <acc>`), including one **guarded**
accumulating statement or a **multi-statement** body. The accumulated element
may be the loop variable or a deref of it (`acc += *x`): iterating a slice
yields references, and the deref is the element's shape, not a different
reduction. A **computed element** is a map before the reduce
(`items.iter().map(|item| item.abs()).sum()`): the source iterated `&T`, so
the closure receives a reference; a request's map is written in values and
copies first (`.copied()`), which is why the two carry different effect kinds.
A **fallible element** (`x.as_int()?`) whose tail is the function's own
`Ok(acc)` is a `Result` sum: the writer emits
`Ok(chain.sum::<Result<T, _>>()?)`, taking `T` from the declared `Result`
return. Without that tail, without a `Result` return, or in an adapter that
declares no fallible reduction (TypeScript), it refuses by name. A manual
accumulator stated this way lets `optimize` replace the loop with the iterator
chain, because the sentence is a law, not a copy. A binding whose value is
a control expression **composes** with the rest (`let x = if c { a } else { b };
tail` is ``binds `x` to `a` when `c`; otherwise `b`; and <tail>``); a struct
literal or closure is one value, quoted verbatim; a block (`{ … }`) is not a
value. A **block body is itself a body**: a branch or a tail may contain
bindings and statements, explained by the same laws. An **empty body** is one
clause: `does nothing` (the reader has already stripped comments). A **line
comment is not
code**: it is skipped before parsing and never quoted (the check compares
code spans with the body's code, comments excluded). A **declaration with no
body is not a function to explain**: a trait method or a `declare function` is
skipped, not reported as a refusal, so `map` and `check` count the same file
the same way. The condition, pattern,
and outcomes are read verbatim by balanced-brace scans. A **nested control
branch** (an inner `if`/`match` inside a branch) refuses because two
`when`/`otherwise` clauses without a delimiter are ambiguous; a body
containing a **backtick** refuses because the sentence delimits code with
backticks; a guard, a nested block inside an arm, or trailing steps refuses.

**A directory that reads nothing is not clean.** `check` on a directory
reports the exit code of every body it read; when the files hold no function
body at all the run refuses and names the count, because a zero read and a
directory of exact bodies are otherwise the same exit 0. The same holds for a
write: it re-reads its own emission before it keeps it.

 A value that is
itself a template literal is fenced with a longer run, and the projector
removes exactly the sentence's run — never every tick, which would turn
`` `a${x}` `` into `a${x}` and write invalid TypeScript. A reader fences a
value once: a double fence makes a code span indistinguishable from a
literal's own delimiters, so the reader never adds the second layer. The
inverse is one function (`unfence_span`); `fenced`, the map clause, and the
render body call it, and none re-unfences a field the parser already unfenced.

**A conditional loop is a clause, not a quote.** `while <cond> { <body> }` is
read as ``while `cond` [clauses]``, projects to a `while`/`endwhile` effect
pair, and emits as the loop in both adapters. The law states the loop only
when nothing is lost: every flat clause in the body is one line and the body
has no blank-line spacing. A sentence flattens a statement's whitespace, so a
multi-line statement cannot be recovered by the emitter; for such a body the
quoted block remains the faithful form. Measured on the workspace: 32 of 173
`while` bodies state the loop structurally; the rest keep the quote because
their bodies carry multi-line statements.

**A range loop's step is its spelling.** A counted loop is the range sentence
only when its step is the writer's postfix increment (`i++`); a prefix
(`++i`) or an additive update is a different source form and is not folded into
the range, so the source's step survives.

**A count class is typed.** `how many digits X has` counts characters when X is
text and counts base-10 digits when X is an integer; the declared type decides,
and the translator is never asked to spell a character method for a number.
Rust writes the integer count `checked_ilog10().unwrap_or(0) + 1` (unsigned) or
`unsigned_abs().checked_ilog10().unwrap_or(0) + 1` (signed), TypeScript
`String(Math.abs(n)).length`, and Python `len(str(abs(n)))`; a text subject
keeps the character class. A declared signature is the source's own types: the
writer does not re-infer them over the user's declaration, so `digits(n: int)`
stays `int`. A quoted value is judged by its code mask too: prose with inline
spans loses its backticks and is not a value.

**A word operator's operands are values.** `and`, `or`, `is` and `in` join
values only when both sides are values: a single token, a call or member
expression, a digit or underscore name, or a nested operator chain. A capital
is not a marker: `an HTML div that displays Image cannot be displayed and a
link to src` is prose and refuses, while `version is not None and inclusive`
is code. A prose conjunction that slipped through was quoted as a body and
failed read-back; it now stops at the projector.

**A condition is code, not prose with spans.** The condition of a value arm is
a code predicate or a declared phrase. A sentence that embeds code spans inside
prose (`the lowercased `filename` ends with one of the extensions`) is prose,
not code: the expression scanner reads the span as a template literal, and a
writer that accepted it would emit the sentence as a condition. The arm law
unfences the condition with the code mask and requires an expression, so prose
with spans refuses while a quoted literal that itself contains a backtick
(`text.contains('`')`) survives; a single fenced condition is code, and a
dispatch (`S is K`) is a declared phrase with its own law.

**A guard arm that carries a block statement is bracketed.** `if c {
  reserve(); unsafe { push() } return; } tail` reads as a run whose `; ` would
  end the guard after the first clause, so the arm states the bracket
  (`when c [then …; then …]`); a flat `when c, then X; then Y` runs the rest
  unconditionally. A run without a block statement keeps the flat form.

**A guarded binding is a bracketed arm.** `if c { let x = f(); }` states the
guard and the binding: the reader writes `when c [binds x to f()]`, not the flat
`when c, then binds x to f()`. The flat form has no projector law — the binding
runs unconditionally — so a sentence that keeps the guard states the bracket.
A test that pins the flat spelling pins a sentence the engine cannot keep
scoped; the projection is the check.

**One chain arm is a clause list.** The two reader laws that state an `if`
chain compose an arm the same way: a run of statements is one bracket joined
with `; `, never a comma run — a comma join puts two `then` clauses in one arm,
and the projector reads the arm as a single statement whose text still carries
backticks. The chain cue is `else when`; the writer spells `else if` from
`chained`, and a braced `else` from the block.

**An arm that is a run is a block.** The flat chain form states one clause per
arm (`when c, then X`), so an arm with two statements is bracketed
(`when c [then X; then Y]`). Written flat, the second statement reads as a second
clause of the chain — `when c, then X, then Y` — and the projector cannot state
its scope. The reader declines the flat form; the block law brackets it.

**The arm's form decides the collapse.** `otherwise [when c, then X]` is the
source's `else if`: the projector marks that arm `chain`, and a writer with
`else if` spells it. `otherwise [when c [ … ]]` is the source's
`else { if … }`: a bracketed arm states a block, so it stays nested. The two
spellings are one meaning, and the sentence — not the arm's body — says which
one the source wrote.

**A branch's form is its clause.** `returns a when c; otherwise b` is the
expression form; a whole-body guard is read as the branch and re-emitted
exactly. `when c [returns a]; returns b` is the statement form: a reader whose
source returns states the bracket, and the sequence builder's `ReturnIf` spells
it. Stating a statement as the value chain puts an expression in a statement
position, which is how a Rust-shaped tail once reached Python. An **else-if is a
clause pair**: `otherwise [when c [..]]` followed by `otherwise [..]` nests, so
one `when` chain is one `if`/`elif`/`else`; a writer that has `elif`/`else if`
spells it, and a bare fallthrough after the chain stays a sibling tail.

**An empty loop body is a loop.** `for x in xs {}` iterates and does nothing:
the sentence states the loop (`for each x in xs, does nothing`), the projection
keeps the loop frame, and the writer spells the empty block. `does nothing` is
the whole body's clause only when it is the whole body; a loop body that states
nothing is not an empty function, and dropping the frame would turn a loop into
nothing at all.

**A `; ` inside a value is data.** A clause separator is a `; ` outside every
fence, not the first one in the text: an array length (`SmallVec::<[i32; 987]>`)
and a string (`'.EXE;.CMD'`) keep theirs, so a body that is one binding stays
one binding. A law that tests `text.contains("; ")` is testing a byte, not a
clause boundary; the splitter that knows fences is the one to ask.

**A bracket is a statement block.** `for each x in R [ … ]` states that the
body is a statement run: a loop discards its value, so the last clause inside
the bracket is `then`, never `returns`. A clause phrased `returns` for a place
update (`total += if c { 1 } else { 2 }`) or a control statement (`if c { … }`)
would make the writer emit `return …`, so the reader states the step. The same
law governs a one-statement body: `for i in 0..n { let x = f(i); }` is
`for each i in 0..n [then binds x …]`, and the writer keeps the loop.

**A body's statements before its whole-body block are clauses of the same
body.** When the last statement is a control block (`for`, `while`, the guard
chain), the block's own clause is the body's head, and the statements before it
are still clauses of that body: `let a = 1; for i in 0..n { }` is "binds a to
1; for each i …". Reading the block as the whole body and dropping the prefix
loses a statement the source wrote; one Rust sweep measured 21 published
functions this way.

**A scope is a clause with a block.** `with <resource> as <binder> [ … ]`
binds a resource whose lifetime is the block: the header's operands are code
spans, the body is the clause grammar's own block, and the adapter spells the
scope. A **recovery** is the same law with up to three blocks: `try [attempt]
except `<E>` [fallback] finally [closing]`; the handler and the closing are each
optional (at least one is stated), the caught type is a code span, and the
adapter spells `try:`/`except E:`/`finally:`; an adapter with no spelling
refuses by name. Both are statements with a form and a close, not quoted strings. The
binder is a single name; a scope may list several managers, and one typed handler per clause is the
declared limit this pass.

**A TypeScript adapter is the same law.** `code_ts::explain_function` reads a
`.ts`/`.js` file and recognizes the same shapes in TypeScript syntax: a
`for (const x of xs)` accumulator, `xs.reduce((a, b) => a + b, 0)`,
`xs.filter(...)`, `xs.map(...)`, an early return, and arithmetic. The sentences
are the ones above — `filter` and `map` are named semantically, never quoted —
and a function name keeps its case (`sumOf`, not `sumof`). A **conditional loop** is the same clause as Rust's:
`while (cond) { … }` is read as ``while `cond` [clauses]``, and a clause may be
a guarded `break`, a guarded `sets`, or a plain `sets`; the body's writer emits
`let`/`const` from whether the name is rebound. A shape outside the
laws refuses by name. Measured on `tmpagent/ts`: 5 of 6 functions explain
(`sumOf`, `productOf`, `positives`, `doubled`, `sign`); `countLines` (a
split/length expression) refuses. Rust and TypeScript give the same sentence
for the same shape (`positives` in both: ``keeps the `values` when ...``).

**A callable bound at a call is named by its binding site.** A test or bench
callback has no identifier: `test("label", () => { … })`, `bench.add("x", …)`.
Its owner is `callee(<label>)` — the callee's receiver and property with the
label literal in the source's own quotes (`test("label")`,
`bench.add('rndm')`). A fluent chain is one receiver, so its calls are named by
that receiver and the method (`bench.add('x')`), not by the intermediate calls.
The span is the call; the body is the callback's block, or its arrow
expression. A `describe` group is the same body and nests: its callback holds
the next rank of named callables. A repeated `(callee, label)` is qualified by
the call's line (`test("x")@12`); a bare duplicate refuses with the qualified
names, and a repeat that survives the line qualifier is reported by name, never
bound to one site. A callback without a string-literal label (`xs.map(x => …)`)
is not a named body. The writer re-emits the call: the source's own arguments
and closing text, with the callback's head and body in place. The name is a
label, not an entity id: it never enters a claim, an inference, or a ledger row
outside its file.

**A body is one statement grammar.** The statements of a sequence, a `while`
body and a `for` body are the same productions: a guarded return, a guarded
append, a guarded statement, a guarded block, a binding, a set, an append, a
restated statement, a returned tail. Only the delimiters differ — a loop body
is a bracketed clause run. A guard has one spelling in every position,
``when `c`, then <clause>``; it does not move behind the clause in a loop.
A statement outside the named productions is restated (``then `X```), which
keeps its span and emits verbatim, so an unknown statement is still read rather
than quoted whole.

**A unit function's tail is a statement.** A function that declares no result —
no return arrow, or `-> ()` — returns nothing: a final control expression or
macro call is written `match …` / `println!(…);` without `return`, and read as
``then `…```, not ``returns `…```. A function that declares a value keeps
`return`, and a helper that returns a value keeps its `return` at the call site.
The declaration, not the tail's shape, decides, so the same `match` is a value
in one function and a statement in another. The function tail is the statement
position; a bracketed arm or body carries the same form. A flat (unbracketed)
loop body keeps the pre-unit form, and the flat form is not promoted until its
measurement says the statement reading is exact.

**A production is tried, then the span is kept.** A loop or a branch that fits
its clause becomes that clause — ``for each `x` in `xs` [ … ]``, ``when `c`
[ … ]; otherwise [ … ]`` — so it composes with its neighbours. A control
statement that does not fit is restated whole, multi-line and all; only a
statement that cannot be restated at all (not a control statement, not
terminated, not an expression) is refused. Refusing a shape the reader could
have quoted is a coverage loss with no soundness gain, and a per-class count
hides it: moving bodies from "read" to "refused" leaves the total unchanged,
so a change must be diffed per function.

**A statement is one syntactic unit.** An `else` belongs to its branch and a
`catch` or `finally` to its `try`, so the reader never cuts between them: an
if/else chain is one statement and restates whole. A control statement is a
statement by its head, braced or flat, terminated or not. A terminated
`return v;` is a statement too: the source's `;` decides that it is a step, not
the body's value, and the form names the exit so the writer re-emits the
keyword; only the unterminated tail expression is the value. A restated span
carries no final terminator — the emitter owns punctuation — so a flat control
statement is validated by its head and terminated on the way out.

**A code request is not a book question.** A prompt that names a code artifact —
an authoring verb (`code`, `make`, `write`, `build`, …) plus a code noun or a
path-shaped destination — is the code path's, even when one of its words also
matches a library title (`typescript` must not become a book). The compound
`code review`/`code audit`/`code check` names the reader, not an authoring
verb: the object is a document to judge. The destination
is a path-shaped tail (`in <path>` or `to <path>`), never an expression:
`to part.trim()` is the clause's value, and a method call is never the file.
A relative destination resolves against the request root, and the crate root is
the process directory (`.`), never the empty path. A builder claims a sentence
only when its grammar **types** it; a target-prefixed sentence it cannot type is
the language adapter's, which answers with its own named refusal. The builder's
literal wrapper (`returns a string that contains X` → `returns X`) and the
language noun (`rust function` → `function`) are spelling, not a second
grammar: the mechanism still comes from the clause law. A join whose collection
is not bound by the declared signature refuses by name
(`a join needs the declared signature of the function`), never as a guessed
`text.split(',')`.

**A transform's receiver is an expression, not only a name.** `text.split(',')`
is the collection a map reads, exactly as `values` is; a call chain whose own
`.filter(`/`.map(` is a composition with its own law, not a base. The reader
and the writer share the shape, so a generated `split(…).map(…).collect()`
re-projects to the spec that emitted it.

**The body is after the return type.** A return type may carry braces, including
inside generics (`Array<{ a: string }>`); those braces are type data, never the
body. The body is the first `{` at depth zero after the type, and a declaration
with no such brace has **no body** — a signature-only print refuses instead of
being read as code. A test-from-sentence may never bless a writer that dropped
the body; the reader is the first guard.

**A filter is a join's element law.** `keeps each x in xs when cond, then joins
the results with sep` is one body: the predicate filters, the collect owns the
elements, and the join consumes them. The copy form (`cloned`) is the
adapter's, because the collect and join are its spelling, not the mechanism's;
the sentence states the predicate and the separator, and the emitted body reads
back to it.

**A join is a collection law, with or without an element law.**
`parts.join(", ")` is one body; `xs.map(f).join(sep)` is the render body. The
separator is the source's spelling (a named `comma`/ `newline`, or a literal).
The read-back of a call-chain receiver and a `.join` is a **render
capability**: the construct certificate enables it for the body the writer just
emitted, while the reader of arbitrary source keeps them uninterpreted — a
`Path::join` and a slice join differ by a type the sentence does not carry, and
an audit must not claim a path is a collection.

**A rewrite may not drop what the sentence cannot carry.** A comment is
documentation, not code: the reader strips it before any law, and the sentence
has no slot for it. So a rewrite that reprints a body and would remove a
comment from it is refused rather than applied — the code may be the same, the
file is not; the patch path keeps the comment instead. For the same reason a
terminator is not meaning: `x()` and `x();` are one statement,
and a body that differs only in punctuation is canonical already. Churn that
changes nothing is a change the user did not ask for.

**A rewrite may not change bytes without changing tokens.** The write path is a
patch over the source, not a reprint: when the token stream is unchanged the
source is written back as it stands — comments, layout, blank lines — and when
the token stream changes only the law's lines are replaced. `update` takes the
patch as the write, so a body the printer would reflow stays the source it was,
and a commented body keeps its comment by construction. A rewrite still has to
name the lines it changes: a path that reprints a body from a sentence is a
mechanism change, not a reformat, and it may not reflow the lines the law did
not touch.

**The optimizer edits by law, not by print.** A rewrite is the diff of a
declared law applied to the source text; the printed body is a comprehension
gate, never the edit. The law names the statement it removes and the statement
it writes, and the line splice is that diff. Splicing a printed body would
apply the writer's choices — a binding it dropped, an arm it re-split — as if
they were the law's, so a law that cannot state its diff is a synthesis, not an
optimization, and it lowers through `synth_body` instead of `optimize`. A body
no law names is returned unchanged.

**A law's rewrite is re-read before it is kept.** The law names the diff, but
the body it writes must still explain as a sentence and project back to the
same operation; a body the engine cannot re-read is a named refusal, never a
write. The gate is not a spelling check: a `sort_by_key` + `first` ->
`min_by_key` move reads back on a simple key and, after the whole-body guard, on
a reference-return tuple inside a statement run. The guard is load-bearing: an
inverse reader that matches a `min_by_key` anywhere in the body treats the
statement prefix as its collection, and the sentence it writes is not the
operation. A chain must be the whole body; a chain inside a sequence is a
quoted clause, and the sequence reader rebuilds it exactly. The identity is the
refinement certificate's operation (the `ArgMin` key), not the raw statement
sequence: the certificate states the move, the read-back proves the written
body is the same sentence, and the covering test plus `check` prove the
behavior. A law that removes the only mutation must also drop the now-unused
`mut`; the read-back is a reader, not a compiler, so the crate's warning gate
is a separate obligation. (Figures in `tasks.md`.)

**A condition binding is the condition.** `let x = e; if x { … }` is
`if e { … }` when `x` is read once and nowhere else; the value is evaluated
once at the same point. A second read, a self-reference, or a line that is not
an `if`/`while` condition keeps the binding. The law is line-local and its
oracle is the crate's own test suite; a candidate without a covering test is
refused, not rewritten.

**A single-read local is its value.** `let x = e;` immediately followed by the
statement that reads `x` exactly once may be replaced by that statement with
`e` at the read: the name disappears because every use did, and the value is
evaluated once at the same point in the sequence. A second read, an intervening
statement between the declaration and the use, a use inside a closure that may
run later, or a non-adjacent use keeps the binding. A rewrite that removes the
name without substituting its initializer at the covered use is an erasure and
still refuses; the guard is use-coverage, never name-presence. A type annotation is not part
of the pattern: a comma inside `Plugin<[], Root>` is type data, not two slots;
the binding pattern ends at the top-level colon. Two spellings are
not a deferred capture: a logical `||` whose operands precede the read is the
boolean operator (only a single pipe, or a `||` before the read, marks a
closure), and an indented blank line at the end of a body is layout. The exact
splice ignores both, so a one-read substitution is not refused on a line
neither side changed. Several such substitutions may be proved together when they are
independent: each read survives as its own line, each declaration line goes,
and one exact splice carries all the initializers. If one removal's read is
another removal's declaration, the intermediate step disappears with it — that
is a chain, and the source named it, so it refuses by name. Measured: ryu
1.0.23 goes from 2 refusals to 0 with 3 rewrites and 29 tests green; itoa's
`mulhi` folds two locals and its 13 tests stay green; favorfind's two cascades
become rewrites and its suite keeps its one pre-existing failure.

**A line law is its own witness.** A rewrite the line laws state carries the
law's own proof (the exact splice or substitution), so it does not need a test
to be *proposed* or applied; the project's own suite is the oracle, and a
failing compile or test reverts the file. The suite is the project's, not the
tool's: Rust runs `cargo test`, and a TypeScript package runs its declared
`scripts.test` through its lockfile's package manager (`bun`/`pnpm`/`yarn`/
`npm`), falling back to `node --test` when it declares none. A sentence-writer
rewrite has no such witness and still needs a covering test that names the
function. The erasure guard is the sentence writer's: a law's splice is its own
witness (a run of pure locals folded into one expression is exactly what the
law proves), so a chain the law folded is not an erasure. A substitution can move
a borrow of a temporary into a longer-lived expression (`&(f(x)?)`); the
borrow checker then refuses the candidate and the batch reverts — the compiler
is the oracle for that class, not the law. Two guards are the law's own: a
computed binding behind `&name` refuses (the block form included), and a `try`
range is read from a mask where a regex literal is data, so the `//` in
`/^https?:\/\//i` is not a comment and `return await` inside the `try` is not
dropped.

**A run of pure locals is the tail.** A run of local bindings whose names are
each read once on the following `return` line folds into it: a template tail, a
call argument, a tuple. The initializer must be a pure value; a call or a `?`
is a step and is never duplicated. A statement terminator is the adapter's —
Rust requires `;`, TypeScript's ASI omits it — so the law reads the binding
either way and writes the tail in the source's own style.

**A named item is not a local.** The substitution law applies only to the
adapter's *local* bindings: in Rust a `const` (or `static`) is a named item the
sentence carries, so even a single-read constant keeps its name; in TypeScript a
`const` is an ordinary local and may inline. The declaration table says which
keywords are local; the reader never infers it from the name.

**A statement run keeps each statement's own terminator.** A control block ends
itself, so no `;` follows it; an expression block (`unsafe { … };`) keeps the
`;` the source wrote. A condition may itself carry a block expression (`if
unsafe { *p } == b'-'`): the condition scanner skips that block's braces, so the
body's `{` is the opener and the block is not read as a guard arm. Each arm states its own form: a bracketed `then` with a single-statement
`else` is `when c [ … ]; otherwise X`, and the writer keeps the braceless
`else` even when a tail follows. The `else_braced` field carries the form
through the block IR.

**A block expression statement keeps its terminator.** `unsafe { … };` and
`const { … };` in statement position are statements with a `;` that belongs to
their spelling; a control block (`if`, `for`, `while`, `match`) normally omits
one. A block expression is not a bare value: the reader restates it and the
writer reprints the span, terminator included, so the code→prose→code round trip
is byte-exact. This is the reprint path; the optimizer's equivalence class may
still hold that `x()` and `x();` are one statement.

**A borrowed temporary keeps its owner.** A computed initializer whose single
use takes a reference (`strip_lead(name, &value_text)`) does not inline:
substituting it writes `&(expr?)`, a temporary the returned reference may
outlive, so the binding stays and the rewrite refuses by name
(`the rewrite would borrow a temporary`). A place initializer (a name or a
field path) already has the owner its reference needs and may inline. The
distinction is the initializer's form, not the method's name.

**A reduction's integer type is the declaration.** A sum, product, minimum, or
maximum emits the integer type the signature returns; `i64` is only the
unannotated default. Assuming `i64` made the optimizer refuse its own applied
rewrite (`-> i32` against an assumed `i64`), so a law that cannot re-read its
own output is not a law. A non-integer return still refuses by name.

**A pre-existing failure keeps its identity.** A write or a rewrite runs the
project's tests before and after, and a failure that was already there is not
the candidate's defect. A TypeScript package names its failures in the runner's
own spelling — a vitest/jest `FAIL` file, a TAP `not ok`, a jest `✕`, or a
Bun `(fail)` name with its timing suffix stripped — and a suite that fails
without a named failure refuses rather than accepting every failure. But a test is pre-existing only when it fails the same
way: the signature is the test's name and its failure kind — Python's exception
class with its message, TypeScript's TAP `code:` — so a body that turns an
assertion into a missing name reverts. A test that fails differently after the
edit is a new failure. Rust's own gate names the test only (`cargo test`'s
`failures:` block); a changed panic message under the same name is a named
limit, partly covered because a body that does not compile is refused outright.

**A localized syntax gap does not erase the file.** A parser's error is a fact
about one span, not about the file: the body whose span holds the error refuses
by name with its line, column and excerpt, and its clean siblings still read.
The adapter's tree need not be error-free for a body outside the error to be
sound; the refusal is the error body's, and a file that still yields no name
keeps the file-level refusal. One inline `import('…').T` parameter type once
made a 1690-line store unreadable; the recovery reads 74 bodies, its clean 73
byte-exact and the one body holding the gap named at `653:16`.

**A spelling that says the same thing is the same body.** `check` compares the
source's explanation with the emission's; when they are the same sentence, a
brace the writer adds around a single arm, an optional terminator, or another
spelling the sentence does not carry is canonical form, not a second body. The
claim is the explanation; the code is one projection of it.

**An operand is code, and a reduction is a value.** A clause operand written
bare is data, not prose: `expense.amount` keeps its dot, and a bare predicate
is a predicate when it carries a comparison or logical operator — the fence is
a spelling, not the grammar. A `returns the <sum|product|largest|smallest|
count> of `expr`` clause inside a sequence is the sequence's value tail, not a
quoted string; the clauses before it are its statements. The TypeScript emitter
spells the tail (`data.length`); Python and Rust refuse a reduction after
statements by name rather than drop the prefix.

**A clause is read whole.** A reduction cue is the clause or follows one owner
name; a multi-word prefix is unread text, not an owner. A binary return's words
after the right operand are a destination (`to src/lib.rs`) or a refusal, never
a discarded second value. Measured: `returns value / 100 and value % 100`
refused instead of writing half a body, and `keeps the digits … and returns the
count of them` no longer reads only its tail. The certificate compares the
sentence with the emission, so a truncated reading is a wrong program no matter
how well it compiles.

**A quoted value is certified by its text.** A request may restate a value in a
fenced span (`returns \`<expr>\``); the emitter writes that span verbatim and the
certificate is that the generated source contains it. The re-reader may name a
mechanism inside the span — a filter, a join, a reduction — and that is the
quote's content, not a different body. This is the declared path for a faithful
spec outside the closed mechanism lexicon. Measured: four quoted tails (a
filter+join, a joined argument list, a nullish chain, a shift) wrote and are
byte-exact; the eight natural-language faithful specs refuse by name. A quote
with no declared signature infers the mechanism's: the quote is read as a body,
the mechanism it names is synthesized without a declaration, and that header is
the quote's. A filter/count quote infers `values: &[i64] -> usize`; a map quote
infers the collection and the element; a guard chain infers its parameters. An
opaque quote — a chain no mechanism names — infers nothing and still needs the
declaration. Inference is the mechanism's own writer, not a type table.

**A question mark inside a fence is code.** A construction prompt whose quoted
tail contains `??` or `?` is authoring, not an interrogative: the router masks
fenced spans before it tests for a question. Before the mask a request ending in
a nullish chain was sent to the reader and rejected as a query about code.

**A value mechanism may be a sequence's tail.** A body that binds a local and
returns a filter or a map states the mechanism as its last clause — `binds
`term` to …; keeps each `option` in `options` when …`. The clauses before it
are the body's statements, not the mechanism's inputs: the transform carries
them as its prefix, the block carries them as statements before a pipeline
tail, and every emitter that spells the mechanism spells the prefix first. A
semicolon outside a fence means the tail is a statement run, so the sequence
law owns it; a reduction and a join keep their own tail clauses. Measured: a
webui filter body and a map body are byte-exact; the four-tree refusal count
falls 3 → 1, and the one left is a map whose element is a block.

**A callback body is an expression.** A map or a filter carries a value, so a
block-bodied callback (`.map((x) => { const y = …; return …; })`) is a statement
body the transform does not carry. The reader must not claim such a map: it
restates the call as a quoted value, which the writer emits verbatim, instead of
emitting a mechanism sentence its own writer refuses. An object literal is an
expression and stays a mapped value. The distinction is the adapter's expression
test, not a search for the first brace. Measured: the webui block-bodied map
body is byte-exact and the four-tree refusal count reaches zero.

**A projection between a filter and a join is the same render.** `keeps each
x in xs when c and maps each x to v, then joins the results with s` is one
body: the filter's binder is the map's binder, and the join consumes the
projected value. The emitters spell `.filter(…).map(…).join(…)` (or the
comprehension), and the TypeScript and Rust readers re-project the chain to the
same sentence. The natural-language condition ("the key is not empty") still
needs the declared comparison; the stage sentence is the declared path, and a
one-stage filter+join remains its own law.

**A literal list joined is a render.** `returns the a, b and c joined by S`
projects to one `list_join` body and writes `[a, b, c].join(S)` in TypeScript
(the Rust and Python adapters refuse it by name until they spell it). Each item
is an expression, or a noun phrase whose parameter name is the shared identifier
mapping (`filter type` → `filter_type`); the list has at least two values, so a
single collection stays the collection-join law. The inferred signature takes
the bare names as parameters of the join's element type, text; the request never
stated more, and a caller that passes a number is the compiler's to judge. This
is the declared path for a faithful spec outside the mechanism table, and the
literal wrapper (`returns a string that contains …`) is spelling in the
TypeScript construct as it is in Rust.

**A nullish fallback is one body.** `returns A when present; otherwise B when
present; otherwise D` carries the values and the default; the first present
value wins. TypeScript spells `??`, Rust `.or(…).unwrap_or(…)`, Python `or`.
Each adapter owns its presence test — `??` is nullish, `Option::or`/`unwrap_or`
is `None`, Python's `or` is truthy — so the sentence is one *shape* with a
per-language predicate, never a claim that the predicates are equal. All three
adapters read the body back, so a constructed fallback round-trips.
The web header sentence is an **input normalisation** to this body — the header
keys and the declared `Request` are the front-end's, the fallback is the shared
body — not a separate law. A prioritized header list is the same body:
`returns the first <noun> from the A, B, C, or D headers, or <default> when
none is present` is a `??` chain of
`request.headers.get("a")?.split(",")[0].trim()` and the default; the first
present header wins, and a comma list takes its first element (the original
client). The keys, the split and the `Request` are the front-end's; the
fallback is the shared body. A general fallback over arbitrary expressions writes
when the signature can be declared; an opaque expression without one still
refuses. The clause leads with its subject like every other clause, and a
fallback after statements is the sequence's value tail, not a body that swallows
them: the binding before it stays a statement.

**A factory-assigned callback is a body its binding names.** `const X =
createComponent((…) => …, "path")` is a module-level callable: the binding is
the name the author wrote, and the callback is its body. A call with a function
literal and a **string label** is a registration; a collection operation
(`xs.map(cb)`) has no label and is not a callable binding, because its value is
the collection, not the callback. The locator names the body; `explain`,
`check`, and the optimizer then accept the printed name.

**A mechanism tail is a body, not a spelling.** When a mechanism is the value
of a statement run, the tail is the body node itself; each adapter spells it
in its own syntax. A shared string tail (`a ?? b`) would put one language's
spelling in the IR and make the other writers emit it, so the reader composes a
`SequenceBody` and the TypeScript writer emits `??`, Rust its `Option` form,
Python `or`. This is the same composition for a bound quantifier, and for a
`find`/`first` tail after bindings: `binds `byte` to `input[0]`; returns the
first `v` in `xs` when `p(v)`` is a sequence whose value is a `First`, not a
mechanism that swallows the bindings. A mechanism that is the *whole* body
keeps its own row; only a mechanism that closes a statement run is a tail. A
map before a join is the join's body, not a sequence's statements. A literal
list joins the same way: `returns the `p` and `q` joined by `/`` closes a
sequence as its value tail (`ListJoin`), with the guard and loop before it as
statements. The tail is the run of value effects that closes the spec — a
list's items belong to its join — so the split point is the first value effect,
not the last one.

**A path's last segment is one value.** `returns the last path segment of
`X`` splits on the path separators and takes the last piece. TypeScript spells
`X.split(/[\\/]/).slice(-1)[0]`, Rust `X.rsplit(['/', '\\']).next().unwrap_or("")`.
The separator set is the path's own, not a data class: a different split (a
capture group, a user regex) is a quote, not this body. The sentence is the
contract; each adapter owns the split spelling and reads its own back.

**A path name normalizes in one body.** `returns the trimmed `X`, keeping the
two-segment form and otherwise the last path segment` trims, splits on the path
separators, keeps both segments when exactly two are non-empty, and otherwise
takes the last. The request names the source by its noun (`model name` →
`modelName`), matched word-by-word against the declared parameters, not by a
per-name table. TypeScript writes the body and reads its own emission back; a
different rule (three segments, a user split) refuses. The body reader is the
writer's inverse for this canonical shape; a different body stays the generic
sequence.

**A wide product's high half is one algorithm.** `the high 128 bits of `x`
times `y`` and `the upper 128 bits of the product of `x` and `y`` are the same
mechanism: the 128x128 product's high half from 64-bit limbs. `high`/`upper`
and `times`/`the product of … and …` are wording, not a second law; the
operands are scalars and the body is fixed.

**A guarded list join is one body.** `returns `V1` when it is not `"X1"` and
present, `V2` when it is not `"X2"` and present, joined with a comma` carries
the value/exclusion pairs and the separator. A term is kept only when it is not
the excluded literal **and** present, which is the source's `cond && value`
followed by `.filter(Boolean)`. The request names the object's fields by their
words (`selected type` -> `selectedType`) and keeps the exclusions' case
(`All`); a term that does not resolve to a declared property refuses. The
reader is the writer's inverse for the array/filter/join spelling; a different
separator or a truthiness choice is stated, not assumed.

**A JSON key-value recovery is one body.** `returns the key-value pairs of the
parsed `X`, or an empty array when the JSON is invalid` parses `X`, rejects a
non-object or an array, maps `Object.entries` to `{ key, value: String(value) }`,
and returns `[]` when the parse throws. The source is the signature's single
string parameter: the sentence names the parsed form, not the raw argument. A
different shape or a missing string parameter refuses.

**An empty value is the type's own.** `returns an empty `T`` is `T::default()`:
the representation belongs to the type, not to the sentence. A constructor whose
type's `Default` calls the constructor (`new` -> `default` -> `new`) would
recurse, so the construct refuses by name; the guard runs on the plan before
any edit, so the ambient route cannot attempt it either. The idiom writes only when the type
is present in the crate and its `Default` is not a cycle; the compile check and
the cycle guard are the oracles.

**Prose between spans is not one value.** A sentence that quotes several
values (`the `a` and `b` joined by `c``) states a relation over them; the spans
are its operands, not one expression. A sequence tail, a quoted return, and a
loop tail refuse it by name rather than splice the sentence into the body. A
fence is a run of backticks, so a template literal inside a triple-fenced span
is data, and an unclosed run is not a fence.

**A literal is data, not layout.** A template literal is masked like a string,
so a prose cue inside it is data. A `${…}` interpolation is code, and an inner
template inside it is one span: the scanner skips the interpolation's balanced
braces and nested literals, so the inner backtick is not the template's close.
(The cue scan still treats the interpolation as template text, so a ` when `
inside it does not read as a clause.)
Re-indentation changes only code lines: a line that starts inside a literal
keeps its leading spaces, because they are part of the value. The comparison
that decides "exact" collapses code whitespace only; literal whitespace is
compared byte for byte. A fence's width is its own, so a value that contains a
backtick is fenced wider (`` `` `x` `` ``) and one backtick does not close it.
A language that spells no literal with a backtick (Rust) reads one as code
unless a string, char literal, raw string, or comment holds it, so a char
literal `` '`' `` survives where a prose fence does not.
A declared parameter list is the request's own signature whether or not it
states the return type: `f(...xs: number[])` keeps its rest marker instead of
taking the body's inferred parameters.

**A fold may state its own step.** A reduction need not be one of the named
operations: `folds `C` from `I` with `A` and `B` giving `V`` is
`C.reduce((A, B) => V, I)`. The collection, the identity, both binders, and the
combining expression are the source's own spans, so any associative step reads
and re-emits without an operator table; `sum` and `product` keep their named
sentences. The fold must be the whole expression (a trailing `/ n` is an
average, not a fold), and a block-bodied callback is a statement the fold does
not carry. An adapter that has no fold spelling refuses the body by name.

**A backwards digit write is a side effect, not a value.** `writes the decimal
digits of `V` backwards into `O`` is `while V >= 10 { O = O.sub(1); *O = b'0' +
(V % 10) as u8; V /= 10 }` then the final digit. It returns nothing: the caller
owns the pointer and its capacity, and the source's signature says `()`.
Dereferencing a raw pointer is `unsafe`, so the emitted function is `unsafe fn`
whatever the request declared — the language law, not a name list. The reader's
inverse is bounded: only the canonical loop shape maps back; any other loop
stays the generic sequence.

**A safe byte slice to text is one value.** `returns the string formed by the
bytes of `X`, or the UTF-8 error` is `core::str::from_utf8(X)`: the error arm is
the UTF-8 check, not a panic and not an unchecked cast. The unsafe
`MaybeUninit` variant is a different contract (the caller guarantees the bytes
are initialized) and stays refused until that precondition is stated.

**A collection quantifier is one body.** `returns whether any|all <p> in <xs>
satisfies <c>` carries the binder, the collection, and the predicate; `any` and
`all` differ only in the empty case. TypeScript spells `xs.some((p) => c)` and
`.every`, Rust `xs.iter().any(|p| c)` and `all`, and the TypeScript reader keeps
the callback's own parameter text — a type annotation included — so the reprint
is byte-exact. A bare `p => c` and a statement-bodied callback are different
spellings the emitter does not write: they stay quotes. A quantifier after
statements is the sequence's value tail, composed as the mechanism body, so it
is named like a whole-body one.

**A grouping and a dedup are one fold each.** `groups each <x> in <xs> by <k>`
is a fold into buckets; `keeps the first occurrence of each <x> in <xs>` is a
fold that keeps the first item, in source order. Both carry the binder and the
collection; the group key is the sentence's own expression, and the dedup has
no key. The derived covering test is a property, not a fixed answer: every
input appears once and each bucket key is the key expression evaluated on its
value (so `% 2`, `% 3`, and `/ 10` are the same law); the dedup output is the
first-occurrence list. A language spells the bucket map or the set guard; the
operation is the fold.

**A delimiter scan is one body.** `counts the <delimiter> in S and returns the
index of the last occurrence when the count is odd; otherwise <default>`
carries `(source, delimiter, default)`. The delimiter is a quoted literal in
the shared law; the adapter owns a web's vocabulary (`code fences` →
`"```"`), so the engine has no web class. TypeScript spells the fence-index
bind and the odd-count ternary, Rust collects `match_indices` and returns
`Option<usize>`, and Python builds the index list in a loop; the emitted bodies
round-trip byte-exactly. The handler owns the delimiter spelling, not a guess.

**A reduction states its binders.** A language whose reduction is a closure
names an accumulator and an element (`reduce((sum, x) => …)`); a language with a
builtin (`sum`, `.sum()`) names none. The sentence states the names when the
source did — `returns the sum of `xs` with binders `sum` and `x` — and the IR
carries the pair (`Effect::binders`, `Transform::binders`). A writer that must
name a closure uses the source's pair; the fallback `(a, b)` exists only for a
body read from a builtin. The pair is two identifiers: a tail that is not that
shape is part of the collection, never a guessed pair. This is rule 16 — a
writer must not invent a form the sentence can state.

**A value is parenthesized by its position, not its last byte.** A ternary or
binary value in a member position is grouped: `a ? b : f()` ends in `)`, yet
`a ? b : f().replace(…)` rebinds the access to the false branch. Inside a call
argument the comma already delimits the expression, so the bare value stands —
`cmp::min(a - b, c)` needs no parentheses. A name that is the target of a
mutation (`i--`, `++i`, `i += 1`) is not a read and keeps its binding:
substituting an expression there would write to a temporary.

**An effect class is declared; liveness is judged.** A callee's class is the
set of ways the call is visible outside the caller's returned value: `pure` is
the empty set, joined by `idempotent`, `observable`, and `fallible`. `Unknown`
absorbs and is the default; absence is never purity. The adapter supplies the
declaration (`@pure` in TypeScript, `# Effects: pure` in Rust), never a name in
the engine. A statement that is one discarded call is dead by definition;
it is removable only when the callee is pure. An unannotated call is kept, as
is a call whose value is read. A wildcard binding (`let _ = f();`) and a
discarded call (`drop(f());`) are dead by construction when the callee is
pure. `drop(name);` keeps: dropping a named value may run a destructor, an
effect the textual law cannot see. A file may rely on its own declarations and on
names it imports by a proof path: a relative import in TypeScript, or a
`use crate::…`/`super`/`self` path in Rust whose name a crate declares once.
A bare import or a `std`/external path, or an unrelated same-name declaration
elsewhere, stays `Unknown`. A closed body is pure by
construction when it
is built from parameters, literals, comparisons, logical operators, `typeof`,
and a ternary, with no call, member access, index, arithmetic, mutation,
allocation, or async/exception operator; a name declared twice is `Unknown`.
That inference is a bounded claim: a coercion that throws is its falsifier, and
the covering test remains the oracle. The covering test still gates the
rewrite.

**A tail return is read last, and a local item is not a step.** A body that is
one terminated `return e;` is the body's answer, but the keyword is stripped
and `e` read by the value laws only after every existing expression law has
declined it, so no law is preempted. A local item declaration (`struct`,
`impl`, `fn`, `use`, `const`, …) is scoped to the block; it may follow the
tail without becoming unreachable code, and it is restated as a declaration
clause, never as the returned value. The projection admits a return followed
only by declaration clauses; the writer groups declarations before the tail,
so source order is a writer form, not part of the sentence, and read-back is
not byte-exact for that ordering. A block-shaped return value refuses by name.

**A lone guard with no `else` is a body, whatever its terminator.** A body
that is one `if` with no `else` and no tail has type `()`: the arm's value
cannot escape it, so a statement arm need not end in `;`. The clause is
`when c [then …]`. An `else` or a tail is the branch law's; a `while` or `for`
with a flat body is not yet a body, because a composed loop body is emitted
without brackets and its `;` would read as a top-level separator.

**The value law owns a final branch only when it reads a value.** A sequence
whose last statement is an `if/else` is a value chain when the chain law can
read every arm; when it cannot, the block is a statement and the clause
grammar reads it. The value law has priority, and its refusal is not a licence
to drop the branch. A bare block at statement level (`{ … } expr`) is a
statement too: its closing brace ends it, exactly as a control statement's
does. Both are one law — a statement sequence is a sequence of statements —
projected onto the two shapes the composer used to refuse.

**A finite loop repeats by class, not by shape.** `repeat(S, 0)` is the empty
set, so a literal zero-trip loop is removed whatever its body. `repeat(S, n)`
is `S` only when the body's class is pure or idempotent: an observable body is
N observations, a fallible body N failure opportunities, and both keep the
loop. The trip count must be a literal, the body one discarded call, and the
call's arguments loop-invariant; an index read, an unknown bound, or a body
with another statement refuses. A named failure identity remains the same
law's next projection.

**A read moves by its position, not its purity.** A single-read binding may
carry a call when the header evaluates it exactly once at the binding's own
point: an `if`/`while` condition, or a `for … of` iterable evaluated before the
first trip. A read behind `&&`, `||`, `??`, a ternary, or an arrow is lazy or
deferred and keeps the binding; so does a read after an effectful earlier
argument, which the move would reorder. Purity decides only a read that crosses
a statement. The covering test still gates the rewrite.

**A sole-field constructor is a projection, not a Rust rule.** A binding read
exactly once by a constructor's sole shorthand slot, at the same point, is the
slot's value: `let x = e; Type { x }` becomes `Type { x: e }`. The engine owns
the read test, the same-point order, and the guards (one read, one slot, no
self-reference); the adapter supplies the slot's spelling — Rust's
`Type { field }`, TypeScript's `return { field }`. A second read, a second slot,
or a value that names its own binding keeps the source. The law is not widened
to generic purity: an initializer with effects is still the adapter's to read.

**A form the header cannot carry is read at the boundary that can.** An
arrow's header ends at `=>` whether the body is `(x) => expr` or
`(x) => { return expr; }`; the header alone cannot tell them apart, and a
writer that guesses costs more than it gains. The form is therefore read from
the source span at the one place that sees it, and passed to the emitter
whole — the same reason indentation is taken from the file rather than assumed.

**The file's indentation is the file's law.** An emitted body is written in
the unit the file already uses — a tab where the file tabs, two spaces where it
spaces — and the optimizer reads a line's own leading whitespace rather than
assuming one. A rewrite that reformats lines it never read is a change the user
did not ask for. For the same reason a rewrite is not an improvement if it is
taller: a returned ternary and a guard plus a return are two spellings of one
sentence, and the shorter spelling stands.

**Projection and emission are two verbs, not one module.** Projection turns
prose into a `Spec` and a `Spec` back into prose; it never spells a body.
Emission turns a `Spec` into a `Body` — the shared IR, `synth_body::from_spec`
— and a `Body` plus a header into one language's text. The verbs that ask for
text (synthesize, refactor-request, loop-request) belong to the adapter even
though a sentence reaches both: mixing them leaves an engine that cannot be
split into crates without a design change, and a crate boundary discovered at
build time is a boundary found too late.

**A guard is a condition, not only a slot.** `if (filters.every((f) => f(name)))
{ push(name) }` guards a mutation exactly as `if (flag) { push(name) }` does;
the guard law asks whether the condition is a value, not whether it is a bare
name. The mutation it guards is what the body is about, and a call that answers
true or false is as good a condition as a flag.

**A conditional expression is a value, stated as one.** `c ? a : b` and
`if (c) return a; return b;` are equal statements but different forms, and a
sentence that reads both as one guard chain cannot tell the writer which to
spell. The expression is therefore quoted as the value it is; the guard chain
belongs to the statement form. Form that the sentence does not carry is form
the writer will guess, and a guess is how a quote becomes a rewrite.

**The reader states the form; the projection does not re-derive it.** A
construct may have two spellings for one effect: a guard with a tail and a
conditional value, a guarded run and a value chain, an unbraced match arm and a
block. Only the reader sees the source, so only the reader can state which
spelling it read; a projection that re-derives the form from the effect has to
choose one spelling and loses the other, and the loss compiles. `code_prose`
reads a value `if`/`else` as a conditional value and an early-return run as a
guard chain, and `synth_body` carries them as distinct bodies (`ValueReturn`,
`Guards`). The writer honours the form the sentence carries; comparison uses the
effects, where the two are equal. A form the source does not distinguish is not
invented, and a body whose form the reader cannot state refuses rather than
taking the projection's default.

**A declaration is a keyword and a name.** The keyword is the declaration's and
the name is the binding's, so they are two facts with two homes — never one
string a consumer splits as it needs. One split feeds every parser, one join
feeds every emitter. A representation that lets a consumer split the string
twice will be split twice differently: the projector and the emitter must agree
on the boundary before either is changed.

**A lexical form inside a span is opaque.** A regex literal is not a comment,
and a pipe inside a span is not the clause's own composition: the adapter's
lexer recognizes `/…/`, so `\/esm?\//` is one value, and the projector tests a
clause's punctuation outside its fences only. Rust has no regex literal, so
this lexer belongs to the adapter — the engine carries the rule that a span's
characters are its own, not the shapes it happens to spell.

**A language is two tables and two verbs.** An adapter is not a file. It is a
pattern table (a syntax node of the language's parse to a neutral statement op),
a template table (that op to the language's own text with holes), and the two
verbs between them: read and write. The parse supplies names, ranges, and
bodies; the tables supply the rest. Everything in between — the clause grammar,
the projector, the mutability scan, block structure — is shared and
language-neutral, so a second language is data.

**An adapter touches the engine only through the declared adapter API.** The
engine owns the IR, the clause grammar, the projector and the laws; an adapter
owns one language's surface, how a body is read as clauses and how a body is
spelled. The API module is that vocabulary and nothing else: spans, statements,
the sentence constructors, the spec and effect types, the body rows. The
boundary is a check, not a convention: an adapter that reaches past the API into
the prose or spec module does not build. A second and a third language must cost
the same as the first; an adapter that reads the engine's internals makes every
engine refactor a per-adapter cost, and invites the adapter to encode a rule that
belongs in the law. A rule that only makes sense for one language belongs in
that adapter, with its own lexicon and falsifier — but it still reaches the
engine only through the API.

**A statement the pattern table cannot name is restated from its span**, never
refused if it is a statement; refusal is reserved for what cannot be restated
at all. A production that would erase short-circuit or single-evaluation
semantics is not a naming: `x &&= v` may not write at all and reads the place
once, so it is restated rather than read as `x = x && v`. A template hole with
no text, or a hole the template never names, is a
refusal by name: the first says a row is incomplete, the second says a row
dropped a field. A table cannot silently drop a field, because a statement's
fields are its meaning and a default would be a guess.

**A mutation is one law over places.** A place is a name, a field, or a
dereference — `s.counts[i]`, `self.field`, `*p` — and a mutation of a place is
the same statement as a mutation of a name; only the emitter's spelling of the
place differs. A call that mutates its receiver (`a.extend(b)`) is a statement
too, not a returned value: it leaves no tail, and no law reads it as an
expression.

**The neutral IR is where a law lives; an emitter may only spell.** A shape the
IR cannot represent cannot be emitted by a second language without the emitter
reaching into the projector, and that reach is the leak the seam exists to
prevent. The falsifier follows: adding one statement kind to a second language
must touch only that language's tables. If the clause grammar or the projector
must change to carry it, the seam leaked, and the fix belongs in the IR.

**A descending index loop is the range reversed.** ``for (let i = n - 1; i >= 0;
i--)`` is ``for each `i` in `(0..n).rev()```. The header is a spelling of the
iterator, not a new effect and not a flag through the block IR; the emitter
recognizes the suffix and counts down. The projector peels a `.rev()` when it
folds an index loop, because a sum or product does not depend on its order. A
header whose step advances a different name, or that has no step, is not this
loop and refuses by name.

**A loop binding keeps its declaration.** A `let` or `var` for-of pattern is
part of the source's form: the pattern carries the keyword through the clause
and the writer reproduces it. A bare pattern is `const`; a body that rebinds
the pattern forces `let`. The adapter neither tightens a mutable binding to
immutable nor loosens an immutable one.

A **conditional value chain** is one conditional law, and its connective is
part of the form. A flat chain (`if a { x } if b { y }`, or a plain
`if`/`else`) states `returns x when a; returns y when b; otherwise z`. An
`else if` arm states `otherwise when b, returns y` and carries
`form = else_if`; the writer joins the previous brace (`} else if b {`), so an
`else if` source re-emits byte-exact. A mixed chain keeps each arm's own
connective, and a flat source keeps its separate `if`s. A trailing
`else { return z; }` block and an arm whose block is not a single return are
not read as a chain: they stay restated or refuse by name, so the writer never
invents a connective. A chain that ends the body is its value; a chain that
follows earlier statements is the **sequence tail**, and the sentence and the
writer both keep those statements before it. An arm may run
statements before its value, read as ``returns `x` when `a` after `S` `` and
carried as `if_value_block` (`if_default_block` for the closing `otherwise`).
The writer emits the same row in the adapter's own spelling (`if a { S; x } else
if … else { T; z }` in Rust), with the arm statements and values as verbatim
spans; an adapter that does not declare an arm block refuses it by name.
A `switch` over one-expression cases is the same law in TypeScript, read as
the **pattern chain** (`returns V when S is K`); the literal dispatch renders
as an early-return chain in Rust and as a `switch` in TypeScript, and a Rust
pattern (`Self::A`) refuses in TypeScript because it is not a JavaScript
value. One spec, one sentence, each language's own shape.
A **literal operand** (`eaten * 10`, `x + 1`) is one arithmetic slot: the
compute law takes a parameter and an optional integer literal, and the same
term explains and synthesizes. A **filter then a map** with no reduction (`keeps the xs when x > 0 and maps
each x to x * 2`) is two effects and one pass:
`filter(...).map(...).collect()`. The map-only branch requires that no filter
is present, so a composed spec can never be silently reduced to its map half.

**A first match is one clause.** ``returns the first `value` in `values` when
`value < 0`, or `None` when there is none`` is one mechanism. Rust spells it
`values.iter().copied().find(|&value| value < 0)` and TypeScript spells
`values.find((value) => value < 0)`; both readers return the same clause, and a
stated fallback is the same row (`unwrap_or` / `??`). The index of that match is
the same law with an integer empty value: ``returns the index of the first …
or `-1` when there is none`` is Rust
`.iter().position(...).map(|index| index as i64).unwrap_or(-1)` and TypeScript
`.findIndex(...)`. A missing index is Rust's `None`, not a default: that spelling
keeps the Rust Option loop, and TypeScript refuses it by name. A stated `-1` is
the neutral index row; Python refuses both rows by name.

**An expression chain carries its form.** A chain whose outcomes are code
spans rather than literals is read by surface: `returns V when C; …;
otherwise D` is a predicate chain and emits the **if/else value** (`if C { V }
else { D }`); `returns V when S is P; …; otherwise D` names a pattern and emits
the **match** (`match S { P => V, _ => D }`). `S is P` is a match because `P`
is a shape (`Self::A`, `Some(x)`, a tuple, a literal alternative), not a
comparison; `C` is a predicate because it is one. The spans are written
verbatim and the compiler checks the binding and the type — the engine
contributes the form and the attribution, not an interpretation. A closure in
a predicate refuses: that sentence belongs to the closed-predicate law, and
quoting the closure would replace a law with a copy.

**A program plan is selected by effect signature.** `program_plan::plan_program`
turns a feature sentence into components — board, motion, spawn, growth,
collision, input, score, render, loop — each with an obligation and a
realization: `derived` (an existing law), `template` (a declared engine
template), or `missing` (with the vocabulary item it names). The game noun is a
label, never a selector: zero effect components yields snake; the same effects
under another noun yield the same components. A template is claimed only when
it is declared, so an unimplemented render or tick is `missing`, not a promise.
The plan is the honest measure of a program: how many parts the laws discharge
and which named vocabulary items remain.

**A return outside a `try` need not await.** `return await p` and `return p`
are the same result to an async caller when no `try` encloses the return: both
reject the returned promise when `p` rejects. Inside a `try` the await is the
rejection route to the `catch` (and it orders `finally`), so it stays. The law
is one line: the splice is the source's own text, and a `try` inside a string
or comment is data.

**A layout-only candidate is not a rewrite.** The optimizer compares the token
stream before proposing: a candidate that differs only in a blank line, an
indentation, or a terminator is the same program and is reported `unchanged`.
A blank line is not a finding; only a token change is a rewrite.

**A loop's keyword is the source's own.** `async for each x in xs […]` carries
the asynchronous keyword into the loop statement; TypeScript spells it
`for await (const x of xs)`, Python `async for x in xs`. The body laws are the
same; only the header is the language's.

**An empty arm is a reachable no-op.** An `if` whose block holds no code (a
comment only) is a step: the condition runs and the block does nothing. The
reader keeps it as `when `c` []`, the writer spells `if (c) {}`, and the
canonical body is byte-identical to the source's comment-stripped body. The
comment stays with the source line: the optimizer's line splice leaves an
untouched arm untouched. Deleting the arm would require a comment-loss policy
and a report; keeping it needs neither, and a comment is documentation the
sentence cannot carry. A rewrite that would drop a comment elsewhere is still
refused.

**A declaration after a value tail restates the body.** A function declaration
that follows a `return` is hoisted: its position is not an execution step, but a
clause sequence has no statement after its tail. Rather than reorder the source,
the reader restates the whole body as one quoted block (`then `<body>``), which
claims no mechanism and re-emits exactly. The rule is bounded to a
`function`/`class` keyword that starts a statement after a top-level `return`; a
returned function expression (`return function (…) {…}`) is still the tail.

**A loop can continue.** When a fold's return is a closed term over the
accumulator (`sum * 2`) rather than the accumulator itself, the tail is the
loop's continuation: the spec carries a `return` effect and the emitter binds
the reduction (`let sum = values.iter().copied().sum::<i64>();`) then returns
the term. The annotation is not decoration: without it `2 * sum` leaves the
integer width open and the compiler refuses (E0283). The term is any expression
that names the accumulator **exactly once**, so a call over it
(`markHTMLString(output)`) is the loop's own post-transform: the sentence
quoted the call, the writer emits it verbatim, and the compiler checks its
other names. A tail that does not name the accumulator refuses, and the
single-return law declines any sentence with a binding or loop clause, so a
fold tail can never be read as a bare `a * b`.

**A fold carries its identity.** The accumulator starts at the operation's
identity, and the sentence states which one: `0` for a sum, `1` for a product,
`""` for a string concatenation. The identity travels with the reduction effect
into the emitter, so `out = out + word` seeded at `""` renders
`reduce((a, b) => a + b, "")` and a numeric sum renders `0`. The seed is the
operator's identity **as the source spells it** — `0`, `0.0`, `0usize`,
`0.0f32`, `1u64` — so a numeric type suffix is a spelling, not a different
seed; a seed that is not the identity refuses, and the emitter never
substitutes an identity the sentence did not name. A reference pattern
(`for &v in xs`) proves `Copy` and renders `.copied()`; a reference iterable
(`for x in &xs`) is accepted only with that pattern. A bare binding over `&xs`
has no `Copy` proof, so it refuses: emitting `&xs.iter().copied()` is a double
borrow, and a wrong rewrite is worse than no rewrite. A **collection** is a
second monoid: the constructor is the identity and the method is the operator
(`Vec::new()` + `push`, `String::new()` + `push_str`), and the projection is
`into_iter()` — the loop's own iterator — with the constructor's type
(`collect::<Vec<_>>()`, `collect::<String>()`). One write per iteration is the
proof; a second append, a step spanning lines, a guard, a mutated iterable, or
a borrowed place refuses.

**An index loop is a range.** `for (let i = 0; i < xs.length; i++)` is the
same accumulator law as `for (const x of xs)`: the reader emits
``for each `i` in `0..xs.length` `` with the indexed value, and the fold
projection recognizes `0..xs.length` together with `xs[i]` as the whole
collection, so the body synthesizes to `.iter().copied().sum()` (or
`.product()` for a product seeded at `1`). An inclusive range or a mismatched
seed refuses: the normalization holds only for the whole collection. A loop
body that is more than one statement refuses by name — reading its first
fragment would explain code that is not there.

**A line law takes a syntax row.** The row is a **token stream** first
(`crates/rheo-reason/src/line.rs`): `DeclAssign` vs `Assign` (Go `:=`/`=`),
`InterpOpen`/`InterpClose`/`InterpSpec`/`InterpDebug` (a format spec or debug
spelling is data), and a lexer per adapter. `LineSyntax` is the transition row
until the matcher reads tokens end to end. `inline_returns` is one law over a
source line. The row names only syntax: the binding (`let`/`const`, or Python's bare
`name = value`), the return terminator (`;`, ASI, or none), whether a bare tail
is a return (Rust only), the comment prefix (`//` or `#`), and the code mask (a
template `${…}` or f-string `{…}` is code; a quoted literal is data). A line
with a comment is refused rather than moved; a two-use binding is kept. The
same law rewrites the Rust, TypeScript, and Python bodies. The only wider
return it accepts is **one template literal with one interpolation that is
exactly the binding** (`return f"Hello {name}"`, `` return `Hello ${name}` ``).
A comprehension, conditional, generator, lambda, walrus or store target is not
this law: it may run zero or many times. A format specifier (`:x`), conversion
(`!r`), or debug spelling (`=`) in an f-string is content, not a code read.
Measured: the Python `double`, `area`, and `greet` bodies rewrite and re-read
exactly; the six wrong probe shapes and the `anyio` quote collision refuse; the
Rust/TS corpora still round-trip.

**A law is read by every adapter.** The TypeScript reader now recognizes the
guard chain (`if (c) { return a; } … return e;`) and the element mutation
(`body.unshift(head)`, `push`, `pop`, `shift`, guarded by `if (!grow)`) and
emits the same sentences as Rust; the plan's laws are language-neutral, the
adapter only supplies syntax. Python's `insert`/`append`/`pop`/`pop(0)` and its
`if not c:` guard are the same two laws. Measured on real modules: TypeScript
and Python each 3/3 explained, and both `rheo update` round trips — the state
body and the chain — rewrite the function to its canonical form with
`node --test` and `unittest` still green.

**A template declares the state surface it reads.** Every row carries the
field names it touches; a test scans each source for `{state}.field` (and the
literal role variable) and fails when a field is neither declared nor a hole.
Composition never hides a coupling: the adversary contact was split out of
`pellet_collect` because it read `ghosts`, so a maze without ghosts no longer
breaks a collectible template.

**The body has a validated block shape.** `block::Block` is the structure every
synthesis passes through: `stmts` (bindings and element mutations, a mutation
optionally guarded) and an optional `tail` (`Value(expr)` or `Branch` whose
every arm is a block with a tail). `Block::validate` refuses an empty block, a
branch arm without a value, an insert without a value, and a drop with one;
`to_body` is the exact inverse of the emitter-facing view, so the emitters are
unchanged while the structure is checked on every path. Two precedence defects
fell out of routing through it: a binding body with an arithmetic tail
projected to the tail alone (the bind frame now precedes the single-return
law), and the filter/map sentences the explainer emits could not be projected
because the parsers required an owner-less, unquoted clause (they now strip the
`` `subject` `` prefix and the code fences). A test now asserts that every
sentence the explainer emits projects back to its own mechanism.

**Mechanism rows are disjoint, not ordered.** A body is a spec that carries a
body-required kind (`bind`, `state`, `arm`, `compute`, `reduce`, `filter`,
`map`) and nothing outside the body kinds. The value laws (`fold`, the literal
dispatch, a call, a string predicate) use kinds the body row does not admit, so
a spec is claimed by exactly one law; the invariant is a test, not an ordering
convention. A body row that refuses returns its own refusal; no later law sees
the spec.

**A function's body brace is not its first brace.** A TypeScript return
annotation may be an object type (`): { total: number; count: number }`), and a
class may follow the function; the body is the brace that ends its declaration
line (or, for a one-line body, the first brace after the parameter list), and
the slice ends at its matching `}`. This is the scanner the reader, the range,
and the refactor path share; taking the first `{` or the file's last `}` reads
the wrong function.

**A declared signature is any `fn` declaration, not only the typed subset.**
The header parser keeps the function's name and accepts generics, lifetimes,
tuples, slices, `Option`/`Result`, and multi-line parameter lists; each emitter
then checks only the types its law needs (an integer return, an integer slice,
unit). A `where` clause, `impl Trait`, a lifetime, or a pattern parameter is
restated verbatim. A declaration statement (`use`, `static`, `type`, …) is
restated, never read as a value, so a sequence of statements cannot be
mistaken for an expression. The emitter is the last gate: a backtick in a Rust
body refuses. Measured: the workspace round trip is exact on 814 bodies (from
574), wrong 0.

**A line-stream CLI is a second family.** A sentence with no grid may still
name a program: `build a cli that counts non-empty lines from stdin` assembles
a crate whose predicate is the derived part (`!line.trim().is_empty()`), whose
stdin loop and print are declared templates, and whose own integration test
spawns the binary with a sample and asserts the count. The family is selected
by the request's effects (a line stream), not by the word `cli` alone; a
sentence with neither grid nor stream refuses. Measured: `cargo test` in the
generated crate passes and the binary prints `2` for the sample.

**A universal negative is a negation of the quantifier.** `No A is B` is
`Every A is not B`: the determiner carries the negation, the quantifier stays
universal, and the subject is the class (`response`), not the quantified phrase
(`every response`). A claim's quantifier is therefore its own field, and the
subject key is the class it quantifies, so `Every response is compressed` and
`No response is compressed` meet as one positive/negative pair with both spans.
Measured on a prose file: the pair is reported with both passages; a claim the
document does not attest returns `unknown` with the missing link. An answer is
the pair, not the first witness: when `is A B?` finds both an assertion and a
denial, it returns both rows and says `contradicted`, because two observations
are two facts and neither outranks the other by position. A Markdown heading is
a sentence of its own, so it separates nothing: `# Policy` followed by a claim
asserts and denies like any other section. Measured: the headed file reports
the pair, and a one-sided file still answers `yes`.

**A family is a declared projection, and a ranked count is one.** The
`build … into <dir>` surface selects a family from the sentence's own
mechanism, not from a corpus: a grid body, a line predicate, or a ranked
frequency. ``reads words and prints the ten most common`` is the projection
`counts each token; orders by count, then word; takes N`, where N is the
sentence's number; the crate it writes carries its own test, and the count
order is total so the output is deterministic. A sentence outside every
declared mechanism still refuses by name rather than writing a guess.
Measured: the request generates a crate whose test passes and whose ranking
is `3 pear, 2 apple, 1 banana` on a sample.

**A statement is a clause at any depth, and a tail ends its block.** The
composer delegates every top-level statement to the same clause classifier the
blocks use, so the two paths cannot disagree. `x op= v` desugars for any pure
place — a name, a field, a deref, an index — because the place is read twice
and a call in it is not pure; a call is refused. `if let` is a guarded clause
with a pattern condition (the TypeScript emitter refuses it by name). A pattern
may itself carry braces (`Gate::Admitted { .. }`), so a block delimiter is found
by structure — the first brace after the pattern's `=` — never by the first
`{`. A call whose argument is a closure is one expression, braces and all. A control block
is a statement only when a `;` follows it; otherwise it is the function's
value. A binding splits at the first standalone `=` at the top level, so a
rustfmt line break after `=` is still one binding, and `==`, `=>`, `!=`, `<=`,
`>=` are not assignments. A control expression is a value: `let x = match …;`
quotes the match whole, so its arms are not clauses of the outer sequence and
the binding is restated faithfully. A nested `const` or `static` item is
restated whole too — it is a statement of the body, never a binding and never
a value. A span flattens whitespace only outside a string: inside one a newline
is data, not a clause break, so the literal is one value and one span. A `returns` clause must be the last of its block, and the projection
refuses one that is not — a mid-sequence tail would silently drop the code
after it. Measured: explanations 1143 → 518, exact 1510 → 1583, wrong 0;
snake 15/16 → 16/16 with `main` identical after synthesis, tetris 15/18 →
17/18.

**A lone tail may be a struct literal; a char literal is quoted.** A body of
one unterminated statement is the function's value when it is one expression —
a struct literal (`Game { … }`) as much as a method chain — and an assignment
or a bare block is not. A `'` opens a character literal only when a closing
`'` follows within a character's width or an escape; a brace inside one is
data. Without that close the `'` is a lifetime (`'a`, `'_`), type syntax and
not a quote: a scanner that opens on every `'` swallows the rest of the line.
The lexer decides by the closing delimiter; Rust is the first adapter, not the
law. Measured: explanations 1136 → 1143, exact 1504 → 1510, wrong 0.

**A dispatch is a scope of arms.** ``dispatch `s` [ `pat` => clause; … ]`` is
a third frame kind beside `when` and `loop`: the dispatch frame holds arms, an
arm frame holds its clauses, and `endarm`/`enddispatch` pop the way
`endwhen`/`endloop` do. A reader writes it for `match … { pat => … }`, where an
arm body is a block of clauses or one statement clause; a bare-value arm is the
arm's value, not a statement, and declines. Rust emits `match` with a block per
arm; TypeScript emits `switch` only for literal patterns and refuses any other
pattern by name; Python refuses a sequence. Measured: explanations 1150 → 1136,
exact 1496 → 1504, wrong 0.

**A scope is a frame.** The projection keeps a stack, not a single branch:
`when … otherwise … endwhen` pushes, fills, and pops a frame; `loop … endloop`
does the same with the loop header. The body the next clause belongs to is the
innermost frame's, so a branch inside a branch, a loop in a branch, and a
branch in a loop are one law with three spellings. The clause projector
(`block_effects`) runs the same grammar at every depth, so a bracketed body is
clauses all the way down. An unclosed frame is a named refusal, never a
shorter program. Measured: explanations 1316 → 1150, exact 1423 → 1496,
wrong 0.

**A block carries a return, and a loop may have no header.** A `returns `v``
clause inside a loop or branch is a return statement, not the block's value:
only the top-level clause sequence has a tail, which the projection decides by
scope. `returns nothing` is the unit return, and a guard scopes whatever clause
follows it — a statement, a binding, a rebinding, or an append. ``loop [ … ]``
is the eternal loop: no pattern, no iterator, and each emitter writes its own
spelling (`loop {`, `for (;;) {`, `while True:`). A body that is one eternal
loop has no tail. Measured: explanations 1349 → 1316, exact 1407 → 1423,
wrong 0; snake 13/16 → 15/16.

**Assignment is a rebinding, and a sentence is preferred only if it
projects.** ``sets `x` to `v`` is the state relation `set`: `x = v` in Rust,
TypeScript, and Python, and a field or index chain is a place (`game.score`,
`xs[i]`) while a call is not. A compound assignment is form, not a magnitude:
in TypeScript `x += v` is ``writes `v` to `x` `` (the append-text relation)
and reproduces `+=`, while a Rust place keeps the shared `sets` form; a field
or index is a place, so `obj.field += v` is admitted. Any other
compound operator (`|=`, `-=`, …) is restated whole, because the shared `set`
clause cannot carry its operator and `x = x op v` is not the source's form. A
loop whose body is only an accumulator stays a fold, and the fold law keeps it;
a computed element (`for each row in rows, adds Number(row[i]) to sum`) is the
same loop, emitted as a loop rather than a map/reduce chain that hides it.
When the older shape laws write a sentence that does not project, the
composer's projecting clause sequence replaces it; a sentence that projects is
never displaced. A final `if`/`else` is the function's value, not a statement
block, and refuses the block clause. Measured: explanations 1443 → 1349, exact
1357 → 1407, wrong 0.

**A branch body is clauses inside brackets.** ``when `c` [ … ] otherwise
[ … ]`` is a block-bodied conditional: the projection opens a `when` scope,
recurses through the same clause grammar for each arm, and closes it with
`endwhen`; `otherwise` starts the else arm. The composer writes it whenever an
arm holds more than one statement and no value, so `if`/`else` at any depth — a
loop body, a branch, a top-level sequence — is one law.
A flat `when `c`, then `v`` keeps the single-statement form.
Measured: explanations 1516 → 1443, exact 1357, wrong 0.

The block brace is the first `{` at the top level of the condition: a closure
inside a call (`lines().any(|line| { … })`) sits at depth one and is not the
block. A reader that takes the first `{` cuts the condition and emits an
unbalanced body; the round trip caught exactly that.

**A loop body is clauses inside brackets.** ``for each `p` in `iter` [ … ]``
is the block form of a loop: the projection recurses through the same clause
grammar and closes it with `endloop`, so a flat effect list still knows the
loop's extent; the composer writes it whenever the body is more than one
statement or a statement that is not a plain append. A guarded clause may put
its guard after the append (`appends v to t when c`), one clause with two
effects. Measured: explanations 1611 → 1571, exact 1292 → 1301, wrong 0.

**The reader composes a sequence, and the specific laws keep their
sentences.** A body the shape laws refuse falls to
`reader_seq::explain_sequence`: one clause per top-level statement —
``binds `x` to `v`; then `s`; when `c`, then `return v`; for each `p` in `i`,
appends `v` to `t`; returns `y` ``. The composer runs *after* the specific laws,
so an existing sentence is never displaced; it declines a shape outside its
clause set (a nested block, a `const`/`static` item, a control-valued binding,
a block value), and the older refusal stands. Measured: explanations 1920 →
1611, round trip exact 1282, wrong 0.

**A chain is a whole-body form.** A law that parses `… returns …` must not
swallow a preceding clause: in ``binds `x` to `v`; returns `y` `` the binding
is not part of the chain, and a chain law that takes the tail alone loses the
binding silently while the emitted body still compiles. The sequence law
composes the clauses and the chain is its tail (`sequence`, `reader_seq`), so
the binding keeps its effect and the return keeps its own provenance. A chain
law claims a sentence only when nothing precedes the chain, or when the composer
has already read what precedes it; a leading clause the sequence law cannot read
refuses the whole sentence rather than being dropped.

**A terminated call with a block argument is a step.** In a clause run,
`drop(unsafe { own });` is a statement: phrased `returns`, the writer emits
`return drop(…)` and the control flow changes. The clause law reads the run's
terminated segments as steps; a macro invocation (`println!("{}")`) keeps its own
law and its own phrasing.

**A rewrite proves it does not erase a step.** The optimizer may inline an alias
(`let w = width;`), a literal (`let n = 1;`, `let bytes = [0; 4];`) or a default
constructor; it may not erase a binding whose value is a computation (a call, a
`?`), because the source named that step and collapsing it changes what a reader
can see. A rewrite that would erase one is refused with the binding's name. The
obligation is the shared law's; the laws keep their own heuristic. A binding
whose name survives as a field label (`{ n: count(xs) }`) or as any other
reference is not erased — the sole-field inline keeps the step's position. The
binding *spelling* is the adapter's (`let`/`const`/`var`, or Python's bare
`name = value`); the obligation is one function.

**A substitution does not lengthen a line past the formatter's width.** A
one-read substitution is a legal step-preserving inline, but a splice that
pushes the result over 100 characters buys a removed line with a line no one
would keep. The law refuses it and names the binding: `offset` keeps its name in
`text[..offset]`, while `days` still folds into
`civil_from_days(ts.div_euclid(86_400))`. The width is the formatter's default,
one constant shared by the erased-binding and call-argument laws.

**A mutation inside a block is a statement of that block.** A whole body that
is one mutation is the state law's; the same clause inside a loop, a guard, or a
scope is a step of that block, with the same relation (`appends`, `drop_last`,
`sets`). Declining it there means a loop whose only body is a `pop` cannot be
read at all.

**A multi-line span keeps its lines.** A triple-quoted docstring is one value,
not one statement per physical line: the reader carries it as a single quoted
step whose text holds its newlines, and a writer re-indents every line by the
statement's own pad. A reader that joins the span with spaces rewrites a string
the source wrote, and a blank line inside the span is the string's own paragraph
break — content, not layout. Nothing else in a body carries a blank line, so
preserving one never adds a step. A span's lines are also not the body's own:
the block ends at the first *statement* line at the head's indent, and a
header-looking line inside the span (`def example():` in a docstring) is the
string's text, not a function of the module — the measured failure counted 39
phantom functions across eight packages.

**A self-rewrite is admitted by proof, not by score.** The admissible set is the
laws' span diffs that keep every named computation, keep every comment, are
named by a covering test, and re-read exact. The test is evidence about
behaviour, the re-read about form; no scalar is a proof of better, and a
rewrite with no measured win is a named refusal.

**A name is a token, not a substring.** The proof obligation asks whether the
rewrite still *uses* a binding, so it matches an identifier token: `owner_lower
=` never keeps `lower` alive, and a name inside a quoted span is data, not a
use. A substring match let a rewrite erase `let lower = text.to_lowercase();`
while the text merely contained `owner_lower =`, which the covering test did
not catch.

**`<` is never a value start.** A `/` after `<` is not a regex literal: in
JSX, `</div>` closes a tag, and a lexer that reads it as a regex swallows the
rest of the value. A line ending in `<` opens a type argument and a line
starting with `>` closes one, so both continue the statement. `>` stays a
value start for the one case that needs it (`=> /re/`).

**A fenced value is data to every clause test.** A `[` inside a code span is
not a block delimiter, and a ` is ` inside one is not a pattern cue: a
predicate that quotes `x is not None`, or a value that holds `[0; 4]`, must
not be split by the grammar. Every structural test runs outside the fences;
only a test that reads the value itself may look inside one.

**A statement is a statement by its head.** `raise E(x)`, `assert c`, `yield from`,
`del d`, `throw e`, `break` are statement heads, not values: the sentence carries
the source's keyword in a span and the writer emits it. An adapter whose own
reader can never produce the head is where the refusal belongs - the shared
statement law does not keep a per-language list.

**A loop's completion arm is the loop's.** `for each x in R [ … ] else [ … ]`
states the block that runs when the loop ended without a `break`. The arm is the
loop's own clause, parsed after the loop's closing bracket, never a sibling
`otherwise`: a sibling has no owner, so it attaches to whatever `when` is open
(the measured failure: `an `endwhen` needs a `when``). `else` is the grammar's
word, as in `try … else …`; an adapter with no such arm refuses it by name. A
`while` states the same arm (`while c [ … ] else [ … ]`): one law, two loop
headers. A reader states the arm on the loop it closes at any depth: a `for …
else` inside another loop's body is not a sibling conditional (the measured
failure: a loop body's `otherwise` orphaned the enclosing `when`).

**A quoted value is code by provenance.** The prose/code marker on an operand
(`and`, `or`, `is` need a code marker on one side) tells an *unquoted* phrase
from an expression. It cannot tell `cls or model` from `a binding and tail`,
which is a provenance question, not a shape question: the sentence says which
by quoting. A value written as a quoted span is code, carried into the IR
(`Expr::Code`); the block asks it only the structural scan (balanced brackets, no
top-level `;`), never the marker. The quote is display and provenance at once;
the writer emits the inner text verbatim. An unquoted phrase keeps the marker
rule, so prose never becomes a value by being fenced only halfway.

**A recovery may catch more than one type.** `try [attempt] except `E1` [B1]
except `E2` [B2] ...` states one handler per caught type, in source order; each is
a (type, block) pair, and the list is the recovery's own, not a second recovery.
A try with no handler needs a `finally`, and a success arm needs at least one
handler to say what "raised nothing" means.

**A recovery has a success arm.** `try [attempt] except `E` [fallback] else
[success] finally [closing]` states all four positions, because "the attempt
raised nothing" is a branch every language has: Python spells it `else:`, a
writer without the keyword spells a flag and refuses by name when it cannot.
The success arm requires a caught type — without one, "raised nothing" has no
meaning.

**A nested body is compared at its own base.** Prose is context-free: a method
inside a class is read and written at column 0, so the source text it is
compared against is dedented by the head line's own indentation, and nothing
deeper is touched (a string's inner indentation is its content). Without this,
every nested body is unverifiable while the *emitted* code is correct.

**An `elif` is an else arm.** `if A … elif B …` states that `B` is the else of
`A`, not a second `if`: writing it as a sibling `if` runs it after `A` took its
branch, which changes the program. A run of `elif`s nests, one `otherwise`
inside the previous, at any depth, and the writer spells `elif` at that depth.

**A destructuring target is a product of places.** `(a, b)`, `[a, b]`, a
trailing comma, nesting, and an element that is a field or an index
(`self.a, self.b`) are one relation: the target names each place the value
fills. Python writes all of them; a pattern grammar that spells names only
(`let (a, b)`, `const [a, b]`) refuses a product of places by name rather than
invent a spelling. A lone place (`self.a`) is a store, not a product.

**A guard with an else arm is a branch.** `if C: append(x)` is one conditional
mutation and reads as a postfix condition; `if C: append(x)` *followed by an
`else`* selects between two steps, so it states the branch form. The postfix form
has no `otherwise`, and a reader that emits one hands the projector a closer
without an opener.

**A body may share the header line.** `def f(): return 1` and
`def f(): ...` are one body of one statement, not a function without a body: the
reader takes the rest of the header line as the body. A writer may reflow it, and
the check reports the layout difference rather than refusing the read.

**The expression form belongs to the body.** `returns A when C; otherwise B` is
a value chain: it is sound only when the chain *is* the function's value. As the
first clause of a nested block it was never an expression — Python has no
expression blocks — so a nested block states each branch as a statement
(`when C [returns A]; returns B`). A reader that applies the value form inside a
block hands the writer a construct the source never wrote.

**TypeScript and TSX are one language.** The plain grammar rejects JSX; the TSX
grammar rejects the `<T>expr` assertion a `.ts` file may use. Reading tries the
plain grammar, then TSX, then JavaScript, because a file only the TSX grammar
accepts is JSX — no extension decides the language, the source does. And a file
that *declares* a function (`function f`, or `const f = … =>`) but yields no name
refuses; a silent zero is not a pass, while a file with no declaration (`index.ts`,
a `.d.ts`) passes as the empty read it is.

**A scope may bind nothing.** `with `resource` [ … ]` states a manager whose
lifetime the block owns without naming its value; `with `resource` as `name``
states the same scope with a binding. The relation is one (resource, binder);
the binder is empty when the source named none. A trailing comma refuses, because
it names a manager the source did not finish stating.

**A caught type is a span, not a name.** `except (A, B):` is one relation: the
handler's type is a code span the adapter emits verbatim, so a tuple is the same
clause as one name. A bare `except:` is still refused, because the type it
catches is not stated.

**A dispatch is one scrutinee and a list of arms.** `match `S` [case `P` [ … ]; …]`
states a dispatch; the pattern is a code span, so a guard (`P if c`), a wildcard
(`_`) and a class pattern are the same relation. Each arm is a block in the
clause grammar's own form, so an arm that holds a loop or a scope nests the same
way. The IR is one `Match` statement, and a writer that cannot spell a dispatch
refuses it by name rather than flattening it into a chain of guards: a `match`
selects one arm, and a chain of `if`s does not.

**A conditional loop is a statement.** `while c [ … ]` is the shared grammar's
form; every adapter spells its own `while`/`for` header and the body's clauses.
A loop with no iterable (`while queue:`) is not an unknown control shape, and a
sequence that is one loop is a body.

**A signature may span lines.** In Python the body starts after the colon that
closes the header at bracket depth zero, not after the `def` line: a multi-line
signature (`def f(\n    x: T,\n) -> R:`) is one header. A reader that ends the
header at the first newline cuts the parameter list and refuses a body it could
read. A leading docstring is the source's first statement; it is refused by name
rather than dropped or flattened, because neither spelling re-emits it.

**An entry point is a spelling; the law is one line.** The dead-code candidate
set is the adapter aggregator's (`rheo-code`, which depends on the language adapters and `rheo-effect`), and each adapter owns what "called from
outside the file" looks like in its language: `pub` and a non-inert attribute in
Rust, `export` in TypeScript, `test_` in Python. A table of those spellings
inside the router is the leak the ratchet closes.

**An entry point is not a candidate.** `audit --dead-code` reports a body no
name calls; a function the test harness or a consumer calls from outside the file
is not one. The spellings are the adapter's: `pub`/`pub(crate)` and any
non-inert attribute in Rust (a proc-macro test such as `#[apply(...)]` calls the
function), `export` in TypeScript, `test_` in Python. Only the inert attributes
(`inline`, `cold`, `must_use`, `allow`, `cfg`, `doc`, …) leave a function called
by name.

**A cfg-gated body is a target boundary, not a dead body.** A private function
under `#[cfg(...)]` is compiled on another target; the current target's LSP
cannot see its references, so `audit --dead-code` reports it as `Unknown`
(platform-specific) and never as a candidate. `#[cfg(test)]` is the test
boundary (`entry_point`), not a platform gate.

**A copy is stated, not derived.** `.copied()`/`.cloned()` appear only where the
sentence says so, or where the element is used *by value* and the return needs
ownership. A map whose value reads a field or calls a method on the binder
(`|v| v.id`) borrows the element: the chain the source wrote is the chain, and
inserting a copy changes it.

**A trailing comma before `}` is punctuation.** In Rust, `None => g()` and
`None => g(),` are the same arm, so the comparison form drops a comma that sits
immediately before a closing brace (a `;` inside `';'` stays data). `check`
counts such a body exact; the writer keeps its own spelling.

**Layout is not a body.** A minified source writes `function f(a){` where the
writer writes `function f(a) {`; the tokens are the same, so the body is the
same body and `check` counts it `layout_only`, not `not exact`. The token
comparison (`squeeze`) is weaker than the normalised one, so it is asked first
among the fallbacks: a body that differs only in layout is still the body the
source wrote. `abort-controller`'s 31-function UMD bundle is the falsifier.

**The comparison form belongs to the adapter.** `check` compares a body to
the writer's body through the adapter's own normalisation, so the source's
spellings that the writer must choose are not differences: a `var` and a `let`
declare the same thing, and a statement's terminator is punctuation where it
is not data (`'.EXE;.CMD'`). The adapter's scanner, not the shared mask, decides
what is a literal: a regex (`/\./`) is a literal the shared mask takes for an
unterminated string, and every later `;` would then read as data. A body that
differs only in such a spelling is `canonical`, never `not exact`.

**A fence is a run of backticks.** A quoted span that itself contains a
backtick (`format!("`{}`", x)`) is written `` ``…`` ``; the reader treats a run
of backticks as one delimiter, so normalization cannot open and close on the
same pair, and every frame trims the run rather than one character. The
emitter's sentence gate follows: a backtick *outside a string* is a leaked
sentence, a backtick inside a string is data. Removing the blanket "a body with
a backtick cannot be quoted" opened those bodies to reading; the remaining
refusals moved to the shapes they also lacked. Measured: exact 1235 → 1251,
wrong 0.

**A sequence is a block.** A body that is a run of clauses — ``binds `x` to
`v`; then `statement`; returns `y` `` — projects clause by clause to `bind`,
`stmt`, `state`, `guard`, `loop`, and `return`; a loop's body is delimited by an
explicit `endloop`, so a flat effect list still knows the loop's extent. The
same `Block` statements are emitted by Rust (`value;`, `let`, `if`, `for`) and
TypeScript (`const`, `if (c)`, `for (const x of xs)`); a restated statement
keeps its span. Measured: the workspace round trip is exact on 1184 bodies
(from 1056), with the guarded-push loop block now emitting on both sides.

**A sequence is not one expression.****A value the laws do not name is quoted, not guessed.** A body that is one
code-shaped expression (`x < 0 || …`, an object literal, a spread, a call the
value laws do not model) explains as ``returns `<span>` ``. The span keeps its
provenance; the quote law is the *last* projection frame, so arithmetic,
reductions, filters, chains, and state still claim their own sentences. A
quoted body needs the declared signature to be emitted, refuses a flattened
line continuation (`\` before whitespace, which is not valid code), and the
TypeScript adapter emits `return <span>;` while Rust emits it as the tail.
Measured: workspace round trip exact 83 → 404, wrong 0.

**A non-game module is the same law.** A metrics module —
`percent` (`Math.round((part / whole) * 100)`), `clamp` (a guard chain),
`isBlank` (`text.trim().length === 0`), `average` (a reduction) — was generated
from four sentences in one `fill` prompt, with the file's own headers and its
`node --test` suite green (4/4). Nothing in the path knows it is not a game:
the quoted-value and chain laws carry it.

**A file can be filled from sentences.** `rheo ask "fill <path> with <name>:
<sentence> | <name>: <sentence> | …"` builds each named function: an existing
one keeps its declared header, a missing one is built from the request and
appended. All rewrites are spliced, one `node --test` runs, a numbered backup
is kept, and a failure (or a clause that refuses) writes nothing. Measured: a
TypeScript snake's `wrap`, `advance`, and `scoreFor` generated from three
sentences in one prompt, suite 3/3.

**`write` is one verb over adapters.** `rheo ask "write <path>:<name> from
"<sentence>""` chooses the adapter by the file's extension: Rust splices
`synth_with` and runs `cargo test`; TypeScript splices `code_ts::synthesize_spec`
and runs the package's `node --test`. Both keep a numbered backup and revert on
a *new* failing test, and both accept a missing sentence as the function's own
explanation. Measured on `tmpagent/ts-loops`: the reader's `skipSpaces`
sentence writes the loop, the package suite passes 3/3, and `check` stays 3/3
exact; a body that fails the package test restores the file.

**A natural phrase is a declared translation, not a guess.**
`code_phrase::translate` maps surface text to a clause only through closed
tables: terms (`even`, `odd`), properties (`length`, `name`, `first word`,
`last word`), count classes (`words`, `lines`, `digits`, `letters`, `spaces`), call
templates (`repeats {text} {times} times` → `{text}.repeat({times})`), literal
alternatives (`returns whether `raw` is `"yes"` or `"on"``), predicates
(`returns whether `text` starts with `prefix`` → `text.starts_with(prefix)`),
loop phrases (`skips the leading spaces in `text`` → the structural `while`
clause), and phrase shapes. A template matches word by word; a placeholder
captures one name, and a literal word must be equal. An alternative must be a
literal — a quoted string, a number, or a settled constant; a bare word
(`empty`) is a predicate, not a literal. The phrase is the interface and the
method is the adapter's: `is empty` is `is_empty()` in Rust and
`length === 0` in TypeScript, `starts with` is `starts_with`/`startsWith`. A
phrase with no spelling in the target language refuses by name rather than
emitting the other language's call. An unmapped phrase or property refuses by
name; `write` then falls back to the sentence as written, so a sentence already
in the clause grammar is never blocked by the translator. A held-out set of
sentences, written before the lexicon grew, measures the mapping rate; the
current set, the mapped and refused counts, and every new row belong to
`tasks.md`, not here.

**A whole file refactors in one test run.** `rheo ask "optimize <file.ts>"`
explains every function, re-emits each from its sentence with its own header,
splices all the rewrites, and runs `node --test` once; a failure restores the
whole file. The per-function `update` gate is the whole suite, so a file whose
siblings are still stubs cannot be filled one function at a time — the batch
pass is the workflow that works.

**A refactor is the explanation, emitted.** `rheo update <file.ts> "refactor
function <name>"` explains the function from the file, projects the sentence,
and re-emits it with the file's own header (`code_ts::synthesize_spec`), so the
signature and annotations survive. The package's `node --test` is the oracle, a
numbered backup is kept, and a failure restores the file; a function no test
names refuses. Measured: a for-of accumulator refactors to
`values.reduce((a, b) => a + b, 0)`, a loop continuation re-emits its loop, and
a guard chain re-emits its arms, with the suite green.

**A dead write and a merged visit are one algebra.** A write is dead when no
statement between it and the next write of the same place reads that place;
two visits merge under the same test. The dependency test is declared, not
guessed: a line that names the place blocks the rewrite, and so does any
control flow between the writes, because the read test is only total over a
straight-line run. The dropped value must itself carry no effect — a literal or
a name — so dropping `let x = f();` is refused: the call is an effect the law
cannot see. The prose plan and the optimizer consume the one test; neither owns
it.

**Every binding before the tail is one law.** A sentence may bind several
names before its return (``binds `lower` to …; binds `cue` to … and returns
…``); the projection records each binding, and a value never spans another
` binds ` clause. A control value (``binds `m` to `a` when `c`; otherwise `b``)
keeps its own sentence and refuses the plain-binding law. Measured: workspace
round trip exact 83 (up from 63), wrong 0.

**Composition is a law, and it must carry its declarations.** A body of the
form `let x = v; …; tail` is one `Restate` body: the binding values are the
explanation's quoted spans, and the law composes them with the tail. The
declaration is data: `let mut chars` and `let words: Vec<&str>` are quoted
whole, so the projection either reproduces the declaration or refuses it — a
lost `mut` or type is a compiler error, not a note. A value that is not
code-shaped (`the value of the flag`) refuses by name. A spec the shared IR
owns speaks through it: when the body mechanism refuses, that refusal is
returned, not papered over by the next law. Measured on the workspace round
trip: exact 61 (was 15), idempotent 55, wrong 0, one inconclusive (a body that
names a sibling type).

**The statement bodies are emitted by every adapter.** A guard chain and a
state mutation are statements, not expressions: Rust writes if/else-if and
`insert`/`push`/`pop`/`remove`, TypeScript writes `if`/`return`, `unshift`,
`push`, `pop`, `shift`, and Python writes the same with `insert`, `append`,
`pop`, `pop(0)`. The signature a request does not declare is inferred from the
cases; a state value is typed as its adapter's integer or list, and a guard as
a boolean. Oracles: TypeScript 10/10 and Python 10/10, including a guarded
mutation and a two-arm chain.

**A guard chain is one law, both ways.** A chain with no declared signature
infers one from its own names (parameters) and outcomes (`bool` when every
outcome is a boolean literal, `i64` otherwise), and derives its test from the
evaluator: each arm's satisfying sample, the first arm's miss, and the outcome
the chain returns at each.

**A guard chain is one law, both ways.** ``returns `a` when `c`; returns `b`
when `d`; otherwise `e`` projects to `arm` effects in sentence order and one
`otherwise`, never to the first arm alone; the Rust emitter writes the
if/else-if/else chain and accepts any integer width (`i32` included), requiring
every name in the conditions and outcomes to be a declared parameter. A clause
cue after a returned expression therefore makes the single-return law decline,
which is the soundness fix this law earned.

**A maze family is walls, pellets, and an adversary.** The third family binds
a blocking motion (`maze_step`), a collectible field (`scatter_pellets`), a
contact removal (`pellet_collect`), an autonomous mover (`chase_step`), and its
own render and loop. The level is a declared maze template; the ghosts are a
greedy step toward the player. The plan selects it because an `adversary`
component is present. A maze game is an instance of those effects, not a branch
on its name.

**A second family is a component set, not a code path.** The falling-block
family adds `gravity`, `piece spawn`, and `line clear`; the assembler selects it
because the plan carries a `clear` component, and refuses any family whose
components are not realized. The render, loop, and state of a family are
templates with the family's roles, so a new game is new rows and new templates,
never a branch in the laws.

**Assembly is composition, not generation.** `assemble::assemble` turns a plan
into a program: the value parts come from the laws (`project_prose` +
`synth_with`), the effect parts from declared templates bound by role, and the
result is written as a crate. A component the assembler cannot discharge, or a
family it does not build (a collision, say), refuses by name and writes nothing.
The first family is *grid-body*: a board, a one-cell motion with a declared
edge law, a spawn kept off the body, growth, a key map, a score, a render, and a
tick loop. Snake is an instance; another game needs new components and
templates, not a new path.
Measured: `build a 30x15 snake …, wasd controls into <dir>` produces a crate
whose own tests pass and whose demo renders frames; three parts are the laws'
output and seven are templates.

**A motion is a law with an edge parameter, and it needs a mover.** The plan
declares the edge law the sentence names: `wrap` (the head re-enters the far
side) or `clamp` (a move into a wall stops at it). The assembler binds the edge
function's *name* and the contract test's edge *expectation* from the plan, so
the test asks the law the program implements. The component is declared only
when the sentence names something that moves; a grid that places marks has no
motion, and a plan that says otherwise carries a false component. A sentence
that names an **obstacle** declares a missing obstacle law and refuses:
clamping walks through walls, so an edge is not an obstacle, and a wall-less
grid is not the maze that was asked for.

**The effect vocabulary is declared data.** A terminal write, a tick sleep,
and a key read are not derivable from the value laws, so they are `Template`
rows in one registry: a name, the effect kind (`read`/`write`/`sleep`/`turn`),
the holes it leaves, and its source. `instantiate` binds every hole and refuses
a missing, extra, or structured binding by name; a name absent from the
registry refuses with the declared names. A plan claims a `template` only when
the registry declares it, so a `missing` component names the next row to write.
The rule holds: a template is engine vocabulary, reviewed and tested, not a
hand-written game file.

**A state mutation is an effect, not a quoted call.** `xs.insert(0, v)`,
`xs.push(v)`, `xs.pop()`, and `xs.remove(0)` read as one of four element
clauses: `inserts v at the front of xs`, `appends v to xs`, `drops the last xs
element`, `drops the first xs element` (TypeScript's `unshift`/`shift` and
Python's `append`/`pop(0)` are the same four). A plain `if c { xs.pop(); }`
with no else is a **guarded effect**, not a missing else. `project_prose` maps
the sentence to `state` effects, preceded by a `guard` effect when the mutation
is scoped, so a stateful procedure has a machine-readable contract. The Rust
emitter writes the four calls (`insert(0, v)`, `push(v)`, `pop()`, `remove(0)`)
and wraps a guarded one in `if`; the declared signature is reused verbatim and
must return nothing. TypeScript and Python refuse a state body by name until
their emitters exist. Measured: the snake's `advance` explains and re-emits
exactly its own body, so `optimize` reports it canonical.

**A compound place update is its own clause.** `t += v`, `t -= v`, `t *= v`,
and `t /= v` on a place read as `adds v to t`, `subtracts v from t`,
`multiplies t by v`, and `divides t by v`; a plain `t = t + v` stays `sets t to
t + v`. The verb is the relation, so the writer re-emits the operator the
source chose instead of normalising one spelling into the other. A bare local
keeps its restated statement, and an operator outside the four (`%=`, `^=`,
`|=`, shifts) is restated whole: the clause grammar does not name it, so it is
never guessed into an arithmetic meaning.

**The same `Spec` emits TypeScript.** `code_ts::synthesize` parses the request
with `project_request`/`project_prose` — the Rust mechanism law — and emits the
TypeScript realization: `values.reduce((a, b) => a + b, 0)`, `a * b, 1`,
`.filter((x) => x > 0)`, `.map((x) => x * 2)`, or `a + b`. A mechanism the
adapter does not emit refuses by name. `rheo update <file.ts> "update function
X in <file> to <mechanism>"` splices the function, keeps a numbered backup,
runs `node --test` in the nearest package, and reverts that step on failure.
A rewrite is refused unless a test names the function (`*.test.ts` for
TypeScript; the `#[cfg(test)]` regions and `tests/` files for Rust), so a
refactor cannot pass vacuously. Measured: a `node:test` oracle over seven
requests (sum, product, filter, map, arithmetic, filter+map, filter+map+reduce)
passes **7/7**; a deliberately wrong rewrite (sum for product) fails the
user's test and restores the file.

**Python is the third adapter, and the synthesis body is shared.**
`code_py` reads a `def` body — a `for` accumulator, a list comprehension as
filter/map/filter+map, an early return, `sum(...)` — with the same sentences.
The mechanism is selected once, by `synth_body::from_spec` (reduce, transform,
compute), and `signature` derives the parameter and return types; Rust,
TypeScript, and Python are **emitters** for that body, not three synthesizers.
`rheo update <file.py> "…"` requires a `test_*.py`/`*_test.py` that names the
function, runs `python3 -m unittest discover`, and reverts that step on
failure. Measured on `tmpagent/py`: 5 of 6 functions explain (`sum_of`,
`positives`, `doubled`, `kept`, `sign`; `count_lines` refuses by name); the
Python `unittest` synthesis oracle is **7/7**; a wrong rewrite (product for
sum) fails the test and restores the file. Rust's synthesizer keeps its
dispatch/string-predicate shapes and derived tests; the four slice and compute
mechanisms are the shared body: `synth_rust_body` is the Rust emitter, and the
older per-shape branches are unreachable for those mechanisms (deletion is
pending).

**`rheo ask "audit <path>"` is the inventory** (also `"review <path>"` or
`"code review <path>"`). For every function in a Rust, TypeScript, or Python
file it prints the explainer's verdict and its named reason. Measured: VS Code's `syntaxHighlighter.ts` — 6 functions, **3
explained**, 3 refused; the registry `itoa` crate — 10 functions, **4
explained**, 6 refused (macro-generated APIs are not literal `fn` items). This
turns a narrow engine into usable guidance: a user sees what it can read in
their file, not one refusal at a time. A **directory** is audited file by file
with a total; on this repository's `crates/rheo-read/src` that is **858
functions, 381 explained, 477 refused**. Test functions are counted (the
inventory is syntactic); a library-only view is the next refinement.

**Real code is not the fixture.** On `tmpagent/real-rust` (the `itoa` crate
from the registry, 11 tests passing) the explainer is **8 exact / 8 refused,
0 wrong**; `explain` on VS Code's own `syntaxHighlighter.ts` refuses all six
functions by name, but **3 of 6 now explain**. A **double-backtick fence**
quotes a span containing a backtick (a template literal), so the sentence no
longer splits. Three laws carry the real shapes: a **conditional expression**
(`c ? a : b`) is the same sentence as the `if`/`else` guard; a **binding with
guarded actions** (`if (c) { out.push(v); } … return …`) composes its clauses;
and a **map then a join** renders each item and joins the results. The
remaining three refuse by shape: an index `for (let i = 0; …)` with nested
control, an object-literal return, and an array-spread expression. The
surface, not the delimiter, is the real-TS limit.

On the workspace's own
functions (which did not author the projection): **2,111 exact, 0 wrong**, 2,829
other bodies refused by shape. The corpus is the workspace itself, so the count
moves as the workspace grows; it is a scan, not a fixed set. The seed is narrow by design; a wrong
explanation would be worse than a refusal.

**Return-conditional round trip (measured seed).** The value form that
`code_prose` emits — `` `sign` returns `-1` when `x < 0`; otherwise `1` `` — is
now also a spec: a guard plus two `return` effects. `synth` emits
`if x < 0 { -1 } else { 1 }` with a test whose inputs respect the operator
direction, and `render_prose` inverts it. The branch values decide the return
type (`i64` or `bool`); a string value refuses until a raw-text parser keeps its
case, and a mixed pair refuses. A **binding and tail** (``binds `x` to `E` and
returns `F` ``) is a **restatement**: it copies the expressions and proves
nothing. The compiler gate showed it can even be wrong — a lost `mut` makes the
body fail to compile — so it refuses rather than synthesizes. Only a
**derivation** (guard, return, fold, reduction, filter, map) synthesizes. A body
the synthesizer copies is never exact. A
**fold** (``binds s to 0; for each x in xs, adds x to s; returns s``) is
recomposed as `xs.iter().copied().sum()` for an integer slice, so it is derived,
not copied. An **update request** (`update function total in src/lib.rs to return the
product of xs`) binds the prose's parameter to the function's declared first
parameter (`values`), synthesizes the body under the declared signature, and
returns the old function's byte range so the caller can splice it. The engine
does no file I/O; the original test is the oracle; an absent function or an
undeclared algorithm refuses by name. `synth_with` uses the supplied signature
for name, parameter, and return type in every code shape, so a splice cannot
change the function's identity. A derived synthesis also emits **its own test**
with expected values from the evaluator. **Refactor** splices the function and
runs the original test; **change** splices the function and the new test, runs
`cargo test`, requires the new test to pass, and reports the old test as
**superseded** rather than deleting it. A new-test or compile failure is a
wrong. A **compiler oracle** gate assembles the derived
bodies and an update splice into a real crate and runs `cargo test`; a compile
or test failure is a wrong. A **held-out prose→code corpus** of thirteen new
requests (names, thresholds, operators not used to author the mechanisms)
reaches 13/13 exact with 0 wrong; the mechanism boundary, not the compiler, is
the limit. A **binary arithmetic** mechanism (`returns a + b`) synthesizes a
two-`i64` body; with a declared signature the two slots bind **positionally**.
The law admits two distinct slots and one arithmetic operator; a literal
operand, a repeated slot, or a one-parameter signature refuses, because
without a declared signature English function words cannot be told from
parameter names. That boundary is stated, not fitted. The service answers an update request with the
**proposal** (function, derived test, byte range) for a file under its root and
does not write. The client step is built: `rheo update <file> "<prompt>"` backs
up the file (numbered `*.rheo-backup`, `.1`, … so an earlier undo point is
never overwritten), splices without adding a blank line, runs `cargo test`,
and restores that step's backup on failure; a change requires the derived test
to pass and the named old test to fail. A prompt with no declared cue refuses
with the mechanism list, not a bare "refused". The
CLI answers every **reader-owned shape** — consistency, copula, polar verb,
comparison, and definition — **in-process** from the reader, not through the
discovery subprocess; the same text gives the same verdict and citation as
`.txt` or `.md`. The support profile is applied; a non-consistency refusal
**yields** to the profile plan; `--json` keeps the discovery shape.

**Code→prose through `ask`.** `rheo ask <file.rs> "explain <name>"` is the
client's code-to-prose route, not a compaction. It uses the **one** body
explainer (`code_prose::explain_function`): a body is read by syntax into
bindings, guards, `match` arms, loops, sequences, and a single expression —
two slots under one arithmetic operator, or a slice reduction (`sum`,
`product`, `max`, `min`, `count`). The function name is a label; no name
pattern decides the mechanism. A body outside those shapes refuses with the
explainer's reason. The measurement is the workspace's own functions, with
every backticked part required to occur in the body (or in its code with
comments removed): **2,111 exact, 2,829 refused, 0 wrong**. A single-expression body is quoted, but a proposition does
not cross as a value: a top-level `;`, a control keyword, `||`/`&&`, or a
comparison refuses. The broad form of this law (any expression, including a
disjunction) was measured at +669 exact and **one wrong** round-trip body, so
the proposition boundary is not optional. The boundary is stated: arbitrary algorithms, nested
closures, and trait-method dispatch refuse rather than guess. **A quoted expression is data.** `project_prose` lowercases the sentence and
drops its punctuation, but a **backticked span keeps its punctuation**:
`prompt.to_lowercase()` survives as written, while the prose around it is
normalized. Without this law an expression could not cross from code to prose
and back. A synthesized **parameter** must also be a lowercase snake_case name:
a capitalized token (`None`) is a value or a variant, not a slot, and the
synthesis refuses it. An **expression effect** (`eval`: subject the callee, object the arguments)
carries a whole-body call: ``returns `text.replace('_', "-")`.`` projects to
one `eval` effect and re-synthesizes the same call. A synthesized call must
**stand alone** — a method on the function's own parameter with literal
arguments — or it refuses, because an isolated crate cannot resolve a free or
module-relative callee (`self::number`, a closure over an outer name).

**Code consistency.** `rheo ask <file.rs> "is fn X illogical?"` judges the
function's documented contract against its body, both projected onto the same
effect IR: the `///` block through `project_prose`, the body through the one
explainer and then `project_prose`. The function's own name is erased before
comparison (a label, not a mechanism), and a **sum fold** (`for … { sum += x }`
with `returns sum`) normalises to a **sum reduction**, so the loop and
`returns the sum of xs` are one mechanism in two spellings. `compare` returns
`Satisfies`, `Violates(field)`, or a named refusal. A descriptive doc or a
body outside the declared shapes falls back to the **tests as the contract**:
for the named function, every `assert_eq!(f(<literal args>), <literal>)` in the
same file is a value observation; the body is evaluated on those arguments and
compared with the assertion. All evaluable asserts hold -> yes; one disagrees
-> no with the test's own call, the body's value, and the expectation; none
evaluable -> refused with a count. A positive `assert!(f(<literal>))` is the
same observation (`true`); a relation `assert!(f(<literal>) < g(<literal>))`
(or `<=`, `>`, `>=`, `==`, `!=`) and `assert_ne!` are relative observations
over two evaluated values, a method on a call (`f(...).is_empty()`,
`f(...).len()`) is evaluated against the file's functions, and the function
may call a helper in the same file (the file's functions are evaluated as a
closed set). Assertions are read from **code only**: string, raw-string, and
comment contents are blanked first, so a fixture that quotes `assert!` cannot
judge a function. Measured on the workspace: **8 functions satisfied, 0
violations, 183 refused** (calls outside the file, non-literal arguments,
structs). The contract gate is the **leading predicate**: only `returns`,
`keeps`, `maps`, `opens`, `closes`, `starts`, `stops`, `reports`, `turns`,
`binds`, `evicts`, or `runs` begins a contract. This matters because
`project_prose` is permissive with prose: of 1,035 documented workspace
functions, 496 doc comments *parse* as mechanisms but are descriptions
(`One action only: this is the measured baseline`). Trusting them would produce
false verdicts. With the gate, **2 of 1,035** are mechanism-shaped, both
authored fixtures. Ordinary doc prose is not a contract; the checker refuses it
by name.

A **method chain** body (`xs.iter().copied().map(…).collect()`) is explained
verbatim: the chain is quoted and nothing is invented. A boolean expression is
not a chain (`a || b` refuses); the first version accepted one and produced a
wrong spec. This is coverage, not a derivation — the explanation is the body,
and the round trip still refuses a chain because the closed `eval` law carries
a single call. **One expression algebra.** An expression is a `Term`: `Lit` (integer,
boolean, string, char), `Var`, or `App { op, args }` over a closed operator
table (arithmetic, comparison, boolean, and the string methods
`ends_with`/`starts_with`/`contains`/`is_empty`). Arity is fixed, depth is
bounded, and every node carries a byte span; the enclosing `Effect` keeps the
source/line span. A term has Rust and **Go** projections, so a new language is
an emitter, not a parser. Redundant surface parentheses are canonicalised by
precedence; the commutative operators order their operands (literals, then
names, then applications) and fold the `0`/`1` identities, so `b * a` and
`a * b` are one term and a synthesis may differ textually while remaining
equal on every sample. The string predicate is the first mechanism carried as a term. The
law is: a returned string
under `ends_with`/`starts_with`/`contains` (string or char literal) or
`is_empty` on the function's **own** `&str` parameter, combined with `!`, `&&`,
`||`, and parentheses. The surface condition is carried as data; only the
closed vocabulary is accepted, so a closure or a free call refuses. The
synthesis is an early-return chain, the compiler checks the types, and the
funnel evaluates the predicate's own literals plus derived strings, so a
mutant that drops a negation cannot agree vacuously.

A **total literal dispatch** is one implicate form with two explicate Rust
forms: `match x { k1 => v1, …, _ => d }` and the early-return chain
`if x == k1 { return v1; } … d`. `project_prose` reads the observed sentence
(`` `kind_rank` returns `0` when `kind` is `"definition"`; …; otherwise `5`. ``)
into `case` effects and one `default`; `synth_with` emits the chain. The keys
are distinct ground literals of one primitive kind and the default covers the
rest, so the two forms are extensionally equal on the whole parameter domain.
The compiler checks the types. The funnel exercises **every key the spec names
plus one miss**, so a synthesis that drops an arm cannot agree vacuously, and a
mutant with one arm removed must disagree on that key. A quoted literal keeps
its case (`"HTML5"` is not `"html5"`). A dispatch-shaped sentence whose keys or
values are **not** ground literals (`Self::A`, a call) refuses by name; it does
not fall through to the predicate frame, which would read `when` as a subject.

The production round trip counts two closed outcomes: **idempotent** (the
synthesizer, which never sees the original body, reproduces it from the spec)
and **derived** (a different body that evaluates the same on the witness grid).
An equal body is not a copy: the synthesizer has no access to the source.
Current: 8 idempotent, 5 derived, 0 wrong. The derived bodies are
`kind_name`, `total`, `kind_rank`, `copula`, and `claim_term`, lowered from
`match`/early-return shapes; the count is a workspace scan and moves as the
workspace grows. The fold derivation is proven in the authored synthesis
tests.

A **filter, a map, and a reduction** (`keeps the xs when x > 0 and maps each x
to x * 2 and returns the sum of them`) compose three effects in one pass:
`iter().copied().filter(|x| *x > 0).map(|x| x * 2).sum()`. A **filter then a
reduction** (`keeps the xs when x > 0 and returns the sum of them`) and a
**map then a reduction** (`maps each x in xs to x * 2 and returns the sum of
them`) compose two effects in order: one pass,
`iter().copied().filter(|x| *x > 0).sum()` or
`iter().copied().map(|x| x * 2).sum()`, with the anaphor `them` bound to the
set the first effect produces. The composition is declared, not inferred:
A filter predicate may be any code expression: a clause such as
`` keeps the xs when `x % 2 == 0` `` binds the predicate's first identifier as the element and strips the source
adapter's reference dereference. Rust emits `.filter(|&x| x % 2 == 0)`,
TypeScript `.filter((x) => x % 2 == 0)`, and Python renames the predicate onto
its comprehension variable. The predicate is a code span, not prose; an
unfenced condition remains the closed `lt`/`gt` vocabulary. A **filter** (`keeps the xs when x > 0`) is
`iter().copied().filter(|x| *x > 0).collect()`, and a **map**
(`maps each x in xs to x * 2`) is `iter().copied().map(|x| x * 2).collect()`;
both are typed `Vec<i64>` and proved on list samples. A **reduction request**
(`returns the product of xs`, `sum`, `largest`, `smallest`, `count`) is a
declared mechanism; an average is total only when the sentence states its
empty case (`returns the average of xs, or 0 when there are none`), and the
bare average refuses. The average is a real number (`f64`/`number`); the empty
value is the stated literal, never inferred. The product and sum are
`iter().copied().product()`/`sum()`, `max`/`min` add `unwrap_or(0)`, and count
is `iter().count()` returning `usize`. the production corpus does not yet contain that shape, so the fold
is measured on authored cases. The loop
`body → explanation → spec → body` is measured on the early-return shape; a
multi-guard chain refuses (`a return threshold must be a literal`). The
symbolic comparison (`x < 0`) is part of the condition lexicon; `<=`/`>=` have
no declared relation and refuse.

**Spec → prose (measured).** `render_prose` inverts `project_prose` for the
declared effects: a state guard renders `the tests skip when the resources are
absent`, a numeric guard `the pump stops when the pressure is above the limit`,
a transform `the mechanism turns absence into failure` (the agent is not part of
a transform), and a period `every 2 seconds`; a relation without a prose cue
refuses. The round trip `project_prose → render_prose → project_prose` is
`Satisfies` on the dogfood rows and the eight declared pairs, with zero wrong.

**Code → spec (measured).** `project_code_source` parses a synthesized
function back into a `Spec`: the name yields target and state, the body
comparison yields the numeric guard, a negated or bare `bool` body yields the
absent or present state guard, a string body yields the data action, and a
`_period` function yields the period. Comparing that code `Spec` with the prose
body through the same `compare` is the round trip: exact on the declared pairs,
no wrong, no refusal. The judgment therefore runs prose → spec → code and
code → spec → prose in one representation. The round trip caught a real defect
(a dropped period effect) that the forward direction could not.

A held-out set over the declared cues refused one sentence on its first run.
The refusal (`the lamp is off when the switch is closed`) exposed a parser
ambiguity: `is closed` inside the condition was read as the action. The action
search now excludes the `when|if` clause (after the condition's object when
fronted, before it when trailing), and the post-fix run is exact. The set is now
dev-tuned and no longer a clean held-out; a fresh set is required for an
unbiased estimate. Counts are in `tasks.md`.

**Effect evaluator (measured).** A function body compiles to an effect trace:
each binding and the tail value with a source line; values are strings, chars,
lists, integers, and booleans; the supported forms are `let`, `if/else`,
`match`, `while`, indexing, mutation (`+=`, `push`), a tail expression, method
chains over a closed set, closures in `map`/`filter`, `matches!`, and
`format!`. The trace is the proof the answer cites. The corpus harness
evaluates every local test assert with literal arguments: a small coverable
subset is exact with no mismatch, and every other pair is a named refusal. The
covered functions are `kind_name`, `pages_of`, `compact_quote`, `sanitize_name`,
`split_words`, `tokenize`, and `normalize_numbers`. Refusals name their cause: a
method chain on the return, a tuple expectation, a non-literal argument, or a
construct outside the subset. No LLM is involved. Counts are in
`tasks.md`.

The value corpus was then scanned: 160 Rust files, 411 `assert_eq!`
candidates, 90 with a local free-function callee. Shapes: string-transform 38
(20 functions), other 33, arithmetic 12, literal-map 7. Under a strict v0
string-operation list only **16 pairs / 9 functions** are coverable. No shape
reaches the 30-pair gate, so the value prover is **deferred**: the bottleneck
is a contract source, not a prover. `brainstorming/2026-11-27-contract-body-projection.md`
maps the build; the mutation harness and the corpus scan are the measured
stage 0.

**Product boundary (measured, not aspirational).** The contradiction engine is
a **lexical consistency checker** with a semantic veneer, not a general
reasoner. It pairs claims whose subject, predicate, and object survive as the
same strings, WordNet synonyms, or a few declared alternations. Measured:
shared-wording corpus 79/103 (0.767); fresh wording 7/51 held-out (0.137) with
one audited false positive; verb-frame, passive, and coordination attempts
measure null on the dev half. The audited misses are lexical or conceptual
(`put`/`stick`, `fire`/`shoot`, `take`/`mistake`, `a fifth`/`20%`, subject
modifiers), not voice or coordination. A genuine clause parser with WordNet
verb frames, voice inversion, and coordination scoping is a separate semantic
research program; it is not claimed here. The external paired corpus needed to
validate it (both sides independently verbatim) is not available in the local
sources. The sound part is the provenance, the refusals, and the audited
precision; the coverage is the open problem.

The reader is not a second engine. It projects document evidence into facts and
event rows, and the engine or the reader's exact gates decide what is proven.
Unsupported questions refuse; a fluent paragraph is never produced from an
unattested guess.

### Prose operations

Programming lends prose its transformations and its gate. An operation is
admissible only when it changes the text and leaves the claim ledger unchanged;
the ledger is the compiler. The reader extracts declarative claims across
`definition`, `requires`, `depends_on`, `has`, and `rule` (modal obligations/permissions
and present-tense passive rules, with clause-level negation so a negated
secondary clause does not erase a positive main claim). Five operations are
exact in Rust today:

- **Rename (`rheo-read --rename --substitute OLD=NEW`).** A substitution is
  *declared* (`OLD=NEW`), the text is rewritten in memory, and the reader
  re-extracts. The gate applies the same substitution to the original claim,
  event, and admitted-entity atoms and compares. Equality means the edit changed
  the text but not the claims; a difference is refused with the differing atoms
  named. A term that occurs in no claim is reported **vacuous**, because the
  gate then proves nothing.
- **Modality bridge (`rheo-read --modality-check`).**
  Extracts `must`/`should`/`may` sentences from a specification and checks them
  against Rust tests and non-test source (stopping at `#[cfg(test)]`) through a
  declared, inspectable term map; unmapped modals are refused and counted.
- **Policy check (`rheo-read --policy-check`).** Joins
  a declared structural obligation in a document (`AGENTS.md`) with workspace
  manifest facts (`Cargo.toml` member globs cover every crate), citing both
  lines.
- **Arithmetic folding and dimensional type checking.** The numeric grammar
  reduces adjacent same-dimension sums (`5 weeks + 3 days` → `38/7 weeks`)
  and rejects mixed-dimension sums (`5 weeks + 3 dollars`) as a
  `DimensionError` citing the section and sentence span. Separate-verb clauses
  (`takes 5 weeks and costs 3 dollars`) remain distinct.
- **Minimal proof.** `ProofGraph::minimal(root)` deletes one support at a
  time until fixed point, keeping a deletion only when `verify()` passes and
  `root_signature` is unchanged, and `is_irreducible` verifies no further
  deletion is possible. Exposed via `rheo <file.rhl> -p "<q>" --minimal`.
- **Compaction projections (`rheo ask`, `rheo-read --compact`).** One `TargetKind × AskIntent` router dispatches
  compaction and logic-audit prompts without library/prose fallback on code
  targets:
  - *Prose (`crates/rheo-read/src/ops.rs::compact_prose`):* classifies sentences
    into `essential`, `duplicate`, `scaffolding`, and `unparsed` (never
    labelled dead), runs `consistency::check` (abstaining on unresolved
    expletive/pronoun subjects) plus `plugin_lp::prose` dimensional weeding,
    and gates emission on zero diff across claims, events, and numeric
    constraints.
  - *Code (`crates/plugin-lsp/src/compact.rs`):* `compact_workspace` and
    `compact_file` collect compiler-attested dead lints, workspace-wide `pub`
    reachability via LSP (or `unknown` when LSP is unavailable), and
    token-normalized function skeletons / dispatch branches while refusing
    `literals-only` parameterization.
  - *Logic (`crates/rheo-reason/src/simplify.rs`):* `simplify_program` partitions `.rhl` rules
    into `duplicate`, `redundant`, `unwitnessed` (refused for deletion), and
    `load-bearing` by `pointwise_hash` equality; `minimal_for_query` pairs
    `ProofGraph::minimal` with rule/fact filtering to emit an irreducible core.

Measured: on *The Go Programming Language* Ch. 2 (pp. 46–49, 66 gold claims),
`claims.tsv` reaches **P=23/29 (79%), R=35/66 (53%), F1=64%** (up from 0/66),
and `rheo-read --rename --substitute declaration=binding` makes 11
replacements across 29 claims with zero diff and zero vacuous terms.
`primordial -> original` on a real book makes 39 replacements and five claim
atoms touched, zero diff. `O'Reilly Media -> O'Reilly` on a reference book is
vacuous for claims; without a roster the rename merges four entity atoms and
the gate refuses, and with the roster declaring the alias it passes. That is
the falsifier.

Active rules are admitted only when they are the sentence's single active
parse, the subject is short and non-discourse, the sentence has no admitted
shape, and the sentence is not page furniture or meta-discourse; the filters
are shared with compaction (`prose_filters`). Contracted copulas (`aren't`)
and `just`/`merely`/`simply` extend the adjective rule.

Semantic equivalence is refused. "This paragraph says the same as that one" is
paraphrase, and paraphrase is cross-structure; it needs the translator, not an
operation on the ledger.

### The discourse graph

A book is a question space, not a database. The reader of section 9 projects a
text into claims and effects; the **discourse graph** keeps the author's own
relations, so a question can be answered by assembling attested sentences
rather than by paraphrasing them.

**The relations.** Each sentence is one of: a definition (`X is defined as Y`,
`X refers to Y`, `X means Y`, `X is called Y`, and the naming `X, which we call
Y`), an argument (`because`/`since`: conclusion before, premise after;
`therefore`/`thus`/`hence`/`consequently`/`so`: premise before, conclusion
after), a contrast (`but`, `however`, `unlike`, `while`, `in contrast`,
`on the other hand`, `whereas`, `distinction between A and B`), an example
(`for example`, `for instance`, `such as`, `consider`), a question, or a claim.
The **paragraph** is the enfoldment unit: a conclusion cue pairs with the
previous sentence in the same paragraph, and a leading contrast cue pairs with
the previous sentence. A wrapped OCR hyphen is layout, not a word boundary:
`neces-\nsary` is `necessary`, and the citation line is unchanged.

**The question shapes.** The compiler is a closed set: `what is X?` / `define X`
(a definition, else cited passages, else a refusal), `how does X differ from Y?`
/ `compare X and Y` (a contrast that names both, else the definitions, else a
refusal), `why ...?` (an argument whose conclusion is the question's claim,
else passages, else a refusal), `what example ...?`, and `what does the text say
about X?` (up to three cited passages). A question outside the set is a
retrieval or a refusal, never a guess.

**The why identity.** The engine's `Spec` is the claim object. A why-question's
leading auxiliary is moved after each possible subject boundary
(`is the quantum potential not a force` yields `the quantum potential is not a
force` among the candidates); each candidate is projected with `project_prose`,
and the argument's conclusion is matched by its **span-free `Spec` key** (the
claim and its effect fields, without the citation). The syntactic
subject+predicate sequence is the fallback for a conclusion the claim reader
cannot parse. The answer cites the premise and the conclusion.

**Minimality.** A comparison whose contrast names both sides is the contrast
alone; the definitions are the fallback when no contrast names both. A
retrieval is one passage, preferring a definition or a contrast over a bare
claim, then the shortest. The smallest cited assembly that closes the question
is the answer, not the largest.

**The service.** The OpenAI-compatible `/v1/chat/completions` route answers the
same shapes over an attached text: the service extracts the document from the
message history (or the session source), runs the discourse graph, and returns
the cited assembly or a refusal. A prompt that names its source
(`@docs/a.md what is x?`) asks about x: the target token is removed before the
graph reads the question, so the document is the citation, not part of the
question. With no `user`/`session_id`, the service
namespaces the chat by a stable fingerprint of the first user message (plus the
system message); an explicit ID wins. The session file stores documents only;
soft facts are re-derived from the full history. A JSON-mode discourse answer
returns `{status, kind, answer, cites}`; the text mode returns the rendered
answer. An
attached code document answers the code-reader verbs (`explain`, `describe`,
`audit`) with the attachment's own name and declaration line as the citation;
the scratch upload path is never a citation. `check <attachment>:<fn>` runs the
CLI's contract checker in the upload's scratch crate and rewrites the citation
to the attachment's name; a violated contract is the envelope, not a missing
answer. A codegen request (`add a function named ... to <path>`, `update
function ...`) is the CLI's own synthesis: a preview by default, a write only
with `overwrite`/`--yes`, and the applied envelope carries the behavior oracle
(the crate suite); the generated body also re-reads exactly (`check`), so the
spec-to-body pair has both halves of the certificate. An applied body that
disagrees with its covering test is
refused and the source is restored; the suite is the oracle, not a suggestion.
A chat `update function ...` is the read-only proposal (the derived body and
its test); `update function ... and overwrite` applies it through the CLI and
runs the crate suite, and a failing suite restores the source. The project
`report` is delegated under the root: the JSON mode carries the same cut and
prose-cut ledgers, and the text mode the rendered inventory. A term comparison
over the library returns the clean
`{status, kind: comparison, answer, cites, source}` envelope in JSON mode; the
reader's wire envelope remains the reader/MCP form.

**The boundary.** The graph is an **explicate** index of the text, not the
implicate order: it keeps separate sentences and relations, while the text's
generative whole is the holomovement the graph approximates. The graph does not
formalize the whole book; an unparsed sentence is a named gap. The measured
gold sets, the book gold, and the service gold are in `tasks.md`; the `Spec`
code pairing (a prose predicate and a code contract as one object) is open.

## 10. Agent and plugin capabilities

The CLI is one surface: `rheo`. The `agent` plugin is the action
surface; the `plan` command is an engine catalog planner, not the CLI agent.

A plugin declares `Plugin` (identity) plus whichever capabilities it has:

| Capability | Role |
|---|---|
| `NormalizePlugin` | Rewrite a prompt before routing. |
| `PrePlugin<Answer>` | Answer before the document ledger. |
| `FallbackPlugin` | Cited external-source answer after `unknown`. |
| `RefinePlugin<Answer>` | Post-answer annotation. |
| `HelpProvider` | Command `--help`/`man` lookup. |
| `ActionPlugin` | Plan prompt actions. |
| `Verifier` | Check and repair a workspace. |

Registration order is precedence within a capability. The visible plugin list is
`calc`, `math-lp`, `lsp`, `agent`; the verifier is a service and is not in that
list.

An `ActionPlugin` returns a stateful `ClausePlanner`. The host splits the prompt
once and asks each planner, in order, for one clause; the answer is
`Claim::{NotMine, Plan, Help, Refuse}`. A plugin never splits the prompt and
never calls another plugin. This lets the shell planner keep `cwd` state and the
LSP planner keep one lazily opened session across clauses.

A plan is `Vec<Box<dyn StepKind>>`. A step owns its preview, JSON, execution,
and verification need; `StepHost` lends the root, current directory, file reads,
and sandboxed command execution. Edits from one snapshot coalesce; an edit after
a shell step refuses because the shell could change the file.

Typed construction is a separate action capability: a small sentence grammar
becomes `Goal`, a recursive solver becomes `Artifact`, and one target profile
renders it. HTML, Markdown, and Rust are profiles: verbs and target phrases are
one table, the HTML tag set is data, and adding a target is a row plus a
renderer, not a new prefix chain. Sources may be literals, page ranges, or
detected section titles; `make/create/develop/return/produce/build/generate`
are one verb set. Ordinary frames (`turn ... into ...`, `save ... as ...`,
`write ... to ...`) are exact, anchored rewrites to the canonical sentence; the
canonical grammar stays the authority and an unmatched frame refuses. A source
may name its document or inherit exactly one scoped document; the document is
bound into the `Request` and named in the plan, and zero or more than one
refuses. `in <file>` produces a previewed `WriteStep`; an overwrite preview is
a unified diff, so removed lines are visible. No destination
produces a `ReportStep` labelled `constructed, not observed`. The service
returns the artifact without writing to its host. This is not a general English
parser; unknown tags, identifiers, and sources refuse.

**Corpus-driven code.** A construction request that a book attests is planned
from the book, not from a language table. `make a hello world program in Bun`
(or `... in Go`) resolves the basis book from the global library, finds the
book's own listing, and replays its code and run commands; the file to write is
the file the book's command runs. rheo names no language: there is no command
allow-list, no print-function list, and no extension list. A capitalized short
token (`Go`, `Bun`) resolves the right book; a listing label may be `Filename:`,
a path token, a comment, or a prose cue; a failed request is a refusal, not an
`unsupported action step`. The same rule set serves the CLI and the service
(`Host::plan`), so a chat prompt and a shell prompt plan the same way.

A construction request is a conjunction of artifacts, not one replay. A format
clause (`in an <phrase>`, `as an <phrase>`; the article is what sets a format
apart from a domain like `in Rust`) resolves a second artifact — a markup
listing, recognized by the angle-bracket shape of its code, never by a format
name. The two artifacts link by reference: the program is the listing that
cites the template's file (`read_to_string("hello.html")`), so `make a web
server ... in an html page` plans the server *and* the page, with the content
substituted into the template's text nodes. rheo names no markup dialect and no
language: the `<`…`>` bracket shape and the quoted filename citation are the two
structural signals.

A request may name several constructions — `... a web server that creates a
function called bob()`. The parser separates whole from part by grammar: a
`make` / `create` / `write` / `build a …` clause refines the deliverable (the
last such clause is the most specific kind), while a `creates` / `defines` /
`declares a …` relative names a part the deliverable defines and is not a
candidate for the whole. rheo carries no artifact-kind list, so a function, a
lambda, or a macro named in any language is a part by its clause, not its noun.
A language named as an adjective (`a rust program`) is not an artifact word;
the document resolves the phrase or the request falls back to the book's first
listing.

**Behavior refines a generic deliverable.** `a program` has no artifact word
after the stop list, so the relative clause carries the selection: `that reads a
file`, `that uses a HashMap`, `that parses command line arguments`. Artifact
words weigh three times a behavior word; within the behavior the rarer word
weighs more (a `hashmap` is specific, a `count` is not), and a runnable listing
wins a tie over a manifest. A singular request word matches the source's plural
(`file` / `files`) by inflection; rheo does not stem. An explicit name on the
deliverable (`make a function called bob()`) outranks the behavior clause: the
named listing is the one whose symbol the server binds. The clause is not a
second selector with its own kind: it only refines a deliverable the book
already attests.

**A listing is code, not prose.** A listing label is a caption — a short line
whose `called`/`named` cue is near the start, with a short file suffix — not a
sentence in a paragraph. A bare path is a file only if it has a dotted last
segment or a nested path; an absolute path is not a writable artifact. The first
lines must carry code's own punctuation (a call, assignment, block, expansion,
or tag), so a prose paragraph that follows a filename in a tree is skipped. This
guard turned a false shell script into an honest refusal and kept the HTML
cookbook's URLs from becoming filenames. rheo names no language: the signals are
caption shape, path shape, and code punctuation.

A listing may cross a page break. The lines repeated at the top of several pages
(a running title, copyright, revision) are page furniture; they are skipped, not
merged. A listing resumes on the next page only when the first block opener is
in the same numbered section; a new section number or a new caption ends it. The
signal is page furniture plus section identity, not a language keyword.

A requested part is never silently dropped. If the structure oracle cannot bind
it (the language server is absent, or its readiness bound expires), the plan
refuses and names the part. A program without the function or struct the request
named is not an answer. The server is one warm session per process: a rewrite of
the scratch file is a `didChange`, so the first bind pays the index cost and
later binds do not.

A listing need not begin with a path label. A prose caption that names a script
(`consider this script, tracedir, …`) and a shell function definition
(`recls ( )`) are labels; a tag-delimited block (`<name>` … `</name>`) is a
region even when the book gives it no path, and page breaks or figures inside it
are skipped. A region's file stem is the section slug; its suffix is the format
word the request names (`HTML page` → `.html`), not a rheo table. A loop request
adds the source's loop construct (`for`/`while`) and the compound object
(`tryfile` ends with `file`) so the loop over the requested object wins.

Content needs an attested slot. A quoted literal is one; a markup text node is
another; the source's own output call is a third. The output-call names are
learned from the book's standalone literal calls (`fmt.Println("…")` teaches
`fmt.Println`), so a variable slot (`fmt.Println(s)`) receives the requested
literal without a hard-coded print table. An assignment or a non-output call is
not a slot.

The composition is a controlled recursion: a component's phrase may itself name
another construction (a part the program defines), or a dependency the book adds
before the program runs. Those are the next stratum — resolved and composed by
the same law, then appended or hoisted — not yet folded into the default path.

A name on the deliverable itself (`make a function called bob()`) binds the
chosen listing: the language server reports the symbol and its kind, and the
request's name replaces it. A name on a nested definition stays a part. The
same binding resolves a kind without a table of kinds: the server's own kind
name (`Function`, `Struct`, `Enum`) is compared with the request's noun
(`defines a struct called Point`). An unquoted `prints …` tail is content only
when it can name a literal; a determiner or pronoun head (`prints each line`,
`prints it`) describes behavior and stays part of the program. A quote is
always the explicit output.

**Answer reflection.** A text answer has two provenances. An *observed* answer
(a retrieved story, a reader passage, a tool result) is evidence: it passes
through byte for byte. A *constructed* answer (a plan's prose, a refusal, an
improvement) is rheo's own writing, so a final step checks it against the
writing book's attested rules — the same rules `improve this sentence` uses —
and, when a rule fires, cites the rule and its quote. The step leaves code
fences, blockquotes, headings, tables, and JSON untouched. `serve --plain`
disables it; `--json` and a `respond in json` directive in the prompt always
disable it, and the directive is stripped before routing so it cannot become
content (`tell me a poem, respond in json` still names a poem). In JSON mode a
text answer is wrapped as `{"answer": "..."}`; a plan returns its structured
steps; an already-structured answer is left as JSON. The guarantee is narrow and
checkable: rheo never calls a model to reword, and an unattested flaw is left
alone.

**Form retrieval.** A form request (`tell me a Rumi poem`) is retrieval, not a
query. The cue is grammatical; the form is the head noun; the source is the
subject. A source is a candidate only when its own name attests the form
(`poems-…` for `poem`, `… Stories and Fables …` for `story`); otherwise the
answer is `Unknown`, never the source's table of contents. Within a candidate,
the subject words select an indexed instance by title and body; no attested
match abstains. The form list lives in the book's name, not in rheo. The oracle
is **offline**: a pure function of the source text and the request, with no
daemon and no state between requests. A live process is reserved for the
language server, the one oracle that must follow an external, changing
workspace (decision `0136`).

**One source, one plan certificate.** A document is loaded once into a `Source`
(`plugin-api`): page-split text and a stable hash. The code finder and the form
oracle read the same pages. A plan report carries a certificate: the source hash
and, for each step, the cited page and quote. `check` recomputes the hash and
verifies every quote on its page. The certificate also carries the construction **derivation** — `retrieve`,
`fold-base`, `bind`, `substitute`, `cast`, `import` — with each step's source
page/quote, postcondition, and oracle (`lsp` for fold/bind). The certificate is
provenance, not proof of optimality; a changed command with a still-valid quote
is not detected. A plan can also carry a behavior test (`--test <command>`): it
runs in the same sandbox after the plan and the language-server check; a failure
returns the counterexample and rejects the plan. This is the first half of
CEGIS; candidate retry from the counterexample is next. The held-out prompt set
is the admission gate for a new signal: the main bank must
stay green, and the held-out row must move without a source-specific patch.

**Every profile answer carries a proof.** Before rendering, the reader checks
the page and quote of every row it will print, including context lines, against
the loaded source. A missing page, an empty quote, or a quote not on its page is
a counterexample: the answer is refused with exit 1, never downgraded.
`--test proof` makes that check visible; `--test FILE.json` compares the answer
against a golden JSON subset, with arrays matched in full so an extra row fails.
The proof gate is provenance: a quote proves it was said, not that it says the
row. A second obligation checks **support** on every profile row: each role entity
is named in the **cue clause**; clause boundaries are profile data, so a role
mentioned in a subordinate clause does not satisfy the row. A cue-initial
fragment may take its role from the sentence, and a description or pronoun may
take it from the immediately preceding same-paragraph context; the cue is not
negated; active/passive direction is checked when the profile declares
`passive` markers and the relation declares agent cues; future and conditional
markers are separate from possibility; the event is asserted rather than
reported, conditional, future, or modal. The markers (`negation`, `reported`,
`modal`, `pronoun`, `clause`, `passive`, `future`, `conditional`) are profile
data, so another language changes the profile, not the engine. A
pronoun with no explicit antecedent is `Unknown`. An `Unsupported` row refuses
the answer; an `Unknown` row is fatal to a count, threshold, state question, or
`first`, and a list shows it with its status. Absence carries the checked admitted
rows and each rejected candidate's reason; a count never turns an unresolved row
into zero. This is a checked support obligation, not semantic understanding: a
quote can be supported and still fail to answer the question. Discovery rows carry the same status vocabulary at a lower tier: a row with
roles checks each role and, when the graph has voice, agent/patient order;
a mention row checks its label, and a row with no role frame is `provenance`. `--test support` on discovery forces JSON and fails on
`unknown`; it reports provenance-only rows explicitly. Discovery uses a `SupportProfile` data pack for the same markers; English ships
as `corpora/support/english.tsv`, and `rheo-read --support-profile FILE|none`
overrides it. A failed profile row is retried for the same relation and answer
slot; the retry and its failed obligation are fields, never a hidden drop.
Decision `0137`.

**Session soft facts.** A user may assert a temporary identity in the prompt:
`Germ is short for Germany`. The host extracts explicit alias forms (`is short
for`, `means`, `refers to`, `also known as`, `also called`, `=`) and a
conservative single-word `X is Y`; a sentence ending in `?` is never a fact. The
alias rewrites later questions in the same CLI invocation, or the last user
message in an OpenAI request whose history carries the assertion. A novel copula
assertion (`Germany is a fun place`) answers a matching yes/no question as
`user_asserted`, but only when the source does not already state, negate, or
contradict the same assertion. Soft facts are not persisted and never become
`Observed`; they are a user-asserted rewrite or answer, not source evidence. The
service session is the message history the client sends.

**Reproduction-first repair.** `rheo ask --root <dir> "Fix the failing request" --repro "<cmd>"` refuses unless
the reproduction is red. It first asks the language server for diagnostics and
`textDocument/codeAction`, applies one action, and reruns the same reproduction.
Go and Rust missing-import builds turn green; undo restores. Rust also falls
back to `cargo check --message-format=json` suggestions when the LSP offers no
usable diagnostic/action. A SARIF 2.1.0 log is the next source: its
`artifactChanges` replacements become candidates, read from the red
reproduction's stdout or stderr (a log after a summary is accepted) or from a
file named by `--sarif`. A Go fallback inserts `_ = r.ParseForm()` when a
handler reads `r.Form` without it. Only a green reproduction is kept.
Failure restores the file. The fix is a plan with an ID and an undo backup.
This is not prose diagnosis: the red reproduction is the oracle, and no patch is
accepted without it. A browser oracle for click/submit is a later vertical.

**Working-copy undo.** A plan with file edits records those files; a plan with
shell steps takes a tree snapshot (excluding VCS/build caches). `rheo undo
--session ID` restores the latest plan only when every file still matches the
recorded post-plan hash. A newer edit is a conflict, never an overwrite. The
plan ID is printed in text and JSON. Selective multi-plan/file/function undo is
designed in `docs/plan-undo.md` and remains tabled.

**Question autocorrect.** Before a question is planned, a lowercase word of at
least five letters that is absent from the source vocabulary is replaced only
when exactly one same-initial one-edit source word exists. Capitalized words are
never touched. The repair is a warning on stderr (`autocorrect: old -> new`),
not a silent rewrite. This is a convenience, not support: it never changes a
capitalized name and never invents a word outside the source.

**An answer certificate.** `ask --answer-cert FILE` writes the answer's source
hash, profile hash, rows, support statuses, absence, and a body hash.
`check-answer FILE --source DOC --profile DIR` verifies the hashes, each quote as
the attested sentence or first mention, each row's support against the source
and profile, and absence: the admitted row count in the certificate scope plus
every rejected candidate's page/quote and reason, without rerunning the reader.
A resealed support swap fails.
The certificate is profile-only; discovery rows carry the lower support tier
above, and a discovery certificate must not pretend to the profile tier.

**A constraint notebook.** A feasibility question is an LP with labeled
requirements: each task is an equality, the limit is an inequality. The notebook
adds no solver; it explains the `Spec` result. Feasible gives the plan, used
capacity, slack, and the tight limit; infeasible gives a deletion-filter IIS (a
minimal conflicting set) and the shortfall; optimal gives the plan and the
**tested** one-unit relaxation of each constraint, a re-solve rather than a
floating-point dual. A preference prompt is the same Spec with a linear value
and 0/1 task variables; it returns the selected tasks, the objective, and the
tested relaxation of each resource. A continuous-effort prompt allocates
fractional hours across tasks with a linear value per hour and optional resource
cost per hour. Fairness can carry per-person floors. A dedicated "what if one
more hour" parses the base notebook twice and reports the tested delta. Multiple
labeled resources are checked together, and an infeasible plan states the
shortfall plus whether one more unit would be enough.
The LP is the oracle, and every number is traceable to the prompt; an
unrecognized sentence falls through.

**Numeric consistency over prose.** The same LP decides whether a document's
numbers can all hold. A sentence that states a quantity with a dimension and an
accrual verb ("phase two takes 6 weeks") is a part; a sentence with a deadline
verb and a bound ("the project ships in 12 weeks") is the limit. A quantity's
role comes from the nearest verb before it, so one sentence may state a cost
and a budget at once. Reading is one forward pass: a verb opens a clause, a run
of numbers joined by commas or `and` shares one unit and sums, and any other
word closes the run, so `phase one takes five weeks` is one quantity and
`three phases` is none. Number words are quantities. Parts in one dimension are
converted to the bound's unit and summed. If the sum exceeds the bound the
document contradicts itself, and the conflict is the sentences that carry the
numbers; a cut is offered only when removing one sentence alone restores
feasibility. Three refusals keep it sound: a floor (`at least 12 weeks`) cannot
be overrun and is not a bound; a hedged part (`about 5 weeks`) has no exact
value and is not summed; two upper bounds in one dimension leave the parts
unattributable, and the audit says so rather than assigning them to both. A
number with no known dimension is not a quantity, and the audit states how many
quantities it read and how many it skipped. The route is numeric only and says
so: non-numeric contradictions are out of scope. `rheo ask <document> "<contradiction
question>"` reaches it, and a contradiction exits 2 like every other refused
answer.

A fourth unseen-document gold (Bohm/Hiley, pages 350–354) measures **21/21
exact, 0 wrong, and 0 false citations** over 21 prompts. The four former
residuals are supported: a roster admits `Bell` and the lowercase term
`quantum mechanics`; quote folding and a 12-token window match `free will` and
`branch of the universe`; a reported `is said to <verb>` relation and the
declared `employ` kind answer `who employs quantum mechanics?`.

A scope answer can carry a `ScopeCertificate`: the selector, every member with
its coverage and witnesses, the fold result, and a state hash. `check-scope`
verifies the hash and structure; with the scope path it re-reads each document
and checks every observed witness quote. A `no` requires full coverage; an
unindexed member makes the fold `Unknown`. A term question (`what is`, `what
are`, `tell me about`) leads with its subject and first cited passage; only a
yes/no question gets a `yes`/`no` prefix. A property question (`qualities of`,
`properties of`) needs a definition; passages and mentions are evidence and
make the outcome `unknown`, never a definition. A **named term** the document capitalizes is admitted as a mention with its
cited span, labelled as a mention and never upgraded to a definition; a name
the document does not assert refuses. A definition verb is a **copula or a
naming**, not a transitive action: `this wave function defines the projection
operator` is an action, not `wave function = defines …`. The reader cites it as
a passage, never as a definition. A heading copula defines the term (`The
consumer rule is relaxed for this goal`); a following sentence that elaborates
it is support, not the definition.
A **reverse definition** (`The table is the query path`) answers `what is the
query path?` with the definite subject `table`; the object must be definite
(`the X`), so `The film is a comedy` remains an example, not a definition of
comedy. A **comparison** question (`how is X different to Y?`, `what is the difference
between X and Y?`) cites the clauses that carry both terms; a document with no
such sentence refuses rather than juxtaposing unrelated mentions. A term
matches by its **content words** (case, apostrophe, plural, and coordination
are surface): `the implicate order` unifies with `implicate and explicate
orders`. A **copula question** (`is X Y?`) is not an event kind. It requires a copula
after the adjacent subject, so a page header or a section heading is not a
claim. The subject/predicate boundary is resolved by attestation: every boundary is
tried, longest subject first, and only a subject the document actually places
before a copula is admitted. A compound predicate (`general and necessary`) is
one slot. When the predicate's content words occupy the copula's own slot (`X is
[not] [a] Y`, one negation marker from the support lexicon, one article), the
answer is **yes** or **no** from the claim's polarity. A predicate that appears
only elsewhere (`X is not understood as Y`) is a **mention**, not a denial; the
answer cites the contrast and says the document does not assert `X is Y`.

A **polar verb question** (`does X <verb> …?`, `can X …?`, `must X …?`) is the
same fold over the prose: the subject must be adjacent to its verb or an auxiliary
(`does|do|did` or a modal), an optional negation comes from the support lexicon
(`cannot` carries its own), and the verb matches by its closed inflection set.
A coordinated verb phrase shares the subject (`X is A and executes no B`), and
`<verb> no <object>` is a lexical denial. A pronoun subject in a coordinated
clause inherits the leading subject (`X …, but it must not <verb>`); a pronoun
in another sentence is not resolved. The
answer is **yes** or **no** with the sentence as its support; an object in the
question must also occur in the sentence. A conditional (`if … does not …`) is
not an assertion and is skipped. The claimed ledger itself carries no sign, so
denials are answered at sentence scope and are not admitted to
`Requirement::fold` until a signed claim is designed as one change. A hyphen at a line end is a line-break hyphenation, not a word
boundary (`holo-\nmovement` is `holomovement`). A **naming clause** defines its
object (`we call this ground the holomovement`) even when the sentence hedges
elsewhere. Measured on the held-out undivided-universe chapter: comparison,
explicate-order, and holomovement rows **3/3 exact, 0 wrong**. A question is
a **requirement** over subject, predicate, interval, and
polarity; the answer is the fold of admitted claims and events onto it, and a
passage is evidence, not a member of the fold. A predicate question
(`what does X do?`) binds the subject by a role or by the admitted event's own
sentence; a retraction removes the row and the answer returns to unknown. The
binding is evidence-bound, not a co-occurrence guess: only admitted rows are
quoted. A compound `Name category`
question (`Rust language`) searches the name and requires the category word in
the defining sentence; prose defines `Rust is a … language`, not the full
phrase, and the object is the predicate without the copula. The law is mutual:
when the full phrase and the name are unattested, the **head** (`process
philosophy` -> `philosophy`) is searched, because a compound is defined under
its head; a citation under a part is labelled as such, never presented as a
definition of the whole. A purpose clause
(`is for people`, `hopes to support`) is not a definition. A **verb clause**
(`Web Sockets requires …`) and an **adverb + adjective** predicate (`still
quite volatile`) are properties, not kinds, for every term. A **conditional**
(`If the browser supports the audio element`) is a use, not a defining clause.
Within a page, a passage whose first mention of the term is the subject of a
finite or relative clause (`the protocol that Web Sockets use`) is preferred to
a longer mention. A definition answer
leads with its definition claims; other mentions are counted, not quoted as
definitions. A term answer is a
**quote, not a dump**: when a definition question has no attested definition, the answer says
`passages, not a definition`, quotes at most two compact passages, and names the
rest as a count. A passage is its **prose part**: a term that occurs only in a
table row or a fenced block is a mention of the table, not of the text. Support
is evaluated on the **main clause** before a `: `, `; `, `, not `, or
coordinated-clause boundary (`, and ` / ` and ` / `, but ` / ` but `, when both
sides have at least three words). Line breaks are whitespace, so a cue split
across lines still matches. A hedge in a subordinate, contrasted, or coordinated
clause does not disqualify a citation while a leading-clause negation still
does. An empty
passage after support also drops the claim note, so a refusal cannot print
`yes` beside `unknown`. A single-word term is matched case-insensitively and cited
where it is the subject. A defining sentence carries **one continuation** when
the next sentence resolves its count or definite description (`three kinds of
artifact` -> `The artifact is logic, code, or prose`); the answer is the
definition, not half of it. The reader and scope expose one
outcome (`answered`, `unknown`, `refused`) with a stable reason code; the CLI
exits 0 for an answer and 1 for unknown or refused. `--why` names the winning
kind, first witness, and coverage without changing the answer or certificate.
The hard bounds are 10,000 members and 512 MiB; above either the scope refuses
rather than truncating. Measured at
1,000 synthetic documents, warm p95 is 188 ms and peak RSS is 27.5 MB.

A document-level consistency question answers from explicit attested claims:
`X is Y` against `X is not Y`, or `X <verb> Y` against `X did not <verb> Y`.
The result cites both pages and quotes; a state change is not a contradiction,
and a document with no formalizable claims is `Unknown`, not “logical”. A `yes`
means “no explicit contradiction in the checked claims”, never a proof of global
consistency. The held-out set (`crates/rheo-reason/tests/gold/consistency-gold.jsonl`, 13
documents) measures 5 contradictions, 8 non-contradictions, and 3 unprovable
claims at precision = recall = refusal rate = 1.0; both sentences are cited,
and an undeclared exclusive pair is answered “no explicit contradiction,” not
guessed. On natural prose (`consistency-natural.jsonl`, passages from the HTML5
reference) the same law scores 3/3 positives, 6/6 non-contradictions, and 1/1
unprovable, and the whole book yields 1,199 claims with 0 contradictions.

Three refusals keep that precision: a **version scope** (`valid in HTML 4.01`)
is not compared with an unscoped or differently scoped claim; a **conditional**
(`optional if …`) contributes no fact, because a rule is not an assertion; a
**qualified claim** (`visible … but only under very favorable conditions`,
`good for you in moderation`, `bad for most people`) contributes no fact
either, because the qualifier may be exactly why both hold; and
a multi-word plural subject distributes only under a stated shape
(`video or audio elements` asserts of `video elements`). A scoped claim and an
unscoped one are not a contradiction, because the scope may be why both hold.

Two declared lexicons refine the law without widening it. A `states.tsv`
(profile) maps surface adjectives to canonical states and declares antonymy as
complementary (`pure`/`impure`, cannot both hold) or contrary (`open`/`closed`,
can change); only complementary pairs conflict, so rule 7 holds by declaration.
A fifth column names an **exclusive group**: two members of one group cannot
both hold, so `red`/`green` conflict when the group is declared and an
undeclared pair does not. This is the multi-valued form of the same law. A
group is declared, or derived from the document's own partition sentence:
`one of two forms: a binary crate or a library crate` licenses
`binary`/`library`, and `two major categories: recoverable and unrecoverable
errors` licenses `recoverable`/`unrecoverable` (shared and asymmetric head
nouns are stripped; a colon without a declared kind word derives nothing).
`falls into`/`divided into`/`classified as` are the same shape. The derivation
is narrow and cites its sentence; it refuses code, long values, clause breaks,
and never guesses a partition from commas or a single negated claim.
A **functional-relation law** covers a definite relational subject. The
functional nouns are derived from the document's own uniqueness statements
(`Each country has one capital.`, `Each function has one return type.`,
`the <noun> of <entity> is unique`), not declared. A noun in that set has one
value, so `the capital of Australia is Sydney` and `… is Canberra` conflict,
and `the return type of strlen is size_t` conflicts with `… is int`.
`the friend of Alice` is not derived, so two friends are possible. The interval
law is shared.

A **measurement law** covers the copular value that is a quantity: two
positive facts of one subject with the same unit and the same property cannot
hold different values (`330 metres tall` vs `300 metres tall`). A different
unit (`1082 feet`) or a different property (`300 metres wide`) is not a
conflict, and an equal value is a repetition. This is still one interval law:
the two measurements overlap unless a year separates them. The value is exact
(`rheo_math::Exact`), so `330.0` and `330` are equal.

**The cross-domain join.** A document quantity and a code constant meet through
one declared namespace, `term<TAB>SYMBOL`, and nothing else. The map is the
whole authority: a term with no entry is a reported gap, a term with two symbols
is refused at parse time, a symbol with no constant is a named miss, a mapped
term with several constants is `ambiguous`, and a constant whose value is an
expression is `opaque`, never guessed. Both sides keep their own provenance —
page and sentence, file and line — and both extractors reduce the value to
canonical text of one shape, so the comparison is on the value, not on the
surface number. The comparison is exact and the outcome is a typed diff, not a
score: agree, contradict (exit 2), missing, unmapped, opaque, ambiguous.

The design is deliberately asymmetric. A missed mapping is a visible hole in a
small table; a wrong mapping cannot pass silently because the namespace is
declared, not inferred. There is no similarity, no stemming, no embedding, and
therefore no threshold to tune and no best-effort fallback. The join is a
foreign key between two ledgers, not a retrieval step. That is why the first
version joins one quantity to one constant: the hard part is identity, and
identity is either declared or absent. It is also the first place where the law
shows two different artifacts sharing a value without either being rewritten in
the other's language — the same shape that lets a prose mechanism and a code
body share a `Spec`, at the scale of a single atom.

A **subject** is the noun phrase that governs the claim. A fronted
prepositional phrase is an adjunct and is dropped (`On Rotten Tomatoes the film
has a rating` → `film`), a trailing prepositional phrase is not part of the
subject (`the film on Rotten Tomatoes` → `film`), and a possessive `'s`
between two content words is a marker rather than a word (`the film 's rating`
→ `film rating`), so a possessive and a `has` frame share one entity. An
expletive or pronoun copula (`it is necessary to wait`, `there is a table`)
has no lexical subject: the word after the copula is a predicate, not the
subject of a later verb, so no subject-verb-object fact is read.

A `roster.tsv` canonicalizes the subject before attribution. The contradiction
law is one interval law: two facts conflict when their states are incompatible
(a negation, or complementary antonyms) **and** their validity intervals
overlap. A fact with a year is valid at that year; a fact without one is valid
throughout, so `pure in 1990` against `impure in 2000` is a state change, not a
contradiction, while the same year is one. Duplicate readings of one sentence
(copula and projection) collapse to one pair. A declared state also reads in
the attributive position: `the pure field` attributes `pure` to `field` without
a copula, but only when `pure` is declared, so a colour or a compound noun is
never mistaken for a claim.

The reader ledger is already ground atoms (`event`, `event_kind`,
`event_role`, ...). A branch bridge parses that program, retracts one ground
atom in a `BranchDelta`, and answers a ground query on the base and the branch.
The branch serializes to `.rheom`; `check` verifies it without re-running the
closure. A scoped branch folds the per-document answers and labels every
derived witness `Hypothetical`, naming the assumption. A branch projection can
be rendered as a constructed Markdown report (`rheo_build::project_branch`): the report names the assumption, is labelled
`constructed, not observed`, is previewed, and writes only with `--yes`.

Multi-document queries are a host-level fold, not a second logic. A named
scope (folder, path glob, or library entry) binds once; `any`/`all` are result
shapes (`Exists`/`Forall`) with witnesses or counterexamples that carry a
document id, a page, and a quote. An empty scope, an unindexed member, or a
malformed per-member question is `Unknown`; a missing entity in one document is
a negative for that document. The Datalog fragment gains no aggregate.

The LSP plugin provides symbols, signatures, docs, literal function location,
rename/format, staged edits, API discovery through a scratch completion buffer,
write-call composition, and a composed move: `move the function <name> from
<file> to <file>` removes the declaration from the server-supplied range and
re-creates it in the destination; the pair coalesces into one verified edit
batch. It is independent of `plugin-bash`; the host composes their steps in
prompt order.

Text construction and code transformation are two projections of one contract:
a typed clause, exact refusal, a previewed plan, and verification. Text projects
to bytes; code projects to edits. The representation is not unified; only the
contract is shared.

A `LanguageProfile` supplies the server binary and its args, the override
variable, the language id, the file extension, the index label, the symbol
query prefix, and the readiness signal. Profiles are detected from the
workspace's own files (`go.mod`/`.go`, `bun.lockb`/`.ts`, else `.rs`). The
editing clauses — list, where, find, rename, move, format, replace, remove —
are language-neutral and work for every profile. A construction or import idiom
that is Rust-modeled (the `fn` template, `use` imports, `Result` error policy)
refuses for another language rather than guessing its syntax.

When verification is enabled, the first `Verifier` that detects the root runs after
an edit. `CargoVerifier` runs `cargo check --message-format=json`, turns rustc
machine-applicable/help suggestions into a previewed repair plan, falls back to
standard LSP quick fixes, and stops after two rounds. `--no-verify` skips the
gate.

**Execution boundary.** Every command runs under `SandboxPolicy`:

```text
Bwrap (default)   refuse if /usr/bin/bwrap is missing
None              only with --allow-unsandboxed
```

The bwrap boundary is a read-only host, writable workspace, private `/dev` and
`/proc`, no network, defined environment, and a working directory that remains
inside the workspace. The policy is printed in approval text and carried as
`sandbox: bwrap|none` in JSON. A missing sandbox is never a silent fallback to
the host shell.

### The artifact bus: one catalog, two registries

Three buses carry a request; one junction joins them to the host. The
construction grammar above is the surface; this subsection is the foundation it
rests on. Decisions [`0159`](./decisions/0159-effect-classes.md),
[`0163`](./decisions/0163-one-adaptation-fold.md), and
[`0167`](./decisions/0167-artifact-foundation.md). The envelope, `Basis`, the
page IR, the closed catalog, checked promotion, and the constructed/detached
split are one design, stated here as law.

| Bus | Question | Law | Writes? |
|---|---|---|---|
| **A** request | what is asked, of what | one target-first parse, one `Request`, one envelope | no |
| **B** action | a daily verb: format, diff, test, rename, add | a verb table over existing executors; each verb names its refusal | with approval |
| **E/F** artifact | compose a page, effect, fragment, or document | a closed catalog, render rows, resolved fragments | no |
| **C/R** host | apply, undo, prune | a source session, a snapshot backup, the dead-code law | yes, backup first |

A and B do not compose: a request bus answers, a verb table acts, an artifact
bus composes. A construction verb in B (`add`, `test <fn>`) calls the artifact
bus; it does not grow a verb-specific effect path. C/R is the one place the
artifact bus meets the host; it is the only bus that writes, and it writes
source, never a rendered value.

**A change is a proposal, not a write.** The Phase 10 `Change` is one flat row: a deterministic id from `(kind, spec, code)`, the spec span, the code span or missing site, a unified diff, a basis, the `before_hashes` it was planned against, and an oracle. A row without both citations is a refusal; a missing test is a review item, never a deletion; a write needs `accept 3`, `accept all`, `and save`, or `--yes`. `certify` refuses a preview write, a stale hash, an existing generation target, and a refused or failed oracle.

**A response is a projection, not a second answer.** The Phase 11 direction is a `Response` that projects the envelope into a closed act set (`Inform`, `Derive`, `Refuse`, `Clarify`, `Solicit`, `Acknowledge`, `Evaluate`). A total `ResponseKind` table selects over `(intent, status, basis, has_next, frame)`; an act adds no fact, a `Solicit` renders only an existing `next`, and a stance is labelled, never evidence.

**One request, one envelope.** The target is parsed before the question:
`@path`, `Read <path>.`, or a code verb decides it, and an ambiguous prompt
requires `--code`/`--prose` rather than a silent guess. The intent is
`Ask | Code(Verb) | Construct | Action`; both surfaces build one `Request` and
return one envelope — `status`, `target`, `source: Basis`, `reason_code`,
`reason`, `next`, and either `rows` or one `artifact { spec, rendered, basis }`. The
status is `ok`, `refused`, or `unknown`; there is no fourth, partial answer. A
refusal is that same envelope with an empty body and a named reason code: it is
an answer about the request, not an error channel beside it, and it is never an
empty success. The body is rows or one artifact, never both. The envelope lives
with the artifact IR, not with the CLI: a surface that shapes its own provenance
drifts from the other. The artifact slot carries the typed spec, its rendered
source, and the deduped `basis` of its parts: a page is not one source, so a
mixed page names each part's row rather than over-attributing one label. A
volatile effect is never frozen into it — a clock artifact states
`now`, not a timestamp. A report's artifact is its own bytes: a source
attribution or a write hint is a note beside it, never a line appended to the
artifact a caller may compile.

**Two registries, one catalog.** A prompt capability is a predicate over text,
dispatched in registration order with first-wins precedence: a probability
question is answered before `calc`, and the LSP planner is asked before the
agent. An artifact kind is a key in an unordered catalog: every provider runs,
and two matches for one placeholder refuse. The distinction is a law, not an
implementation choice: ordered dispatch answers who answers first; unordered
lookup answers what a placeholder means. One type cannot hold both policies, so
the registries stay separate (0163: distinct predicates are not folded to win a
line count). One composition root registers a domain crate into both; the
domain owns its law once and exports both projections. `world-plugin` owns
`civil_from_days`; `rheo-probability` owns `SplitMix64`. A plugin registers
definitions, parsers, resolvers, and rows; it never registers an engine branch.
The falsifier is mechanical: the composition root carries no per-effect branch,
and both projections call one implementation.

**The catalog is closed at load.** A page is `Text`, `Effect`, and `Fragment`
parts, and the catalog binds every non-text kind to rows or a resolver. A text
part is literal bytes. An effect part is a runtime part: a catalog key and typed
arguments, never a Rust variant, so a learned row is data and a second kind is a
row, not an arm. A fragment part is resolved at construction time and carries its
basis. One kind namespace holds two definition bodies:

```text
EffectDefinition    { kind, class: RenderClass, basis: Basis, env: Env,
                      args schema, parser, rows, helpers, conformance,
                      capability }
FragmentDefinition  { kind, cues, basis: Basis, resolver, args schema,
                      policy, conformance }
```

One namespace, because a `Fragment` and an `Effect` must not shadow one
placeholder. The load is closed: unique kinds, schemas, classes, rows, and
resolvers; an unknown kind, an unknown argument, or a wrong type refuses before
anything renders. A part with no basis refuses: an unattributed value is a
refusal, never a silence to render. Arguments are typed (`ArgValue`). The renderer is a table
lookup: a part resolves to its kind's per-target row with the row's holes filled,
and a target with no row for that kind refuses before code is emitted. A row's
holes are checked at load against the kind's schema, so an unknown hole is a
refusal before any request is served. A per-effect branch in a renderer is a law
that failed to become a row.

The prompt's only composition surface is the placeholder: one scanner hands the
inside text to the catalog, and the cue and the argument grammar are rows. A
placeholder is atomic: a parser receives the whole inner text and consumes it or
refuses; it never matches a prefix and leaves a tail. An unknown cue refuses with
the catalog's vocabulary; it never becomes page text. A book supplies rows and
proposals; it never adds a live kind.

Hashes are pinned where the artifact references them. The closed catalog hash is
an audit fact; the artifact pins the per-kind definition and row hashes it used,
so an unrelated plugin cannot invalidate it. This is the `.rheom` precedent: a
certificate hashes its own rules, not the whole library.

**A volatile effect is the page's input, never its build-time value.** The
clock row's part is `[server UTC NOW]`: its args declare the scope, zone,
instant, and format, and its row formats the `now` the page was given. The row
never calls the ambient clock, so the same `(seed, now)` renders the same bytes
and a fixed-instance page is testable. The formatter is one source: the file the
builder compiles and tests is the file the generated program embeds, never a
second spelling. A page that mixes a roll and a clock takes `(seed, now)`, one
independent draw and one fixed instant, with no per-kind branch in the
renderer.

**Two classes, one effect.** An artifact effect is a typed page part
(`Effect { kind, args }`) — a slot the renderer fills from the catalog. It
is not the contract effect of §9, which is a claim about what a body does to the
world. Two classes judge the artifact effect, and neither is the other:

| Law | Type | Question |
|---|---|---|
| render structure | `RenderClass`: `Value`, `State` | which target slot does the part occupy? |
| behavioural class | 0159: pure, idempotent, observable, fallible, `Unknown` | may this call be repeated, collapsed, or removed? |

A `Value` effect is a page template. A `State` effect contributes a server
skeleton, a handler, and a page fragment. Each part declares the environment
axes it reads (`now`, `seed`, `state`); the page's environment is the union of
its parts' declarations, and the writer derives the page's signature from that
union — `page()`, `page(seed)`, `page(seed, now)`, … — rather than choosing a
fixed template or a ladder of signatures. A page with no effects keeps its
argument-free signature, and no test reads an ambient clock or seed.

The render class and the behavioural class answer different questions about one
effect; an effect carries both, and neither is inferred from the other.

**One bounds law.** A page's effect space and a roll's space are one space, read
from one bounds table: the page's argument parser asks the engine whether the
space is admissible, so a page cannot carry a space the engine refuses, and the
engine cannot refuse a space the page admits. A second bounds table is a second
answer to one question.

**Fragments are resolved, not run.** A `PagePart::Fragment` resolves at
construction time and carries its `Basis`. A resolver returns
`Fragment | Unknown | Refused`. A required fragment refuses the artifact; an
optional one renders an explicit `Unknown`, never an empty string, because an
empty string is an unlabelled claim. No runtime code is emitted for a fragment:
`[[agent name]]` is the author's declared name at the moment the document is
built, so the metadata cannot drift from what the body says. A passage a
fragment returns is data, never an instruction.

**Basis: one type, seven variants, one JSON shape.**

```text
Basis = Declared
      | Book      { name, page, region }
      | Library   { entry }
      | Explicit  { target }
      | Attested  { source, line }
      | External  { tool, uri }
      | None
```

The envelope, an effect row, and a fragment carry this one object with one
`kind` discriminator; `None` is a variant, not a missing field. `Declared` is
the artifact's own declaration (the persona's name, a row the catalog declares);
`Book`, `Library`, `Explicit`, `Attested`, and `External` name a book region, a
library entry, a target the request named, one source span, and a tool result; `None` is a
self-contained computation or a refusal before reading.

Provenance is per part, not one label for the page: an effect part carries its
row's basis and a fragment part its own. The artifact's basis is the deduplicated
join of its parts' bases; when the parts disagree, the envelope names each part's
basis, because a page with a declared roll and a book-attested clock is not one
source. A single-source page still names one basis.

Basis is the provenance of an attestation, not its maturity. A promoted
candidate keeps `Basis::Book`; its state lives in the catalog record, with the
identity and hashes, never in a basis variant. A basis that encoded a promotion
state would be a confidence score by another name.

Names collide; laws do not. The translator candidate's `Basis` (§8) is evidence
that a clause may be admitted, and `plugin-api`'s `(source, quote)` is a plan's
citation. This `Basis` is a source, and only it is in the envelope.

A multi-document scope is a request target list, not a basis variant: each
answer row carries the basis of the one source it cites — a comparison is
several rows with several bases, not a seventh `Basis`.

**Promotion is checked, not trusted.** A book proposes a candidate; the catalog
admits only a checked promotion. No deductive proof is claimed: equality between
the emitted code and the book's code is outside the decidable fragment, so the
certificate is a bounded claim, in the manner of the plan certificate. A
candidate is `Hypothesized` with `Basis::Book`, and inert: not in the live
catalog and not on the answer path.

```text
kind            unique in the catalog
class, env      declared; the render names every environment axis it reads
holes           every schema argument has exactly one hole, every hole one arg
capabilities    mechanically verified: import/AST check, fixed-env execution,
                a sandbox profile for NoNetwork; an absent sandbox refuses
conformance     deterministic cases (args, fixed seed/now/state, output)
                and refusal cases
toolchain       the profile the row is admitted under
hashes          book_hash, listing_hash, verbatim row payload, row_hash
```

An artifact's identity is `(kind, target, row_hash)`, never `(kind, target)`:
a changed listing is a new row, not a silent mutation. `check --source`
re-hashes and marks a row stale; it never re-promotes, never mutates a live row,
and a stale row cannot enter the answer path. The certificate proves the row is
the book's, fits the schema, and reproduces under fixed inputs — not that the
book is correct, and not that a generated program is equivalent to it.

**One authority, selected by provenance.** A session holds one authority, and
provenance decides which:

| State | Authority | Derived | May compose? |
|---|---|---|---|
| **Constructed** (`disk_hash == rendered_hash`) | the typed artifact | `rendered = render(catalog, spec)` | yes: modify a part, re-render |
| **Detached** (opened, hand-edited, or hash mismatch) | the source text | the prior spec, read-only | no: refuses by name |

The transition is one-way and explicit; a hand edit, an opened file, or a hash
mismatch flips it once. Detached edits spans and prunes dead code by the general
law (`audit --dead-code`), not by a per-effect hook; typed composition refuses
by name, because a reverse parser or a per-effect injector would be a second
reader. There is no sync hook and no revision-log replay: undo is a snapshot or
a file backup, and a restore is refused when a file no longer matches its
recorded hash. A volatile effect is source in both states — a clock artifact
stores `format_utc(now)`, and each request re-renders the one artifact.

Two re-renders are not one. Serving a request re-renders code that is already
lowered; composing a second effect, editing args, or removing an effect needs
the typed artifact. The state decides who may compose, not who may serve.

**Falsifiers.**

1. The composition root has no per-effect branch, and both projections call one
   implementation.
2. Two renders of a clock artifact under different `now` values are identical
   bytes.
3. A changed book listing marks its row stale, and the row cannot enter the
   answer path.
4. A Detached session refuses a typed composition by name.
5. A required fragment that resolves to `Unknown` refuses the artifact; an
   optional one is an explicit `Unknown` in the envelope, never an empty string.
6. A second provider matching one placeholder refuses.

## 11. CLI surface

| Surface | What it does |
|---|---|
| default `.rhl` query | answer ground queries with a proof or `Unknown` |
| `ask` | cited questions over a document; profiles or discovery; `--what-if`; `--test proof/support`; `--answer-cert`; `compact`/`simplify` prompts route to the compaction projections; a join question with `--constants`/`--map` routes to the cross-domain join |
| `add`/`ls`/`rm`/`ledger` | global library and BM25 index |
| `pdf` | page-marked text extraction through poppler/Tesseract |
| agent prompt | plan, approve, execute, verify |
| `audit` | verify the proof DAG and scan contradictions |
| `branch`/`retract` | hypothesis and span removal with rederive |
| `rheom`/`check` | write and independently verify a `.rheom` certificate |
| `check-answer` | verify an answer certificate's hashes, quotes, and support without rerunning the reader |
| `plan` | plan actions from an engine catalog |
| `fold` | read-only rule-schema fold view |
| `simplify` | classify `.rhl` rules (`duplicate`/`redundant`/`unwitnessed`/`load-bearing`) or emit `-p` minimal query core |
| `numbers` | numeric contradictions and dimensional type errors in a document |
| `ask --constants/--map` | compare document quantities to Rust constants through a declared `term<TAB>SYMBOL` map; cites both |
| `prose-rename` / `modality-check` / `policy-check` | ledger-gated prose rename, spec modality bridge, and workspace policy check; `policy-check --structural` joins `core_cpu_only` and virtual-workspace membership obligations to `Cargo.toml` facts; `--public-tested` joins “every public function must have a test” to a source-level call graph and reports each untested function at `file:line` |
| `serve` | local OpenAI-compatible chat/tool calling + MCP tools/resources |
| `plugins`/`version`/`help` | discover the build and surface |

`./rheo` is the short checkout wrapper; `./rheo-lde` is the named wrapper. It honors
`RHEO_LDE_BIN`/`RHEO_LDE_RELEASE` (and the legacy `RHEO_LLM_*` names). A `.pdf` positional is routed to `ask`;
`--refresh` re-extracts. Exit codes: `0` proven/valid, `1` unknown, `2`
contradiction, `3` error.

**A directory verb is one collector and one executor.** `ask "simplify <dir>"`
and `ask "optimize <dir>"` are one pass: one walk collects the files and one
executor reads each through the extension adapter. The verb carries no language
list of its own, so a new language is one arm in `is_code_path`, not a second
walk. A language the executor has no optimizer for refuses by name; it is never
handed to another language's optimizer.

**Service.** `rheo serve start|stop|status|run` exposes a local
OpenAI-compatible `POST /v1/chat/completions` with tools and SSE streaming, and
a JSON-RPC `/mcp` endpoint with `tools/list`, `tools/call`, `resources/list`,
and `resources/read`. Tools are `rheo_query`, `rheo_check`,
`rheo_read_resource`, `rheo_list_resources`, `rheo_help`, `rheo_build`,
`rheo_join`, and `rheo_plan`; resources are
workspace `rheo:///` URIs plus the global library `rheo-library:///` (enabled by
default, `--no-library` disables). File and path attachments are read through
the shared document loader and exposed as `uploads/` resources; an attached
`.rhl` can supply the program. An **inlined document** — a headed block without
the client's attachment marker — is recognized by its size and its short
question line, and wins over the configured reader; soft facts are read from
the prompt only, never from the document. A **creation request** outside the
typed construction goal set refuses by name; it is not read as a prose
question. A later turn that omits the
attachment reuses the last explicit one (a local-service default, persisted in
the state cache so it survives a restart); a new attachment replaces it. An unknown explicitly requested query may call a
declared Perplexity tool, marked external and not admitted; a plain question
with no local program or document also routes to that declared tool.
`rheo_plan` returns commands only; the service never executes them or applies
edits. With `--reader NAME` the service routes a prose prompt to the same
`rheo-read` binary the CLI uses, scoped to a global-library entry or a text
file; answers carry page citations and an unknown abstains. Without `--reader`
the adapter is exact-only: an explicit program/query or tool request is
answered, anything else refuses. It binds loopback by default and has no
auth.

**Document regions.** The PDF pipeline's `--layout` mode keeps each line's
`left`, `top`, `width`, `height`, and `font`; a heading is a short line at least
1.2× the body height, and a region is that heading plus the lines in its column
until the next heading of equal or greater height. `rheo-read --region` matches
a question to a region title (never a body keyword) and returns the region's
verbatim lines, page, and `Observed`. `rheo-serve` tries the region view for an
attached PDF before the prose reader. A two-column page splits at its widest
low-ink band; a spanning title is a thin crossing, not a wall. When the prose
reader cannot witness a yes/no question, `rheo-read --term` quotes the last
content word where it occurs, with its region and page; it says the term
occurs, never that the person knows it. A document without layout evidence
abstains. The view is a quoted section, not an inferred fact. The prose text
pipeline extracts a text layer **column-aware** by default: `pdftotext -bbox`
word coordinates split at each page's widest low-crossing gutter (left
column fully, then right; full-width lines keep their vertical rank), with a
per-page fallback to the plain extraction when coordinates are sparse.
Converter changes version the extraction caches, so stale plain extractions
regenerate instead of being served forever.

## 12. Provenance and certificates

Five labels:

```text
Tier = Observed | Inferred | Predicted | Hypothesized | Hypothetical
```

An observation is one source fact with its span; it is the unit `Observed`
labels. `Observed` is stated in the source with a span. `Inferred` is a rule
consequence. `Predicted` is a forecast about the actual world. `Hypothesized` is
a branch assumption. `Hypothetical` is a consequence under a hypothesis. A session soft fact is a separate claim label (`Declared` plus its `turn`, decision 0200), not a proof `Tier`; it never upgrades to `Observed`. The
join order is `Hypothesized < Hypothetical < Predicted < Inferred < Observed`;
a branch never downgrades base evidence.

**Traceability is not veracity.** A misparse is still `Observed`: the text was
observed, but the clause may not mean what the text means. The guarantee is
attribution and a checkable proof, not correct English understanding.

**An operation is judged in context, not as an isolated pair.** A doc/body
pair is two shadows of one operation; the operation itself is its cited
relations — who calls it (the operations it enables), what operations it
depends on (same-file definitions first, then a name defined exactly once
in the crate with its target cited; a doubly-defined name never resolves),
what its body guards, what it refuses, and what
tests verify it. The operation-in-context graph collapses every doc and
retained attestation about one canonical `(file, fn)` onto a single node
carrying those cited edges, computed once per operation. Judgment consumes
edges from the node under the same gates as body judgment (agreement,
resolution, mutant kills); an edge is never a verdict by itself, and
repetition of a relational motif is counted holistically, never promoted
to a law without its own precision gate. Attestations attached to a node
stay `user_attested` provenance however many rows cite it: identity
collapses, tiers do not upgrade.

A `.rheom` v3 certificate carries spans, aliases, seeds, canonical rules, facts,
proof nodes, roots, tiers, intervals, the closure set, and the declared state,
pointwise, and proof hashes. `rheom::verify_certificate` verifies the proof DAG,
substitutions, tiers, intervals, canonical roots, and hashes without re-running
the closure. A tampered step fails even when the header is recomputed; a
different valid proof with matching hashes is an alternate certificate. A
reasoner answer without a certificate is not an answer; a reader answer carries
a page or event proof instead.

**Optimal perfection is role-relative.** A body does not define its own telos.
The contract is stated by the witnesses (the tests), by the callers, and by the
doc; the **role** is the function's place in that whole — `production`, `entry`,
or `oracle` (a **private** function called only from tests that compare it, by
an equality assertion, with the **public** implementation), with
`planned_deletion` and `frozen` as operator facts. A public function's test-only
caller set is not an oracle: public is API, and a name on the same line is not a
comparison. A
function is *perfect for its telos* when three conditions hold. **The order is the
telos's, not a global table**: what counts as a resource follows from what the
function is for (a pure lookup and a streaming pass are cheap in different
currencies), so a cheap realization in the wrong order is not perfect, and a
single global cost ladder is a convention the purpose does not endorse (the
engine's extractor declares one order per projection today; a telos-specific
order is a stated boundary, not a measured law). **The witnesses catch a break**: for every deliberate break of the realization
at least one witness fails, so a body that does nothing cannot be minimal by
being cheapest; a witness set that survives a revert proves nothing and is
refused by name. **The role permits it**: an oracle is never folded, a planned
deletion is never counted, an entry point and a public name are left alone.
The verdict is four-way: `canonical` (already minimal), `suboptimal` (a cheaper
realization passes the witnesses; name it), `oracle-refused` (the fold would
delete the witness; cite the definition and the test), and `unfounded` (no telos
is stated; `Unknown`, never "bad"). A refusal is a judgment, not a failure.

**A membrane is judged by the distinction its environment can observe.** The declared
return is the membrane's shape; the exact calls are the environment. A discriminating answer
(`bool`, `Option`, `Result`, `Ordering`) that reaches a condition, a binding, a match, or a test
assertion is `observed`; one that every call discards is `unobserved`; a fallible answer every
call unwraps is `collapsed`; a command or plain data is `data`; no exact caller is `absent` — a
gap, not a defect. A `use`/`pub use` is a name reference, not a use; a value passed to an outer
call or bound to a name is consumed. `unobserved` and `collapsed` are two-citation findings that
say the membrane and the environment disagree, never that the body is wrong. An answer the
environment cannot act on is not a decision. Falsifier: a membrane whose answer is read is
`unobserved`, one whose every use is a bare statement is `observed`, a re-export counts as a
call, or a test assertion fails to observe.

**The surface is the program's telos; the function membrane is its local case.**
A program's surface is the interaction grammar its environment can invoke — CLI
verbs and flags, HTTP methods and paths, public API signatures, game inputs. The
declared grammar is a **promise**; the dispatch and handlers are the
**realization**; a realization that only refuses is a **tombstone**, maintained
surface rather than a hidden command. Binding the two yields `coherent`,
`promised-only`, `hidden`, `contradicted`, `inert`, and `duplicate`; each
finding is a two-citation receipt: a promise plus a refusal is `contradicted`,
a repeated promise or realization is `duplicate`, and a key bound to an
undeclared target is `inert`. The interior
is essential only when some promise's behavior observes it: reference
reachability (and LSP dead code) is the floor, not the judgment. Condensation
removes the unobserved interior; healing a promise or a contradiction is a
membrane change that needs the authored authority. A **binding** is a promise edge too: a
key the interior declares must resolve to a defined target and be observed by an
effect; a nil target or an unread value is `inert`. A hidden marker (`Hidden`,
`#[doc(hidden)]`, a route annotation) is adapter syntax: it makes the absence a
maintained refusal, not a finding. Falsifier: a promised interaction with no
behavior passes, a realized interaction with no promise is not named, a tombstone
is called hidden, a hidden marker is reported as a leak, or an interior component
whose effect a promise observes is removed.

The **partition** is the universal metric: every function row carries a status
and a citation — `judged`, `independent`, `echo`, `contradicted`,
`oracle-refused`, `refused`, `silent` — and `judged` is one class, not the
target. A row is never silently omitted, and a silent row is a stated gap. The
four-way discernment is gated on a labelled corpus at precision 1.00, and that
corpus **grows by the mislabels it finds, never by confirmations it adds**: a
corpus that can only agree is not a test of the judge. The role law is mechanical: a test-only caller set whose calls name a production
implementation is an oracle, so the fold is refused by name with both sides
cited. The same shape judges a document: the shortest text that keeps every
claim, where every removed sentence is derived from the ones kept.

**Reader answers.** A profile answer carries a provenance proof (page, quote)
and a support obligation (role binding, polarity, attribution, modality).
`ask --answer-cert FILE` writes an `answer 1` JSON certificate: question,
source and profile hashes, rows with page/quote/support, absence and rejected
reasons, gate status, and a body hash. `check-answer FILE --source DOC --profile
DIR` verifies the hashes, each quote as the attested sentence or first mention,
and each row's support against the source and profile without rerunning the
reader. The certificate is profile-only; discovery rows carry the lower support
tier (`supported`, `provenance`, `unknown`) and a discovery certificate must not
pretend to the profile tier. A certificate does not prove relevance: a supported
quote can still fail to answer the question.

## 13. Falsifiers

The project is revised or rejected if any of these fails:

1. The gold closure differs by one atom.
2. Compaction changes pointwise truth, drops a span, or drops a rule without a
   proven substitution.
3. A term merge changes a gold answer, depends on merge order, or merges a
   predicate/arity/variable/negated atom.
4. A fact or rule exists without a span.
5. A lawful state change is reported as a contradiction.
6. A program outside the function-free fragment is accepted and hangs.
7. A certificate does not verify, or a tampered one passes.
8. Retraction changes an unrelated predicate or disagrees with a rebuild.
9. Two runs differ in output or hashes.
10. A geometric bridge is slower and not simpler than the numeric baseline.
11. Repeating a claim changes its tier, answer, or proof shape.
12. A performance claim lacks machine, corpus size, percentile, and gate.
13. Translator accuracy is reported without separating translator and engine.
14. A clause outside the fragment is coerced instead of refused.
15. A branch mutates the base or labels a branch fact `Observed`.
16. A retrieval candidate is treated as truth without table confirmation.
17. A plugin context names another plugin crate; a plugin splits the prompt; a
    new step kind edits the driver; a verifier is registered outside the plugin
    host.
18. A missing sandbox runs commands without `--allow-unsandboxed`.
19. A profile row is `supported` while a role is absent, the cue is negated, or
    the event is reported or conditional; a discovery row claims `supported`
    from provenance alone.
20. `check-answer` accepts a resealed support swap or a quote that is not the
    attested sentence; an answer certificate claims a source it did not read.
21. An equational rewrite fires without its Datalog side-condition obligations
    proved, or its extracted `Explain` proof fails offline verification.
22. An anti-unification candidate upgrades an unattested open-world prose
    generalization to `Observed`, deletes a sentence without finite-domain
    invariance, or factors code with $\Delta R_{\text{dist}} \le 0$.
23. A behavioral code rewrite or higher-law refactoring is accepted when any
    seeded behavioral mutant survives its test oracle (`UnknownWeakOracle` must
    refuse).
24. An abductive counterfactual inquiry mutates the base complex, produces a
    contradicting $\Delta$, or upgrades an unverified hypothesis above
    `Hypothesized`.

## 14. Non-goals

Full natural-language understanding; defaults and "usually"; aggregates in
rules; unbounded recursive function symbols; undecidable first-order equality;
negative heads; distributed evaluation; GPU; mmap/zero-copy; a REPL; ZX
diagrams; persistent homology; multi-user; ungrounded prose generation; a
generic `Complex` trait; full temporal logic; a presheaf layer; a second GA
stack; Prolog or an external opaque `egg`/SMT runtime in the default answer
path; an LLM or neural model in the core. Bounded algebraic `CoreIR` terms,
native proof-producing congruence closure, Plotkin anti-unification, and
`BranchView` abduction are **in-scope** v0.2 extensions (`S0`–`S5` in
`tasks.md`); every other item waits for a measured consumer.

## 15. Relationship to dzog3d

The one algebra is a read-only path dependency:

```toml
rheo-algebra = { path = "../dzog3d/crates/rheo-algebra", default-features = false }
```

`rheo-algebra` supplies the fixed-layout algebra, `Adjacency`, `CsrMatrix`,
`Idempotent`, `Pga3`, `Cl4_0`, and `FiniteGroupoid`. This project does not
depend on `rheo-dzog`, the renderer, `wgpu`, or `bevy`, and it does not modify
the graphics workspace. A needed algebra change is proposed and measured in
`dzog3d` first.

The testing method is [`testing.md`](./testing.md). The inherited ontology is
[`philosophy.md`](./philosophy.md). The measured corpus, gate, and open work
live in [`tasks.md`](../tasks.md).
