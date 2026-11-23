# Rheo-Reason Whitepaper: One Complex, Two Projections, One Ledger

**Status:** v0.1 design and measured baseline (2026-11-21; R4.2, R6.1, R6.2 deterministic gate + model proposer, R2, and R3.2 (lazy view + shared assumption pages) met; predicate-local rederive, sort-aware alias rejection, real-text HTML5 paraphrase, stratified negation, declared-sort validation, quoted constants, source-line schema errors, explicit closure, canonical proof roots, hypothesis/prediction labels, scope composition, translator admission, the argument corpus, the Dzogchen Introduction corpus (distinctions, continuum, two stages, outer/inner tantras, three inner tantras, Mengagde trainings, five paths, and lexicon ablation), the 20-program R0 gold corpus, and parser-refusal coverage met). This is the authoritative
design for the `rheo-reason` engine. The `rheo-llm` binary is its translator and
interface; both share this ledger. The current code implements the measured
R0–R7 baseline; the gates and open items live in [`tasks.md`](../tasks.md).

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains.

**Status at a glance.**

| Area | Status |
|---|---|
| Path dependency on `rheo-algebra` | Implemented |
| `.rhl` parser: sorts, predicates, facts, rules, queries | Implemented (R0 done) |
| Mandatory spans, strong negation in facts, stratified NAF, range restriction | Implemented |
| Declared-sort validation | Implemented; closed sort vocabulary when declared; constant/variable consistency |
| Quoted constants | Implemented; `\\`, `\"`, `\n`, `\r`, `\t` escapes; canonical quoted keys |
| Schema errors | Source-line tracked for undeclared predicate/sort, arity, and unsafe negation |
| R0 gold corpus | 20 programs, **28 queries**: 7 observed, 9 inferred, 1 hypothesized, 1 hypothetical, 9 unknown, 1 contradiction |
| Parser refusals | **57** cases over **53** `ParseError` sites; line and message asserted; count tripwire |
| Stratified negation-as-failure | Implemented; **explicit `closed pred/arity.`**; negative cycles refused; lower-stratum absence; `.rheom` v3 checker |
| Proof DAG, tiers, canonical roots, CLI | Implemented (R1 scaffold); all distinct rule supports retained; root selected by tier then structural hash |
| `valid ... .. ...` intervals and `--as-of` | Implemented |
| `audit` command: proof verify + interval-overlap contradictions | Implemented |
| Semi-naive closure + predicate/argument index | Implemented |
| Dense two-body join | 1k **12–19 ms**, 10k **112–130 ms** (test profile) |
| Canonical compaction: alpha rules, body order, exact duplicates | Implemented |
| Entity merge: term aliases, union-find, deterministic representative | Implemented; sort-aware alias gate |
| General rule subsumption with a proven substitution | Implemented |
| Unit propagation | Implemented (R2); ground observed guards; **9.10×** join-node reduction, pointwise equal |
| Open-query table path | Implemented (`Knowledge::query`) |
| Lazy/SLG solver | Measured R4.1; lazy deleted, table retained |
| Geometric PGA bridge | **Falsified and deleted (R5)** |
| `.rheom` certificate round-trip | Implemented (R7); byte-identical, tamper-tested |
| `check` / `--json` / `--proof` | Implemented (R7) |
| Retraction: observed support removal, over-delete, predicate-local rederive | Implemented (R3.1); 100×10k p95 **23–27 ms across runs**; state/pointwise/proof equal a full rebuild |
| Counterfactual branches: Hypothesized seeds, base untouched | Implemented (snapshot + lazy `BranchView` + shared assumption pages) |
| Counterfactual audit demo | Implemented end-to-end; `branch`, `retract --audit`, `audit`, `check` |
| Persistent branch page sharing | **Implemented for positive assumptions** (R3.2b); retraction and negation stay on the snapshot |
| Translator contract and gold corpus | Baseline + held-out split (R6.1) + definitional gate and local-model proposer (R6.2) |
| Translator (closed lexicon, 300 records) | **P = R = F1 = 1.0000**; 97/97 refusals; 308/308 spans |
| Translator (held-out, 287 records) | **P = R = F1 = 1.0000** on 70 covered atoms; 57/57 refusals; 70/70 spans; engine 55/55 |
| Translator (R6.2 definitional gate, 12 uncovered) | **12/12** proposals accepted; exact **12/12**, P=R=F1=1.0000; 5/5 undefined refusals; 106/106 spans; gate P/R 1.0000 |
| Translator (R6.2 model proposer, same 12) | **12/12** proposals; gate 12/12 accepted, 0 false; exact **12/12**; full held-out 68/68 positives, 45/45 refusals |
| Translator admission | Candidates `Hypothesized` with `Lexicon` or `Definitional` basis; gate obligation; admitted clauses `Observed`; 4/4 tests |
| Argument seed corpus | **32 facts + 3 rules + 21 queries**; **37-record** translator gold, P=R=F1=1.0000, 32/32 spans; section split dev 19/19, held-out 13/13; end-to-end 21/21 |
| Dzogchen Introduction corpus | **46 facts + 3 rules + 21 queries** over PDF pp. 14–17; **51-record** translator gold, P=R=F1=1.0000, 46/46 spans; page split 31/31 and 15/15; end-to-end 21/21 |
| Dzogchen continuum / two stages | **47 facts + 3 rules + 22 queries** over PDF pp. 17–19; **52-record** translator gold, P=R=F1=1.0000, 47/47 spans and basis; page split 35/35 and 12/12; end-to-end 22/22 |
| Dzogchen outer/inner tantras | **44 facts + 3 rules + 22 queries** over PDF pp. 19–23; **49-record** translator gold, P=R=F1=1.0000, 44/44 spans and basis; page split 10/10 and 34/34; end-to-end 22/22 |
| Dzogchen three inner tantras | **45 facts + 3 rules + 22 queries** over PDF pp. 23–26; **50-record** translator gold, P=R=F1=1.0000, 45/45 spans and basis; page split 42/42 and 3/3; end-to-end 22/22 |
| Dzogchen Mengagde trainings | **39 facts + 3 rules + 22 queries** over PDF pp. 45–46; **44-record** translator gold, P=R=F1=1.0000, 39/39 spans and basis; page split 27/27 and 12/12; end-to-end 22/22 |
| Dzogchen five paths | **47 facts + 3 rules + 22 queries** over PDF pp. 50–51; **52-record** translator gold, P=R=F1=1.0000, 47/47 spans and basis; page split 39/39 and 8/8; end-to-end 22/22 |
| Scope composition | **300 declared facts, 21 raw rules, 3 canonical rules, 0 contradictions**; strict `asserts ∧ scopes ∧ holds` removes **70** false projections (509 → 439 facts); **2 framing** claims remain unscoped, **39** formerly missing claims are held |
| Proof-to-text | `realize` emits one sentence only from a proven atom, a lexicon phrase, and the proof span; missing phrase/span refuses; `Unknown` is silent; 2 tests |
| Death boundary | **6 facts + 1 rule + 6 queries** over PDF pp. 53–55; `alive` ends at `dz:p54`, `liberated` begins, `freed` inherits the interval; 0 contradictions; certificate verifies |
| Rust ownership probe | **31 facts + 8 rules + 13 snippets** over Rust Book pp. 84–206; **13/13** rustc agreement (8 dev, 5 held-out), **39/39** spans, **7/7** cited rejections; 0 per-snippet rules |
| Rust boundary | **20 facts + 9 rules + 7 adversarial snippets**; **7/7** rustc agreement (4 accept, 3 reject), **29/29** spans; one new general rule, 0 per-snippet rules |
| Voice coverage | **95/95** proven answers speak with a proof root and page span; **36/36** unknown answers stay silent across six slices; Rust **20/20** public verdicts speak |
| FizzBuzz logic | Naive **dead 15 branch**; flat reorder **47** checks, nested **30**, both correct; **15/15** residue equivalence |
| Table optimizer | Proof-carrying search over pure finite tables; FizzBuzz **30** checks, access **30** on 4 conditions; incomplete and bounded inputs refuse |
| Fold/unfold | Read-only rule-schema fold view; Rust **8** folds/**21** nodes, **1280** vs **4201** render bytes; 10k chain **9999** instances in **1.8 ms**; cuts verify |
| Two-domain composition | Rust + Dzogchen: **331 declared facts, 490 total, 11 canonical rules, 0 contradictions, 0 cross-derivations** |
| Dzogchen lexicon ablation | Remove five values: **11 affected refuse**, **33 unaffected exact**, 5 original refusals, 0 false accepts; restored baseline 49/49 |
| Dzogchen withheld vocabulary | **5/5** recovered through the attested gate, **4/4** unattested refused, 0 false accepts, no-gate control **5/5** refused |
| Unit propagation, 35-rule fixture | join nodes **19,283 → 2,119 (9.10×)**; body literals **165 → 33**; pointwise/state equal; 67/67 proof steps; no tier upgrade |
| Branch view, 100 held branches | **1.84 GiB → 4 KB** live overhead; **0.18 µs**/view; 100/100 unaffected queries; one materialization **20.9 MB / 72.8 ms**; state/proof equal to the snapshot |
| Affected branches, 100 held | snapshot **1.946 GB**, peak **1.99 GB**, **90.41 ms**/branch; shared **0–16 KB**, peak **49.3 MB**, creation **0.109 µs**, first query **5.632 µs**; state/pointwise/proof equal |
| Engine on oracle clauses | **285/285** unique clauses `Observed`; derived rule `Inferred` |
| Release benchmark, 10k two-hop | parse **6.1–9.1 ms**, closure **100.6–119.0 ms**, open p95 **359–474 ns**, point p95 **554–702 ns** |
| 10k retrieval/RSS | table selective p95 **0.36–1.15 µs**, broad **8.7–10.0 ms**, **47.7–48.1 MB**; R4.2 met; lazy deleted; BM25/BFS lab-only |

**Layer order (2026-11-21).** The exact symbol and ledger foundation is complete
through R7. The **encoding** layer is complete: R4.2 reaches **46.9–47.4 MB**
memory-only and **47.7–48.1 MB** with the broad query/truth harness at 10k, with
state/pointwise/proof hashes, `.rheom` bytes, and query p95 unchanged. It is an
encoding of the same complex, not an entity registry. The **evidence** layer is
met: R6.1 held-out translator metrics, with the closed 300-record lexicon kept
as a regression contract, plus the R6.2 deterministic gate and local-model
proposer (**12/12** previously uncovered records each, 5/5 undefined refusals). The **form** layer is met: R2 unit propagation lifts
132 ground observed guards from 35 rules and cuts join nodes **19,283 → 2,119
(9.10×)** at equal pointwise and state hashes; the real-text HTML5 paraphrase
corpus preserves state/pointwise under compaction. **Order** is met. `BranchView` holds 100
branches for **4 KB** instead of **1.84 GiB**, at identical state and proof
hashes. R3.2b adds shared assumption pages: 100 affected branches cost
**0–16 KB** live and **49.3 MB** peak instead of **1.946 GB / 1.99 GB**, with
creation **90.41 ms → 0.109 µs** and the first affected query at **5.632 µs**;
state, pointwise, and proof hashes equal a full rebuild. Retraction and
stratified negation stay on the snapshot. The **argument corpus** is met:
**32 facts + 3 rules + 21 queries**, a **37-record** translator gold at
P=R=F1=1.0000, and end-to-end **21/21**; the scope-composition gate adds
**300 declared facts, 3 canonical rules, 0 contradictions, 0 leaks**. The **Dzogchen Introduction** is
measured over PDF pages 14–26: the distinctions slice is engine **21/21**,
translator **46/46** exact, page split **31/31** and **15/15**; the continuum /
two-stages slice is engine **22/22**, translator **47/47** exact, page split
**35/35** and **12/12**; the outer/inner tantras slice is engine **22/22**,
translator **44/44** exact, page split **10/10** and **34/34**; the three inner
tantras slice is engine **22/22**, translator **45/45** exact, page split
**42/42** and **3/3**; the Mengagde trainings slice on pages 45–46 is engine
**22/22**, translator **39/39** exact, page split **27/27** and **12/12**; the
five-paths slice on pages 50–51 is engine **22/22**, translator **47/47** exact,
page split **39/39** and **8/8**. The six end-to-end results are **21/21**,
**22/22**, **22/22**, **22/22**, **22/22**, and **22/22**. The lexicon-ablation gate additionally refuses the 11 records
affected by five missing values while keeping the 33 unaffected records exact.
The remaining chapters and the full 245-page OCR are the next window. A model must
then beat the deterministic proposer on a harder split, not match it. No new projection or
retrieval path enters the default without a measured win. The argument is in
[`brainstorming/2026-11-21-layer-plan.md`](./brainstorming/2026-11-21-layer-plan.md).

---

## 1. Purpose and boundary

`rheo-reason` is an exact, provenance-native engine over discourse. `rheo-llm`
is its interface: it turns a book, manual, or notes into a canonical complex of
facts and rules, answers multi-hop queries with a checkable proof and source
spans, and returns `Unknown` when the premises are missing.

It is **not** a neural language model. It has no learned weights and no
next-token distribution. A separate translator may convert surface text into
the `.rhl` fragment; that translator is measured independently.

The **voice** is a projection, not a generator: a sentence may be emitted only
from a proven atom, a lexicon phrase, and a source span. The model may propose;
the gate admits; the proof speaks. A fluent sentence with no proof is a bug, not
a feature. `src/realize.rs` implements this as
`realize(lexicon, knowledge, atom, root) -> Sentence | RealizeError`; a missing
phrase or span refuses, and `Unknown`/contradiction produce no sentence. The CLI
surface is `rheo-llm <file> --say --lexicon <path> -p "<query>"`. Grounding is tested at **admission**, not at
realization: a formatter over a closed proof is grounded by construction, while
the real risk enters when an untrusted proposer reads unseen prose. The next
hard gate is therefore model-proposed clauses on raw OCR under a source-attested
gate, with adversarial scope and polarity probes.

It is also not a chatbot, a prose generator, a Prolog replacement, a physics
simulation, a second renderer, or a second geometric algebra. It is a small
exact reasoner whose value is the proof and the provenance, not the fluency.

The project is separate from the graphics engine:

- it lives at `implicate_order/rheo-llm` (the package is `rheo-reason`);
- it consumes `../dzog3d/crates/rheo-algebra` **by path**, read-only;
- it does not depend on `rheo-dzog`, `rheo-dzog-render`, `wgpu`, or `bevy`;
- no change here may require a change in `dzog3d`. If the shared algebra must
  grow, the change is proposed and measured in `dzog3d` first.

The unity with the renderer is **the algebra and the provenance law**, not a
shared runtime complex. The renderer's `HolonComplex` and the reasoner's
discourse complex are two instantiations of one design: regions, contact,
provenance, and one resolution order.

---

## 2. Diagnosis

A neural LLM stores what it was told and what it guessed in the same weights.
There is no causal boundary between an observed sentence and a fluent
completion. Retrieval-augmented generation adds surface similarity, not a
contradiction algebra: "A caused B" and "B caused A" are close in embedding
space and opposite in logic.

Classical Prolog is not the answer either, but the usual critique is a
strawman. Tabling (SLG) handles cyclic search; Datalog's semi-naive evaluation
handles termination; CLP(R) handles continuous constraints. The missing pieces
are:

1. **provenance-native retraction** — removing a premise must remove exactly
   the facts that depended on it;
2. **canonical compaction** — duplicate and subsumed clauses must collapse
   without changing the closure;
3. **a checkable proof** — every answer is a certificate, not a trace of
   prose;
4. **an honest abstention** — a missing premise is named, not filled in.

`rheo-reason` is built around those four, not around a new syntax for its own
sake.

---

## 3. One complex

```text
C = (T, F, R, ∂)

T : terms             0-cells   typed constants; canonical ids
F : facts             1-cells   oriented, signed, interval-labelled
R : rule applications 2-cells   premises -> conclusion; rule id, bindings, spans
∂ : boundary          proof DAG premises and conclusion of each application
```

| Element | Meaning | Code |
|---|---|---|
| `Term` | A typed constant or a `?variable`. | `syntax::Term` |
| `Span` | A source label plus its first-appearance order. | `syntax::Span` |
| `Interval` | `[start, end)` over the span order; open end for "onward". | `syntax::Interval` |
| `Atom` | Predicate, argument terms, and sign. | `syntax::Atom` |
| `GroundAtom` | Canonical content id: `pred(arg,arg)` or `!pred(...)`. | `canonical::GroundAtom` |
| `FactSupport` | Tier, source spans, and validity intervals. | `complex::FactSupport` |
| `ProofNode` | Atom, support (fact or rule application), interval. | `proof::ProofNode` |
| `Pointwise closure` | Valid-atom set at every interval boundary. | `Complex::pointwise_hash` |
| `Answer` | `Proven`, `Unknown`, or `Contradiction`. | `reason::Answer` |

A **fact** is an oriented distinction between terms. Its **negation** is the
same distinction with reversed orientation. A **rule application** is a proof
node (a hyperedge) whose boundary is its premises and its conclusion. A
**proof** is a sub-DAG whose boundary is the query and the asserted facts. A
**contradiction** is a fact and its negation on the same interval; the two
proof DAGs are the certificate.

The **discourse circuit** is the span-ordered sequence of clauses. The **proof
DAG** is its dependency closure. They are two readings of one `State`; there is
no separate circuit structure, knowledge graph, and trace.

---

## 4. Two projections

```text
Q = 0   symbolic projection   incidence/exterior algebra on the term complex
        negation = orientation; proof = chain; compaction = canonical id
Q = g   geometric projection  Cl(V, g) / PGA over region/frame vectors
        constraint = subspace; meet = ∧; join = ∨; transport = rotor
```

The metric is the projection. The symbolic stratum is the degenerate case
(`v² = 0`), where distinctions are formal and nothing is measured. The geometric
stratum is the case where the scene supplies a metric over region/frame vectors.
Both are Clifford constructions, over different data; neither is a second
ontology.

The default engine is `Q = 0`. Its implementation is an incidence complex over
integer ids and bitsets, not a multivector: the Clifford reading is the
justification, not a runtime cost. The geometric stratum is a **research
projection**, not the foundation. The first R5 bridge was measured and deleted
(§9): parity and rotor associativity passed, but PGA was 2.2× slower for
`inside` and about 268× slower for 20k transports, with no simplicity win. No
geometric type is on the default path.

What this forbids, by construction:

- no spider fusion on propositions — copy/merge applies to terms;
- no groupoid composition for entailment — proofs are a directed DAG;
- no PGA meet/join for syntactic unification — that is a separate stratum;
- no Clifford type on the default path.

---

## 5. The fragment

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

Rules:

- **Function-free.** Constants and `?variables` only. Nested terms make the
  Herbrand universe infinite and termination undecidable; reify events instead
  (`event(e1, sign, alice, treaty)`).
- **Range-restricted.** Every head variable appears in a positive body literal.
- **Quoted constants.** A double-quoted string is one constant, with `\\`, `\"`,
  `\n`, `\r`, and `\t` escapes. An unterminated quote, unknown escape, empty
  string, or trailing text is refused. Canonical keys quote every constant that
  is not a plain identifier, so commas and quotes cannot make a key ambiguous;
  the `.rheom` tokenizer keeps a quoted atom in one field.
- **Schema errors carry source lines.** Facts, valids, aliases, rules, predicate
  declarations, and queries store their physical line. Undeclared predicates,
  undeclared sorts, arity mismatches, unsafe negation, and range errors report
  the owning clause. `.rheom` is a proof snapshot and has no source lines.
- **Refusals are gated.** Every `ParseError` site has a case in
  `tests/parse_refusals.rs` — **57** cases over **53** sites, each asserting the
  physical line and a message substring. A count tripwire fails when a new
  error site lacks a case. Evaluation refusals such as a negative cycle are
  separate and live in `tests/negation.rs`.
- **Declared sorts.** If any `sort` line is present, every predicate argument
  sort must be declared. A constant is used in exactly one sort across facts,
  assumptions, valids, rules, and queries; a rule variable cannot cross sorts.
  A program with no `sort` lines uses predicate argument names as implicit
  sorts. The HTML5 category/content overlap uses one shared `value` sort; sorts
  are labels, not a disjoint runtime type lattice.
- **Strong negation in facts** (`!p(...)`) for explicit contradiction. **No
  negative heads.** Stratified negation-as-failure is allowed in bodies when the
  predicate dependency graph has no negative cycle **and** the predicate/arity
  is declared `closed`; a negative literal reads only completed lower strata.
  A strong negative fact (`!p(...)`) is explicit evidence and needs no closure.
- **No equality, no aggregates, no defaults** in v0.1. Aliases are a union-find
  over terms, not equality axioms. A count is not an aggregate: the query
  compiler may count admitted events and apply exact rational arithmetic to
  that count, but the number never enters a rule, a fact, or the ledger. The
  answer keeps the counted rows as its proof.
- **Aliases are term-level.** `alias @src("...") a b.` merges ground constants;
  predicates, arities, variables, and negated atoms are refused.
- **Every fact and rule has a span.** A clause without a span is refused.
- **A derived fact's interval is the intersection of its premises' intervals.**
  An empty intersection derives nothing.

Anything outside the fragment is a `Refusal`, not a guess. A refusal is not an
unknown: `Refused` means the question is malformed (negation, division by zero,
an ambiguous or unknown entity), `Unknown` means the question is well formed and
the ledger cannot settle it. Both exit non-zero; only `Unknown` is silence.

### Why Datalog

The fragment is Datalog-shaped because the project needs exact closure,
provenance, retraction, and a checkable proof. Prolog's SLD search and function
symbols give expressiveness the core cannot audit; `egg`'s equality saturation
preserves equality, not truth; ASP is the natural extension if defaults become
central. The comparison, the lab experiments, and the tooling gates are in
[`decisions/0001-logic-and-tooling.md`](./decisions/0001-logic-and-tooling.md).

The one GA layer is `rheo-algebra`. Do not add a second `clifford` or `nalgebra`
stack; a missing operation is proposed upstream in `dzog3d` first.

### Translator contract

The translator is a separate, measured stage. Its interface is:

```text
translate(schema, lexicon, subject, text, span)
    -> Clauses | Ambiguous(options) | Refusal(span, reason)
```

It never asserts a clause without a span and never guesses. The validator
rejects undeclared predicates, arity mismatches, unbound head variables, nested
terms, negated bodies, and non-ground facts/queries. The translator's precision
and recall are measured on a sentence-level gold set; the engine's closure and
answer accuracy are measured on oracle clauses. End-to-end accuracy is the
product of the two, and both are reported. A refusal is a result, not a
failure.

**Predicate names are schema-defined.** A definition is a rule/fact with a
span; the book's own wording is the authority. A paraphrase maps to the same
predicate only when the definition matches; a different definition needs a
different predicate. If a relation is absent or ambiguous, the translator
refuses and the engine returns `Unknown` with the missing predicate. It never
falls back to string similarity or embeddings. See
[`decisions/0002-schema-and-lexicon.md`](./decisions/0002-schema-and-lexicon.md)
for the `<a>` containment example.

**Measured baseline (R6).** `tests/gold/html5-translator.gold` has **300
records** from the 89 non-void HTML5 element entries: 267 labeled book fields,
20 paraphrases, 3 subject/value holdouts, and 10 undefined terms. Of the book
fields, 180 translate and 87 refuse because the book's value has a qualifier the
schema cannot represent. The closed-lexicon baseline scores **P = R = F1 =
1.0000**, with **203/203** exact positive records, **97/97** correct refusals,
and **308/308** clauses citing the record span; all **300/300** basis quotes
resolve on the cited page when the local source is present. The engine proves
**285/285** unique oracle clauses as `Observed`, derives `interactive_element(a)`
as `Inferred`, and returns `Unknown` for an imaginary category. Under the direct
definition `violates(a,a)` is `Unknown`; under the transitive definition the
same query is `Inferred`. The end-to-end exact rate is **1.0000**. This is a
baseline on a closed schema, not evidence of open-domain translation. See
[`decisions/0005-translator-gold.md`](./decisions/0005-translator-gold.md).

**R6.1 held-out split.** The translator was scored on 58 dev / 31 held-out
element entries. Dev supplies **13** `(predicate, value)` constants; held-out
elements are schema constants, not training. The 287-record gold has 56 covered
records (70 atoms), 57 expected refusals (complex, uncovered vocabulary, and
undefined terms), 15 paraphrases, and 5 undefined terms. Results: **P = R = F1 =
1.0000**, exact **56/56**; refusals **57/57**, precision/recall **1.0000**, no
false accepts; spans **70/70**; **15** paraphrase groups; definition
direct/transitive gives `Unknown`/`Inferred`; engine oracle **55/55**; end-to-end
**1.0000**. The lexicon is still closed; this tests new elements and held-out
vocabulary refusal, not arbitrary English. See
[`decisions/0009-heldout-translator.md`](./decisions/0009-heldout-translator.md).

**R6.2 deterministic definitional gate.** The exact lexicon is consulted
first. On a miss, a deterministic normalizer proposes a category/context
constant (`sectioning content` → `sectioning_content`; `where metadata or
phrasing content is expected` → `metadata_or_phrasing_content_expected`). The
proposal is accepted only if the **definitional gate** attests the same
`(predicate, constant)` in the source's definitional fields. The gate is a
generated 16-value TSV (12 categories, 4 contexts) with an element/page of
evidence; quoted/prose category fields and conditional fragments are excluded.
`content` remains closed because its fields contain structural prose, not named
constants.

On the 12 previously uncovered held-out records: **12/12** unknown atoms are
proposed and accepted; exact **12/12**, P = R = F1 = 1.0000; the 5 undefined
terms refuse; all **45/45** held-out refusals hold; **106/106** spans. Gate
precision and recall are **1.0000**. This is definitional attestation, not
similarity or a model vote.

A local `Qwen3VL-8B-Instruct` proposer (frozen fixture, temperature 0, seed 42,
prompt `html5-proposer-v2`) proposes the same 12 constants: **12/12** proposal
recall, **12/12** gate accepts, **0** false, **12/12** exact; the full held-out
split is **68/68** positives and **45/45** refusals. The deterministic proposer
remains the control. See
[`decisions/0012-definitional-gate.md`](./decisions/0012-definitional-gate.md)
and [`decisions/0013-model-proposer.md`](./decisions/0013-model-proposer.md).

**Translator admission.** A translator result is a claim before it is a clause.
A candidate carries its span and a basis:

```text
Translation = Clauses(Vec<Clause>) | Candidates(Vec<Clause>) | Ambiguous | Refusal
Clause      = { pred, args, span, tier, basis }
Basis       = Lexicon | Definitional { pred, constant, evidence }
```

`translate_candidates`, `translate_open_candidates`, and
`translate_with_proposer_candidates` return `Candidates`, every clause
`Hypothesized`. `admit` validates the predicate, arity, constants, and subject
against the schema/lexicon. A `Lexicon` candidate is exact evidence. A
`Definitional` candidate is admitted only when the gate attests the same
`(predicate, constant)` and supplies non-empty evidence; otherwise `admit`
refuses with `GateRefused` at the candidate's span. Admission promotes the
clause to `Observed`. Direct `translate`, `translate_open`, and
`translate_with_proposer` compose translation and admission, so their result
remains `Clauses`.

The gate is the proof obligation; the proposer, deterministic or model, is not
the authority. A rejected candidate leaves no fact. This is the translator's
version of the engine's rule: an inference is labelled, and a missing premise
abstains. Evidence: `tests/translator_admission.rs`, **4/4**; the current full
suite count is in [`tasks.md`](../tasks.md). See
[`decisions/0030-translator-admission.md`](./decisions/0030-translator-admission.md).

**Argument seed.** Scope qualifies the claim, not the argument. `scopes(argument,
scope)` says which scopes an argument ranges over; `holds(scope, claim)` says
the claim is true in that scope. The projection joins both:
`scoped_claim(a, c, s) :- asserts(a, c), scopes(a, s), holds(s, c)`. Without the
`holds` guard, a two-scope argument projects every asserted claim into both
scopes; the composition gate measured **109** such false projections at
classification and **70** after P0.1. A
provisional and a definitive claim therefore coexist without becoming a
contradiction. Refutation is explicit:
`refutes(argument, thesis)` plus `thesis_claim(thesis, claim)` derives
`refuted_claim(argument, claim)`; it never asserts `!claim`. Omission is
tested by absence: with no `empty(room)` fact, both `empty(room)` and
`!empty(room)` are `Unknown`.

The seed fixture is **32 facts + 3 rules + 21 queries** over one explicit
argument (`tests/gold/argument.rhl`, `tests/argument.rs`): **8 observed,
5 inferred, 8 unknown, 0 contradictions, 35/35 spans**. The translator gold
(`tests/gold/argument-translator.gold`, 37 records: 32 positive, 5 refusals)
admits all 32 positive clauses as `Observed` with `Lexicon` basis:
**P = R = F1 = 1.0000**, **32/32** exact, **5/5** refusals, zero false accepts,
**32/32** spans. The section split is dev **19/19** and held-out **13/13**, both
F1 **1.0000**. Rebuilding the engine program from the admitted clauses recovers
**21/21** answers. The split is by section, not withheld vocabulary; R6.1 remains
the vocabulary holdout. See
[`decisions/0031-argument-corpus.md`](./decisions/0031-argument-corpus.md).

The **composition gate** merges the argument seed and the six Dzogchen slices
into one namespaced complex: **300 declared facts, 21 raw rules, 3 canonical
rules, 0 contradictions**. The strict projection yields **439** facts (300
observed, 139 inferred); the old `asserts ∧ scopes` rule yields **509** (209
inferred), exactly **70** false projections. A claim proves in a scope only
when `holds(scope, claim)` is present, including across slices. Composition also
requires argument identity: a fixture-local `a` is not a global argument, so the
union namespaces it per slice. **Zero orphaned holds** remain: every held claim
is projected by an argument that declares its scope. **P0.1** added the 39
missing `holds` facts; **2 of 80** asserted claims remain unscoped, both framing
claims in `tests/gold/scope-coverage.tsv`. Partial scoping is legitimate, but a
missing fact is recorded, not forced into a fabricated scope.
See [`decisions/0041-scope-composition.md`](./decisions/0041-scope-composition.md).

The **death boundary** slice exercises state change on the discourse clock. On
PDF pages 53–55, `alive` and `mortal_body` hold over `dz:p53..dz:p54`;
`dissolves` holds at `dz:p54`; `liberated` and `intermediate` hold over
`dz:p54..dz:p55`; and `freed` inherits the liberation interval by rule. At
`dz:p53` the yogi is alive; at `dz:p54` `alive` is `Unknown` and `freed` is
`Inferred`; at `dz:p55` liberation has ended. The boundary is not a
contradiction, and the certificate carries the interval. See
[`decisions/0044-death-boundary.md`](./decisions/0044-death-boundary.md).

The **Rust ownership probe** is the second lawful domain. It encodes ten
principles from *The Rust Programming Language* in eight general rules:
one owner, moves invalidate, shared references do not own, one mutable XOR many
immutable borrows, outlives, and the corresponding errors. Thirteen snippets are
hand-lowered to facts; rustc is the external oracle. The engine agrees **13/13**
(8 dev, 5 held-out), with **39/39** spans and **7/7** cited rejection sentences.
No rule names a snippet. See
[`decisions/0045-rust-ownership-probe.md`](./decisions/0045-rust-ownership-probe.md).

The **Rust boundary** batch adds seven combinations the first rules did not see:
field borrows, `Copy`, non-lexical borrow ends, move-while-borrowed, and
return-local. With the original eight rules it scored **5/7**: the engine
accepted a move while a shared borrow was live (s14) and a field move while the
field was borrowed (s18). One general rule fixed both:

```text
rejected(?s, e_move_while_borrowed) :- moved_from(?s, ?b), borrow_live(?s, ?b).
```

The boundary is now **7/7** with **9 rules** and **29/29** spans; rustc agrees
on 4 accepts and 3 rejects. The rule count grew by one for seven combinations;
no rule names a snippet. See
[`decisions/0047-rust-boundary.md`](./decisions/0047-rust-boundary.md).

The **FizzBuzz** decision probe is a familiar Rust test with a real branch-order
bug. The naive order checks `%3` before `%15`, so the FizzBuzz branch is dead.
The obvious fix — `%15` first — is correct but costs **47** checks per 15
residues; nesting `%5` inside `%3` is correct and costs **30**. The engine proves
the dead branch, the 15/15 equivalence, and the check counts. This is hand-lowered
decision logic, not code rewriting. See
[`decisions/0050-fizzbuzz.md`](./decisions/0050-fizzbuzz.md).

The **decision-table optimizer** is implemented. It searches bounded ordered
lists and binary decision trees, keeps only candidates that agree on every class
and have no dead branch, and minimizes unit condition evaluations. FizzBuzz
returns a **30**-check tree with a verified proof; a 4-condition, 16-class access
table returns **30** checks with 282 candidates visited. Incomplete tables and
search-bound overflow refuse. The proof records every class, output, path, and
check count; `verify_decision` checks branch coverage. See
[`decisions/0051-decision-table-optimizer.md`](./decisions/0051-decision-table-optimizer.md).

Unit checks are a proxy, not wall-clock time; impure or incomplete inputs
refuse. The optimizer is the consumer that justifies a future parser, not a
replacement for one. The design argument is in
[`brainstorming/2026-11-21-decision-table-optimizer.md`](./brainstorming/2026-11-21-decision-table-optimizer.md).

A real Rust AST-to-facts lowering is **deferred**. It needs a parser or rustc
front-end, fields, `Copy`, liveness, macros, generics, traits, and unsafe — a
separate front-end, not a small layer. The trigger is a real user snippet
outside the fragment whose hand-lowered explanation is useful enough to justify
the cost. Until then, the hand-lowered probe is the measured artifact. See
[`decisions/0049-rust-lowering-deferred.md`](./decisions/0049-rust-lowering-deferred.md).

The **two-domain composition** merges Rust ownership and the Dzogchen corpus:
**331 declared facts, 490 total, 11 canonical rules, 0 contradictions, 0
cross-derivations**. Rust predicates and Dzogchen predicates stay disjoint; no
Dzogchen query derives a Rust error, and no Rust query derives a Dzogchen claim.
This is namespace isolation, not analogy. See
[`decisions/0046-two-domain-composition.md`](./decisions/0046-two-domain-composition.md).

The **fold/unfold projection** is read-only. Every `Support::Rule` node belongs
to exactly one canonical-rule fold; the fold records the schema, head predicate,
instance ids, substitutions, and spans. A cut selects roots by predicate or
query and includes the full premise closure. Rust ownership has **8** folds over
**21** rule nodes; the folded render is **1280** bytes versus **4201** ground
bytes (**3.28×** smaller). A 10k chain folds **9,999** instances in about
**1.8 ms**. The view changes no closure, hash, proof, or certificate. See
[`decisions/0052-fold-unfold-projection.md`](./decisions/0052-fold-unfold-projection.md).

The **proof-to-text** surface is deterministic: `asserts(a, c)` becomes “The
text asserts that …”, `holds(s, c)` becomes “In {scope}, …”, and
`scoped_claim` becomes “In {scope}, the text asserts that …”. The sentence
carries the proof root's span and tier. The claim phrase comes from the same
translation lexicon; no second word list. Eight proven queries are covered by
`tests/realize.rs`, plus a missing-phrase refusal and an `Unknown` silence. The
whole-corpus gate, `tests/voice_coverage.rs`, covers **95/95** proven answers
and **36/36** silent unknowns across six slices; every sentence has a proof
root and a `dz:p…` span. The Rust probes add **20/20** public verdicts
(10 accepted, 10 rejected) with `rust:p…` spans. See
[`decisions/0043-proof-to-text.md`](./decisions/0043-proof-to-text.md).

The **P1 gold** for model admission covers the signs of attainment and the death
process, PDF pages 53–54: **63 facts + 3 rules + 20 queries**, **9 observed, 6
inferred, 5 unknown, 0 contradictions, 66/66 page spans**. It is authored from
the page, not from model output, and carries the two probes a quote-only gate
misses: a Thregchod/Thodgal scope swap and the refuted basis/result identity.
The deterministic control is measured at **53/63** atoms (**recall 0.8413**,
precision 1.0000, zero false positives); it gets every claim, hold, scope, and
refutation but **0/7 support** and **0/3 entailment** edges. The frozen
Qwen3VL-8B proposer is measured at **15/63** atoms (recall **0.2381**, precision
1.0000, zero false positives): 28 proposals, 15 admitted, 13 rejected, and
**4/4** adversarial probes refused. The accepted program passes `rheom check`
at 15 facts / 15 proof nodes. There is **no recall gain over the control**, so
the model does not enter the default path. The gold is still the target; the
model arm is a measured negative. See
[`decisions/0042-dzogchen-death.md`](./decisions/0042-dzogchen-death.md).

The **Dzogchen Introduction** slice applies the same model to a real doctrinal
argument, *The Practice of Dzogchen*, Introduction, PDF pages 14–17 (printed
4–10). The engine oracle is **39 facts + 3 rules + 21 queries**: **10 observed,
6 inferred, 5 unknown, 0 contradictions, 42/42 page spans**. The translator gold
is **44 records** (39 positive, 5 refusals): P = R = F1 = **1.0000**, exact
**39/39**, refusals **5/5**, zero false accepts, **39/39** spans, and **39/39**
basis phrases resolve on their cited page when the local OCR is present. The page split
is dev **25/25** and held-out **14/14**, both F1 **1.0000**; the end-to-end
engine recovers **21/21**. The argument models the shared goal, the four
distinctions, cause/result indivisibility, the iron-into-gold refutation, and the
emptiness/appearances scope split. See
[`decisions/0032-dzogchen-introduction.md`](./decisions/0032-dzogchen-introduction.md).

The **continuum / two stages** slice continues the Introduction on PDF pages
17–19. Tantra is a continuum of basis, path, and result; the two stages are
essential to every tantra; the lower tantras lack the perfection stage and the
union of the two stages. The engine oracle is **39 facts + 3 rules + 22
queries**: **11 observed, 5 inferred, 6 unknown, 0 contradictions, 42/42 page
spans**. The translator gold is **44 records** (39 positive, 5 refusals):
P = R = F1 = **1.0000**, exact **39/39**, refusals **5/5**, zero false accepts,
**39/39** spans and **39/39** basis phrases. The page split is dev **27/27** and
held-out **12/12**, both F1 **1.0000**; the end-to-end engine recovers
**22/22**. See
[`decisions/0033-dzogchen-continuum.md`](./decisions/0033-dzogchen-continuum.md).

The **outer/inner tantras** slice covers PDF pages 19–23. Kriyayoga, Caryayoga,
and Yogatantra are the three outer tantras; outer tantras view the two truths
and meditate the two stages separately, while inner tantras view union and
meditate the stages in union. The engine oracle is **40 facts + 3 rules + 22
queries**: **9 observed, 6 inferred, 7 unknown, 0 contradictions, 43/43 page
spans**. The translator gold is **45 records** (40 positive, 5 refusals):
P = R = F1 = **1.0000**, exact **40/40**, refusals **5/5**, zero false accepts,
**40/40** spans and **40/40** basis phrases. The page split is dev **6/6** and
held-out **34/34**, both F1 **1.0000**; the end-to-end engine recovers
**22/22**. See
[`decisions/0034-dzogchen-outer-inner.md`](./decisions/0034-dzogchen-outer-inner.md).

The **three inner tantras** slice covers PDF pages 23–26. Mahayoga is the
development stage and gradual visualization; Anuyoga is the perfection stage
and instant contemplation; Atiyoga is the great perfection and view, with no
visualization. All three train on the two stages; the nine subdivisions are the
two stages of basis, path, and result. The engine oracle is **39 facts + 3
rules + 22 queries**: **11 observed, 5 inferred, 6 unknown, 0 contradictions,
42/42 page spans**. The translator gold is **44 records** (39 positive, 5
refusals): P = R = F1 = **1.0000**, exact **39/39**, refusals **5/5**, zero
false accepts, **39/39** spans and **39/39** basis phrases. The page split is
dev **36/36** and held-out **3/3**, both F1 **1.0000**; the end-to-end engine
recovers **22/22**. See
[`decisions/0038-dzogchen-inner-tantras.md`](./decisions/0038-dzogchen-inner-tantras.md).

The **Mengagde trainings** slice covers PDF pages 45–46. Mengagde has two
trainings: Thregchod trains on naked intrinsic awareness without relying on
appearances and liberates without effort; Thodgal relies on appearances of
clarity and liberates with effort. Thregchod is the essence of Dzogpa Chenpo
training; Thodgal is related to the Innermost Secret; both share naked
realization. The engine oracle is **33 facts + 3 rules + 22 queries**: **11
observed, 5 inferred, 6 unknown, 0 contradictions, 36/36 page spans**. The
translator gold is **38 records** (33 positive, 5 refusals): P = R = F1 =
**1.0000**, exact **33/33**, refusals **5/5**, zero false accepts, **33/33**
spans and **33/33** basis phrases. The page split is dev **22/22** and held-out
**11/11**, both F1 **1.0000**; the end-to-end engine recovers **22/22**. See
[`decisions/0039-dzogchen-mengagde-trainings.md`](./decisions/0039-dzogchen-mengagde-trainings.md).

The **five paths** slice covers PDF pages 50–51. Dzogpa Chenpo attains and
perfects the paths and stages; the five paths are completed in the instant
realization of intrinsic awareness. It does not despise virtuous activities:
those who say so slander the doctrine. Direct realization frees attachment and
anger, the six perfections arise naturally, and the effortless state is the path
of no more training. The engine oracle is **39 facts + 3 rules + 22 queries**:
**11 observed, 5 inferred, 6 unknown, 0 contradictions, 42/42 page spans**. The
translator gold is **44 records** (39 positive, 5 refusals): P = R = F1 =
**1.0000**, exact **39/39**, refusals **5/5**, zero false accepts, **39/39**
spans and **39/39** basis phrases. The page split is dev **31/31** and held-out
**8/8**, both F1 **1.0000**; the end-to-end engine recovers **22/22**. See
[`decisions/0040-dzogchen-paths.md`](./decisions/0040-dzogchen-paths.md).

The **lexicon ablation** gate removes five values from every predicate role in
the outer/inner lexicon. The 11 affected records refuse, the 33 unaffected
records stay exact with their spans, the 5 original refusals still refuse, and
the restored lexicon returns **49/49**. This proves a missing value refuses
instead of falling back to a nearby one. It is a safety gate, not a
held-out-vocabulary recovery gate; a Dzogchen definitional gate remains open.
See
[`decisions/0035-dzogchen-lexicon-ablation.md`](./decisions/0035-dzogchen-lexicon-ablation.md).

The **withheld-vocabulary** gate removes five source-only values from every
predicate role and recovers them through a source-attested gate. A deterministic
role-prefix proposer supplies candidates; the gate attests only the
`(predicate, constant)` rows. Recovery is **5/5** as `Definitional`/`Observed`,
**4/4** unattested probes refuse, and the no-gate control refuses **5/5**; no
false accepts. The proposer is a role-prefix normalization, not open-domain
induction. See
[`decisions/0037-dzogchen-withheld-vocabulary.md`](./decisions/0037-dzogchen-withheld-vocabulary.md).

### Why intervals

A narrative changes state. `unsigned(treaty)` and a later signing are not a
contradiction; they are two intervals. The clock is the discourse span order;
there is no wall time and no per-fact timer.

```text
fact  @src("ch2:p03") possess(bob, seal).                    % [ch2:p03, ∞)
valid unsigned(treaty) @src("ch1:p14") .. @src("ch4:p21").   % [ch1:p14, ch4:p21)
fact  @src("ch4:p21") signed(treaty).                        % [ch4:p21, ∞)
```

- A plain `fact` is valid from its span onward.
- A `valid` clause is valid on `[start, end)`. The start is inclusive; the end
  is the boundary where the next state begins.
- A query is evaluated at a span (`--as-of`). The default is after the
  discourse, so expired intervals are not visible.
- A derived fact's interval is the intersection of its premises' intervals. If
  the intersection is empty, nothing is derived.
- A contradiction is the same atom, on the same interval, with both signs. A
  point query checks both orientations at the query span.

For example, `sign(?a, ?d) :- possess(?a, seal), unsigned(?d)` derives
`sign(bob, treaty)` only on the intersection of `possess(bob, seal)` and
`unsigned(treaty)`. When `unsigned` expires at `ch4:p21`, the derived signing
expires with it; the later `signed` fact does not conflict.

This is the reasoner's "one clock": reading order. Diegetic time (`before`,
`after`) is a predicate in the geometric stratum, not a second clock.

### Compaction

Fact hash-consing is already the `Complex`: one atom/interval with a support
set, no duplicate rows. Rule compaction does only what is true by construction:

- alpha-renaming (variables are rule-local);
- body-order normalization (positive conjunction is commutative);
- exact duplicate body-literal removal (conjunction is idempotent);
- exact canonical-rule deduplication;
- **subsumption:** drop rule `S` when another rule `R` has a proven substitution
  `θ` with `head(R)θ = head(S)` and `body(R)θ ⊆ body(S)`. The subsumer keeps
  every source span of the dropped rule.

Rule compaction does not change the join. **Unit propagation** is a separate,
sound join plan; it is specified below.

**Interval nuance.** The subsumer's body is a subset, so its interval is a
**superset** of the subsumed rule's interval. Dropping `S` removes a narrower
derivation, so the exact interval-set `state_hash` can change. The **pointwise
truth closure** (`pointwise_hash`, the valid-atom set at every interval
boundary) is unchanged, and that is the subsumption gate. `state_hash` remains
the exact interval-state hash.

`pointwise_hash` is a **streaming region digest**. It sweeps interval
boundaries, maintains a commutative multiset digest (two atom hashes plus the
active count), and hashes a region only when that digest changes. It does not
scan every fact at every boundary; the old scan was quadratic and could exceed
tens of GB at 20k+ facts. The digest is a projection, like the tier order: a
deliberate truth change changes it, and redundant interval refinement does not.

**Gate (paraphrase corpus).** Pointwise closure identical with compaction on and
off: **fact 2.50×, rule 3.00×, body 3.33×, clause 2.52×**. The subsumption
fixture drops 1 of 2 rules, retains both spans, and has equal pointwise hashes
but different exact state hashes by design.

**Real-text HTML5 corpus.** `tests/gold/html5-paraphrase.rhl` restates the
`<a>` entry from pages 14–16 with body-order, alpha-renamed, duplicate-literal,
and duplicate-fact variants, plus two specific rules subsumed by the general
forms. Compaction on/off and base/paraphrase have equal `state_hash` and
`pointwise_hash`: **fact 1.38×, rule 2.67×, body 2.75×, clause 2.16×**, 2
subsumed rules. The fact ratio is below 2× because the real entry has only three
repeated facts; the synthetic hub/chain corpus remains the 2.50–3.33× fixture.
The measured numbers and fixtures live in [`tasks.md`](../tasks.md),
[`../tests/compaction.rs`](../tests/compaction.rs),
[`../tests/html5_compaction.rs`](../tests/html5_compaction.rs),
[`../tests/subsumption.rs`](../tests/subsumption.rs), and
[`decisions/0017-html5-paraphrase.md`](./decisions/0017-html5-paraphrase.md).

### Unit propagation

A body literal that is ground and supported by an `Observed` fact is a **guard**.
Its support is static for the whole closure, so the planner lifts it out of the
join, carries every `(interval, proof root)` as a fixed premise, and joins only
the residual literals. A rule whose body is entirely guards fires once, before
the delta loop, over the intersection of the guard intervals.

The boundary is provenance. An absent or `Inferred` ground literal is **not**
lifted: it may become true later, and dropping it from the join would make the
closure unsound. Guards are observed, so the head remains `Inferred`;
propagation never upgrades a tier.

Guards expand in body order. A single-interval guard narrows the existing
binding in place; a multi-interval guard forks one state per support interval.
`join_nodes` counts the materialized partial bindings, so the gate measures the
join, not merely the written body width.

**Gate (rule-heavy fixture).** 35 rules, 132 ground observed guards, 72 observed
facts, 67 derived facts: join body literals **165 → 33**; join nodes **19,283 →
2,119 (9.10×)**; pointwise and state hashes equal; 67/67 derived facts carry a
rule proof step citing their guards; no derived fact is `Observed`. The
reference path (`Propagation::Off`) is retained for the gate. A partially
guarded rule can choose a different premise order than the reference; the
canonical structural proof hash sorts premise hashes, so the proof hash stays
equal while the certificate remains valid. See
[`../tests/unit_propagation.rs`](../tests/unit_propagation.rs) and
[`decisions/0010-unit-propagation.md`](./decisions/0010-unit-propagation.md).

### Counterfactual branches

`assume @src("branch") ...` creates a **Hypothesized** seed. The library call
`Knowledge::branch(&BranchDelta)` clones the seeds and rules, applies branch
assumptions and retractions, and derives a new `Knowledge`; the base is never
mutated. A rule-derived fact is **Hypothetical** when any premise is a
hypothesis, **Predicted** when it depends on a forecast, **Inferred** when all
premises are observed/inferred, and **Observed** wins the join if the fact
already has observed support. A forecast is a claim about the actual world; a
branch assumption is not one.

The first slice is a functional snapshot: clone, apply the delta, rebuild. It is
copy-on-write in semantics, not persistent page sharing.

The lazy slice is `BranchView<'a>`. It borrows the immutable base, stores the
delta, and computes the transitive affected-predicate closure. An unaffected
query answers from the base without allocating a branch closure.

For **positive assumptions over positive rules**, an affected query uses shared
pages: the base keeps its fact and proof pages, and the branch stores only the
delta facts and appended proof nodes. Overlay node ids are virtual (base first,
then local), so a base premise and a branch premise resolve in one proof. The
matcher drives each rule join from the delta and resolves other literals through
the base or delta index. Answers, open queries, contradictions, state,
pointwise, and proof hashes merge the two. The base is borrowed immutably, so
shared pages cannot alias mutable state. The base closure and the overlay share
`Match`, `Guard`, `extend_match`, `unify`, and `match_body` in `src/join.rs`;
`BaseView` and `OverlayView` supply the facts and proof entries. The
1,732-answer differential test guards the shared kernel. `BranchView::materialize()`
still builds the full snapshot for callers that need one.

Retractions, negative assumptions, and stratified negation stay on the full
snapshot path: removal and absence repair need tombstones and rederivation,
which R3.2b does not attempt.

**Gate.** Branch state/pointwise/proof hashes equal a snapshot rebuild; the base
is unchanged; no branch-only fact is labelled Observed; a retraction matches a
rebuild. The view must answer an unaffected predicate from the base without
materializing, and must never answer an affected predicate from the base.

**Affected-all.** Three release runs, 100 held assumption branches on a
20,000-fact base:

| Mode | Live overhead | Peak RSS | Creation p50 | First affected query p50 |
|---|---:|---:|---:|---:|
| snapshot-affected | 1,946,080 KB | 1,992,108 KB | 90.41 ms | 4.821 µs |
| shared view-affected | **0–16 KB** | **49,332 KB** | **0.109 µs** | **5.632 µs** |

Peak RSS falls **40.4×**, creation **~829,000×**, and time to an affected answer
**~15,700×**. A warm affected lookup is 17% slower because it resolves the delta
first; it removes the 90 ms materialization that dominated the pattern. Every
run ends on state `cda4fa4be2fbf1b5`, proof `4b3fce4918b0e295`, **20,002** facts
and proof nodes. See
[`decisions/0024-shared-branch-pages.md`](./decisions/0024-shared-branch-pages.md)
and [`../tests/branch_shared.rs`](../tests/branch_shared.rs).

### Entity merge (term aliases)

An alias declares that two ground constants are the same term:

```prolog
alias @src("ch2:p01") bob robert.
```

Aliases range over **terms, never propositions**. The parser refuses a
parenthesized predicate, an arity, a variable, or a negated atom as an alias
term. It also infers each constant's model sorts from its occurrences in facts,
assumptions, valids, and rules, and refuses an alias whose constants are attested
only in **disjoint** sorts (`alias a ~ b` where `a` is an element and `b` is a
category). A constant with no model occurrence is allowed; an intersection is
allowed because the constant is already used in both sorts. Queries are excluded:
an observer must not make a valid model alias invalid.

The union-find builds connected components and picks the lexicographic minimum
as the representative, so the merge is idempotent, commutative, associative, and
independent of declaration order.

Constants are substituted before grounding facts, valid facts, rules, and
queries; variables are untouched. The alias declaration spans are retained and
printed by `audit`.

**Gate.** No-alias and self-alias state hashes are unchanged; an aliased
program has the same state hash as the directly canonical program; merge order
does not change the result; an alias cannot merge a predicate, arity, variable,
or negated atom. A disjoint-sort alias is refused at parse time with the alias
span and both sorts; same-sort aliases merge. Fixtures
`tests/gold/alias-cross-sort.rhl` and `alias-same-sort.rhl`; see
[`decisions/0016-sort-aware-aliases.md`](./decisions/0016-sort-aware-aliases.md).

---

## 6. The reasoner

**Closure.** The fragment is function-free, so the least fixpoint is finite.
The scaffold uses semi-naive delta evaluation with a predicate/argument index;
the delta atom drives each join, so the other atoms are bound-variable lookups.
The test profile measures **parse 9–18 ms, closure 38–50 ms, 10k shallow facts,
query p95 0.62–0.71 µs**. The dense two-body join measures **12–19 ms at 1k**
and **112–130 ms at 10k** (was 141 ms at 1k before the index/delta-first join). R1
assigns the least strata from the rule graph: a positive body edge requires
`stratum(head) >= stratum(body)`, a negative body edge requires
`stratum(head) > stratum(body)`, and a fixpoint that still grows is a negative
cycle and is refused. Evaluation runs strata in order; a negative literal holds
only when its positive atom has **no support** in the completed lower strata.
The derived interval is the positive premises' intersection; absence is global
to the processed complex, not a per-interval complement. This is sound and
conservative; interval-local NAF is future work.

**Explicit closure.** A negative body literal additionally requires
`closed predicate/arity.`. The declaration must name a declared predicate with
the same arity; duplicates are refused. An undeclared closure is a parse error
at the rule line. Strong negative facts and negative queries are explicit
evidence, not NAF, and need no closure. `.rheom` v3 carries the closure set and
the checker refuses a negative rule without it. This prevents an open corpus
from inferring a negative conclusion merely because a fact is missing.

**Gate (NAF).** `tests/negation.rs` covers fail-closed negation, lower-stratum
ordering, negative-cycle rejection, unsafe-variable rejection, retraction,
branching, and a `.rheom` certificate that checks the absence. `tests/closure.rs`
covers the closure declaration, refusal without it, strong negative facts, and a
tampered certificate. The parser requires at least one positive body literal and
a positive binding for every negative variable.

**R0 gold corpus.** Twenty hand-authored programs in `tests/gold/r0/` cover
observed facts, joins, recursion, cycles, intervals, contradictions, unknown
premises, negative facts, aliases, quoted constants, stratified negation,
assumptions, multi-sort programs, repeated variables, constant heads, and
two-support rules. Every program has a companion `.expected` file; the runner
checks query order, **28** answers, and every tier — **7 observed, 9 inferred,
1 hypothesized, 1 hypothetical, 9 unknown, 1 contradiction**.

**Query.** v0.1 answers a ground query by closure lookup and returns the stored
proof. Open atoms use `Knowledge::query`, an indexed scan of the **materialized
closure**: the closure is the table. See
[`decisions/0003-materialized-table.md`](./decisions/0003-materialized-table.md).
A query for a negative atom does not prove the positive atom; the two
orientations are separate.

**Errors.** Evaluation, retraction, query, and branch construction return
`EngineError` (`src/error.rs`): missing support, missing span, negative cycle,
closure divergence, non-ground rule, missing proof root, branch precondition,
query resolution, or an internal invariant. The parser keeps the separate
`ParseError`; the CLI converts `EngineError` to a message at the boundary.

**R4.1 retrieval.** A demand-driven top-down slice, BM25 over clause text, and
depth-2 BFS over the term graph were measured on 10k clauses. The table wins
selective p95 (**0.61–1.09 µs**) and broad p95 (**9.3–12.0 ms**) with recall
1.000. Lazy builds 5× faster (**21 ms vs 103–114 ms**) and uses ~3–5% less peak
RSS (**85.0 MB vs 87.6–89.9 MB**), but is 6–8× slower per query and has no proof
path; it was deleted. BM25/BFS are lab-only controls: mean recall **0.805/0.800**,
selective p95 **2.0–3.5 ms**. See
[`decisions/0007-retrieval-lazy-falsified.md`](./decisions/0007-retrieval-lazy-falsified.md).

**R4.2 compact encoding.** `Complex` indexes, `ProofGraph` nodes/roots, and
`SeedFact` share the canonical `Arc<GroundAtom>`; `evaluate_owned` moves the
consumed `Program` strings into seeds; span sources are `Arc<str>` interned by
the parser; `RootEntry` avoids a Vec for the common single interval. The 10k
table peaks at **46.9–47.4 MB** memory-only and **47.7–48.1 MB** with the broad query
and truth set (from 87.6–89.9 MB), with the same state/proof hashes,
byte-identical `.rheom` round-trips, selective p95 **0.36–1.15 µs**, and broad
**8.7–10.0 ms**. The 50 MB gate is met.

**Answer.**

```text
Answer = Proven { tier, certificate, spans }
       | Unknown { missing }
       | Contradiction { left, right }
```

`Unknown` is an outcome, not a fact label. A stale observed fact is still
observed.

The engine implements `Proven`, `Unknown`, `Contradiction`, intervals,
`--as-of`, `audit`, semi-naive closure, retraction, branches, a structural proof
DAG, and the R7 `check` verifier. The scaffold's `Unknown` names the missing
atom; naming the rules that would have used it is R1. Tabled query search was
measured in R4.1 and deleted; the table remains the path.

**Contradiction.** A point query returns `Contradiction` only when both
orientations are valid at the query span. The same atom at different intervals
is a state change, not a contradiction. An interval-overlap audit (does any
positive interval overlap a negative one?) is the next R1/R3 slice.

**Retraction.** `retract_atom` and `retract_span` remove observed support,
compute the affected predicates by forward dependency BFS over the proof DAG,
and retain every unaffected fact and proof node. Only rules whose head is in the
affected set run, to a local fixpoint; unaffected heads cannot depend on an
affected predicate, so their proofs remain valid. **100 retractions on 10k**
measure **p95 23–27 ms across runs** (from 36–41 ms), with state, pointwise, and proof
hashes equal to a from-scratch rebuild. The local path copies unaffected facts;
it does not share pages.

**Determinism.** Atoms and rules are content-addressed. Two runs on the same
input produce byte-identical output and the same `state_hash` and `proof_hash`.
Certificate roots are **canonical**. Every distinct rule support is retained;
when an atom/interval has several supports, the displayed root is chosen by
highest tier, then lowest structural node hash. The proof hash and the root
signature are insertion-order and rule-order independent. A numeric `NodeId` is
an address in one graph; the structural root signature is the stable identity.
The rule-order gate keeps facts fixed, because fact order is the discourse clock
and therefore changes the pointwise sequence by design. Span ordinals are a runtime
query index; state, pointwise, and proof hashes use the stable **source labels**,
so a retraction and a fresh rebuild with renumbered spans compare equal. The
proof hash is **structural**: each node is hashed from its atom, tier, interval
labels, span, rule, and the sorted hashes of its premises; the node hashes are
sorted before the final hash. Insertion order and node ids do not affect it, so a
predicate-local rederive and a full rebuild compare equal. FNV-1a is the current
hash and the `.rheom` snapshot hash. BLAKE3 is a later hardening decision, not an
R7 requirement.

The term co-occurrence graph (`Adjacency`) is a retrieval index over terms. It
is not a second knowledge graph and it carries no truth; the complex is the
authority. Its depth-2 BFS control was measured in R4.1 and is lab-only; it is
slower than the table on selective queries and returns no candidates for a
fully open query.

---

## 7. Provenance

The reasoner has five provenance labels:

```text
Tier = Observed | Inferred | Predicted | Hypothesized | Hypothetical
```

- `Observed`: stated in the source, with a span.
- `Inferred`: derived by a rule, with a certificate.
- `Predicted`: a forecast about the actual world.
- `Hypothesized`: a branch assumption.
- `Hypothetical`: a rule consequence under a hypothesis.

The join order is `Hypothesized < Hypothetical < Predicted < Inferred <
Observed`. A fact that is both hypothesized and inferred remains `Inferred`; a
branch does not downgrade base evidence.

`Tier` is a projection of the engine's richer `Origin` (which also has
`Mirrored`, `Relit`, `Hybrid`, `Imported`, `NewInstance`, `Unsupported`, and
`Unknown`). **`Origin` is not implemented in this crate today**; it is the
shared graphics-engine vocabulary that `Tier` will map onto when it moves into
`rheo-algebra`. The v0.1 ledger stores only `Tier`. The mapping is:

```text
Observed | Mirrored              -> Observed
Inferred | Relit | Hybrid        -> Inferred
Predicted                        -> Predicted
NewInstance | Hypothesized       -> Hypothesized
Hypothetical                     -> Hypothetical
Imported                         -> Observed (with the detailed label kept)
Unsupported | Unknown            -> no fact; the query abstains
```

`Stale` is residency, not provenance. It is separate from the tier, exactly as
`HolonResidency` is separate from `Origin` in the engine.

**Traceability is not veracity.** A misparse is still `Observed`: the text was
observed, but the clause may not mean what the text means. The guarantee is
that every assertion is attributed and every inference is checkable. The
translator's precision and recall are measured separately; the end-to-end
accuracy is the product of the two and both are reported.

### Semantic residues in v0.1

The review's collapsed distinctions and the translator boundary are resolved.
They remain named here so a passing gate cannot hide them:

1. **Absence is not denial — resolved.** Stratified negation-as-failure treats a
   missing lower-stratum atom as false only when the predicate/arity is declared
   `closed`. Strong negation in a fact (`!p(...)`) is explicit negative evidence
   and needs no closure. Undeclared NAF is refused. See
   [`decisions/0027-explicit-closure.md`](./decisions/0027-explicit-closure.md).
2. **Hypothesis is not prediction — resolved.** A branch assumption is
   `Hypothesized`; a rule consequence under it is `Hypothetical`; `Predicted` is
   reserved for a forecast about the actual world. See
   [`decisions/0029-hypothesis-labels.md`](./decisions/0029-hypothesis-labels.md).
3. **A proof is a relation, not one chosen root — resolved.** Every distinct
   rule support is kept. The displayed root is chosen by highest tier, then
   lowest structural node hash; rule order cannot change the projection. See
   [`decisions/0028-canonical-proof-roots.md`](./decisions/0028-canonical-proof-roots.md).
4. **A proposal is not a clause — resolved.** A translator candidate is
   `Hypothesized` with its span and basis; the definitional gate is its proof
   obligation; admission is the only path to `Observed`. See
   [`decisions/0030-translator-admission.md`](./decisions/0030-translator-admission.md).

These are semantic gates, not field rewrites. The review is
[`brainstorming/2026-11-21-logic-llm-review.md`](./brainstorming/2026-11-21-logic-llm-review.md).

**Form, not magnitude.** Repeating a claim five hundred times is one atom with
five hundred spans. The tier does not rise; the proof does not change; the
support set grows. A score never overrides an observed contradiction.

---

## 8. Proof certificates

A certificate is a deterministic `.rheom` snapshot of the closed model. The
format carries spans, aliases, seeds, canonical rules, facts, proof nodes, roots,
tiers, intervals, and the declared `state_hash`, `pointwise_hash`, and
`proof_hash`. The full line grammar is in
[`decisions/0006-rheom-format.md`](./decisions/0006-rheom-format.md).

```text
ProofNode {
  atom: GroundAtom,
  support: Fact(span) | Rule { rule, premises, span },
  interval: Interval,
  tier: Observed | Inferred | Predicted | Hypothesized | Hypothetical,
}
```

The R7 verifier `rheo-llm check <snapshot>` checks:

1. the proof DAG is topological, every premise exists, and every conclusion
   interval is contained in every premise interval;
2. each rule step matches the rule head and body under one consistent
   substitution, with a bijection between body literals and premises;
3. each fact node matches a seed, and its tier is the join of those seeds;
4. each rule-node tier is the proven consequence of its premise tiers:
   `Hypothetical` if any premise is a hypothesis, else `Predicted` if any is a
   forecast, else `Inferred`;
5. every complex interval has a root, and every atom is alias-canonical;
6. the declared state, pointwise, and proof hashes match the recomputed values.

A tampered step fails even when the header hashes are recomputed to match; a
different valid proof with matching hashes is accepted as an alternate
certificate. An answer without a certificate is not an answer. The proof DAG is
acyclic by construction: a premise is always added before the conclusion, so
structural verification is one pass.

**Interval containment.** A rule's conclusion interval must be a subset of
every premise's interval. If a premise is valid only on `[a, b)` and the
conclusion claims validity outside it, the certificate is invalid. This is the
temporal analogue of the acyclic check, and it is a standing gate for R3.

The snapshot is not a source dump: `check` does not re-run the closure or read
the book. It verifies the claimed ledger.

---

## 9. The geometric stratum (falsified experiment)

The first R5 bridge tried a small, closed set of geometric predicates:

```text
inside(point, plane)     left_of(a, b, point)     before(t1, t2)
occludes(observer, target, plane)                 distance(point, plane)
```

It stored planes as PGA grade-1 vectors, used `Pga3` rotors/translators for
transport, and compared against direct numeric formulas on the same inputs.

**Result: deleted.** Parity and associativity passed:

- every predicate matched the numeric baseline;
- rotor/translator transport was associative within `1e-4`;
- degenerate planes, lines, and rotors were refused.

The performance/simplicity gate failed:

| Measurement | PGA | Numeric | Result |
|---|---:|---:|---|
| `inside`, 100k points | **341 µs** | **158 µs** | 2.2× slower |
| transport, 20k planes | **10.70 ms** | **39.96 µs** | ~268× slower |

The PGA wrapper was not materially simpler than the direct formulas. The
feature was removed; the symbolic path never depended on it. `rheo-algebra`'s
`Pga3`/`Line3` remain available for a future case where spatial composition
beats a numeric baseline on a measured metric.

**Standing falsifier.** A geometric bridge that is slower and not simpler than
the numeric baseline is deleted, not kept as decoration.

---

## 10. CLI

v0.1:

```bash
./rheo-llm --help
./rheo-llm --version
./rheo-llm ask children-of-dune.pdf "who are the main characters and who died by the end?"
./rheo-llm -p "who was possessed?" children-of-dune.pdf   # routed to ask
./rheo-llm ask tests/gold/hiley-claims.rhl "what are the main claims?" --lexicon corpora/lexicon/hiley.lex
./rheo-llm examples/sign.rhl -p "sign(bob, treaty)"
./rheo-llm examples/sign.rhl --stats
./rheo-llm examples/contradiction.rhl
./rheo-llm examples/temporal.rhl -p "unsigned(treaty)" --as-of ch1:p14
./rheo-llm audit examples/temporal.rhl --json
./rheo-llm retract examples/subsumption.rhl --span a
./rheo-llm branch tests/gold/html5-a.rhl --assume "contains(a, a)" --span branch -p "violates(a, a)" --proof
./rheo-llm retract tests/gold/html5-a.rhl --span html5:p15 --audit -p "link_element(a)"
./rheo-llm examples/branch.rhl --stats   # Hypothesized seeds and hypothetical derivations
./rheo-llm examples/sign.rhl -p "sign(bob, treaty)" --json --proof
./rheo-llm rheom examples/sign.rhl -o /tmp/sign.rheom
./rheo-llm check /tmp/sign.rheom --json
./rheo-llm tests/gold/dzogchen-paths.rhl --say --lexicon corpora/lexicon/dzogchen-paths.lex -p "scoped_claim(a, c_five_paths, s_dzogchen)"
./rheo-llm tests/gold/dzogchen-death-temporal.rhl -p "alive(yogi)" --as-of dz:p53
./rheo-llm tests/gold/dzogchen-death-temporal.rhl -p "alive(yogi)" --as-of dz:p54
./rheo-llm tests/gold/rust-ownership.rhl --say --lexicon corpora/lexicon/rust-ownership.lex -p "rejected(s1, e_use_after_move)"
./rheo-llm fold tests/gold/dzogchen-paths.rhl --predicate scoped_claim
./rheo-llm pdf /path/to/book.pdf --first 14 --last 26 --out /tmp/book.txt
scripts/bench.sh --facts 10000 --samples 1000
```

The root `./rheo-llm` wrapper resolves the checkout, honors
`RHEO_LLM_BIN`, and uses `RHEO_LLM_RELEASE=1` for a release build. A `.pdf`
positional is routed to `ask`, so `./rheo-llm -p "<question>" book.pdf` is the
same command. A prompt may also name its document (`./book.pdf who was luke?`
or `Use the file: book.pdf`); the clause is removed before answering. The text
is extracted once into the cache keyed by canonical path and size, not mtime,
and reused (`--refresh` re-extracts). `pdf` delegates to
`scripts/pdf-to-text.sh`: poppler for a text layer, Tesseract for
an image-only scan. OCR prints `ocr N/total page P`, and a run that yields
whitespace dies rather than writing an empty document. The output is
page-marked text, not `.rhl`; encoding still requires a lexicon and schema.

**Daily path.** `rheo-llm ask <document> "<question>"` needs no flags. A
document with no matching profile falls back to discovery, once, on stderr;
discovery resolves WordNet/VerbNet from `RHEO_LEXICONS`, the working directory,
or the checkout above the binary. `-p` is repeatable.
`--overview` projects the same complex without prose: pages, sentences,
entities, events, claims, attested kinds, the chapter structure, and the shapes
the grammar answers. A scope is read from the question (`on page 50`, `in chapter 5`,
`in section 5.2`) and may be intersected; `--chapter`, `--section`, and
`--pages` are the machine override, and a disagreement refuses. Chapters come
only from explicit `Chapter N` headings, sections from dotted `N.M` headings; a
document without them refuses the scope. Two scopes and a comparison cue
(`remain the same`, `differ`) compare the attested sets by canonical atom and
report `same` or `differs` with both citations. Every answer carries its
qualifications: the temporal caveat of its kind (event, state, process), the
closure line for a term rather than a named entity, and later activity for the
answer's entities — never called a recovery. A manner question (`How did …?`,
`In what way …?`) keeps its attested event row and projects up to two preceding
same-paragraph sentences that name a participant or carry a causal connective
(`0114`), shown as `context (preceding, not an assertion)`, plus the earliest
non-participant known entity in that context as the origin
(`origin (subject in context, not an assertion)`).
Every `unknown:` carries a deterministic `hint:` — attested kinds by frequency
and the supported shapes, never a fuzzy match. Procedural questions (`how do
I ...`, `how to ...`) are a `HowTo` passage shape rather than an event-role
intersection: unattested quoted literals are dropped from the search phrase and
noted explicitly, trailing bare context (`in bash`) falls back to the core
phrase, matching follows exact quote → article-flexible phrase → all content
words in one sentence, and answers carry `passages, not a procedure` with
`src:p…` proofs (`0102`). Opt-in `suggest` / `--suggest` projects the same
ledger into verified answerable queries (S1) and instantiated command/code
templates from cited passages (S2), always labelled `suggested, not observed`
with explicit `basis` and `substitutions` (`0103`). The PDF text and the ledger are
cached under content hashes; an *answer* is not cached, because a cut through
the ledger belongs to the question that asked it. The ask path loads only lemma
membership from WordNet and caches the extraction beside the ledger; a query on
a one-page document costs ~50 ms warm instead of ~1.1 s. The PDF text cache is
keyed by path and size, written through a part file, and capped at 1 GiB with
oldest-first eviction; the entry in use and the lexicon artifact are never
evicted. A ledger that exists but
cannot be read reports `ledger: rebuild (<reason>)` rather than rebuilding in
silence.

**Ask (pilot).** `rheo-llm ask <document> "<question>"` reads a document profile
rather than hard-coding domain concepts. A profile declares entities, scopes,
labels, salience, relations, cues, and roles:

- entity intent — entities ranked by the profile's declared proxy (Dune:
  mentions); the text does not define importance;
- relation intent — source-attested event rows with page, scope, and role
  bindings; a filter selects a named role, and a combined question intersects
  role projections; absence is not evidence of absence;
- claims mode — `.rhl` claims with a lexicon, realized from engine facts.

An event is `event_role(event, role, entity)` in the corpus, not one entity plus
a kind. The first declared role is answered (`patient`); later roles are filters
(`agent`). A relation with one role cannot answer an agent question. The
compiler maps tokens to declared cues only; it has no domain branch.

The Dune profile is `corpora/profiles/dune/profile.tsv`; it names
`characters.tsv`, `events.tsv`, `roles.tsv`, `scenes.tsv`, and
`narrative.rhl`. `--profile <dir>` selects a profile; otherwise the CLI
auto-detects by the document title. `--limit`, `--through-page`, and
`--through-scope` are generic; there are no `--characters`, `--deaths`,
`--top`, or possession flags. The Dune narrative corpus `narrative.rhl` carries
327 facts — 18 entities, 63 scenes, 7 explicit events, role bindings, and
coverage — and ask validates its cited rows against the corpus, including page,
scene scope, and role projection. The Hiley pilot uses
`tests/gold/hiley-claims.rhl` and `corpora/lexicon/hiley.lex`. Every answer row
has a page or source span. Unsupported questions refuse; the answer is not a
free-form model paragraph.

**Candidate reader (K1).** `rheo-read` loads local WordNet 3.1 and VerbNet 3.3,
expands relation cues through synsets and classes, and proposes noun-phrase
n-grams. On held-out Hiley pages 6–10 it reaches **11/11 candidate recall**;
the exact gate admits only source-attested rows with **admission precision
1.0000** and **spans 12/12**. Candidate precision is 0.0094 by design: high
recall, exact gate. WordNet contributes 41 candidates and VerbNet 452 in the
measured run.

**Dynamic reader (K2.0/K3/K5).** K2.0 freezes a held-out Dune question set:
31/31 exact, zero false accepts. Cue expansion is sense-indexed: the broad
WordNet/VerbNet proposal was 3358 cues; review admitted 43 from 13 seeds and
removed ownership and death false friends. K3 adds page/sentence pattern parses
for definitions, active/passive relations, and explicit negation; the 24-row
gold is 20/20 at per-pattern precision/recall 1.0. K5 adds
`rheo-read --review`: accepted proposals become relation, event, role, and
narrative fragments; `ask` answers the new relation with a page citation and
`validation: ok`, while rejected proposals remain negative evidence. K2
(VerbNet frame/role mapping) is deferred because role binding was not the
measured bottleneck; trigger is a 30+ relation/role gold where the surface verb
is the event predicate. K4 (parser/model) is deferred because no measured
recall gap justifies it.

**No-profile document ask.** `rheo-read --index` builds a document-local
ledger of entities, aliases, terms, mentions, and pronouns; `--graph` builds
events, roles, and claims; `--ask` compiles a question over that graph without a
profile. A roster is optional. With the Dune roster: 18/18 entities, 666
candidate events / 513 admitted. Without a roster: 169 admitted entities and
1,115 admitted events, with title-variant merging and common-word filtering.
The target questions answer with page and proof in both modes (`who was
possessed?` → Alia p79; `who killed Agarves?` → Stilgar p180). Counts and
most/least carry event IDs; ties are reported; `what wisdom is most given?`
refuses because no admitted `give` event with a theme survives. Full
no-roster mention/coreference and event precision golds, `--explain`, entity
correction review, and the optional model proposer are deferred by the recorded
scope decision. `rheo-agent` remains a separate impure harness for action plans,
sandbox execution, observations, and trace learning.

**One schema.** The declared event kinds and their temporal profiles live in
`rheo-reason`; `rheo-read` re-exports them. The profile path derives its caveat
from the answered relation, so an event, a state, and a process each carry the
right qualification on both paths.

**Profile intervals.** A profile line `state <id> <label> <cues> <roles>`
declares a state timeline. `--as-of N` selects, per entity, the latest state
event at or before page N across all state relations; the answer prints the
derived interval (`alive p1–p1`, `dead p2–p2`, `alive p3–open`). A tie on one
page is ambiguous and is dropped; an entity with no state event is `Unknown`,
not assumed alive. The interval is a projection of the event table, never a
second store (`0080`).

**Reader certificates (`0083`).** Every answer row carries a proof: an event
id, which is a `fact` in a `reader 1` certificate, or `src:pN:<quote hash>` for
an occurrence. `--cert` writes observed facts (page, quote, roles) and a text
hash; `check-reader <cert> --text <text>` verifies the text hash, certificate
hash, page, quote, and role entity. Dune: 1,056 facts, 158 KB, 231 ms p95;
Bohm: 130 facts, 40 KB, 52 ms p95. The fast check is integrity; `check-reader
--rebuild` re-runs the profile or reader extraction and compares every fact, so
a resealed role swap fails (`0084`). Dune rebuild 4.49 s; profile 31 ms.

**QA pass (`0078`).** Forty-eight natural questions over a novel, a technical
book, a physics scan, and a philosophy text. A copula definition (`X is a Y`)
requires a short definiendum and an article-led definiens; a phrase with no
definition claim returns the first sentence per page that contains it, labelled
`passages, not a definition`; `this`/`this book` name the ledger and refuse
authorship; an unresolved object in a `who` question refuses rather than
answering every event of the kind; the profile path answers `first` and a
threshold; the longest alias wins; a passive subject fills the patient; and
closed-class capitals are not entities. The ledger has no unsatisfied
reasonable query. Every fix is a general rule with a test; the QA document
records the losers.

**Prompt clauses (`0085`).** A multi-sentence prompt answers its last
interrogative; an earlier sentence is context the reader does not merge. A
relative clause or an infinitive complement is not the matrix predicate, so
`who did Stilgar tell to kill Agarves` selects `tell`. A mention inside a
relative clause is not the matrix subject or object; if no mention is outside,
the question refuses. A possessive names the possessor, not the head noun, so
`Jessica's mother` refuses unless `mother` is an entity. Coordinated entities in
one slot compile once per entity and intersect the answers; a coordinated yes/no
checks each entity and cites every witness; two coordinated slots, or a
coordinated subject with no explicit object, refuse. A subject pronoun with no
antecedent in the sentence refuses. The 30-prompt Dune gold is **30/30 exact,
0 false answers**. Short names (`Gurney` for `Gurney Halleck`) remain near
misses; that is identity admission, not clause structure, and a model parser
would not fix it. The 46-prompt held-out gold on Atiyoga and HTML5 is
**46/46 (1.00)** after the hyphen normalization, the additive definition claim,
P1.4, the role short-name bridge, and the field (`0088`, `0090`, `0091`,
`0094`; 31/46 before them), 0 false answers; the 0.90 target is met. The
earlier residual was evidence/definition selection, identity, and morphology,
not the four rules (`0086`). A blind 20-prompt definition gold on *The Rust Programming
Language* is **20/20 (1.00)**, 0 false after the sentence-boundary,
predicate, and field rules (`0093`, `0094`; 16/20 after the additive claim, 7/20 before it). A replacement extractor reached 9/20 but lowered the
46-prompt gold from 34 to 32 and was reverted (`0089`).

**Whole-document field (`0094`).** A derived `FieldReport` per region is the
deterministic whole-document projection: a detected chapter/section when the
document has numbered headings, otherwise a page whose first line is a title.
Each region carries its admitted entity roster with mention counts, event kinds,
claims, attested definition sites, and the scope title. The field is recomputed
from `IndexReport` + `GraphReport` + `DocScope`; it is never persisted and never
adds a binding. It has three consumers. A definition in a scope whose title
names the term outranks a later contextual usage (`Traits: Defining Shared
Behavior` over a mock-object sentence). The yes/no path reads entity spans: a
single-token head immediately after a multi-token name is the same noun phrase,
not a second slot, unless the kind's region carries it as an entity (`Dzogpa
Chenpo meditation`). A parenthetical gloss is transparent (`Basis (Thog-Ma’i
gZhi): Its essence ... is ...`), and `X's Y` requires X before Y in the defining
sentence. The held-out 46 is **46/46 (1.00)**, the blind Rust gold is **20/20
(1.00)**, Dune is 30/30, 0 false.

**Counterfactual surface (`0095`, `0111`).** `ask --what-if <row>=false`
retracts one attested event or claim and re-answers. A prompt can derive the
row: `If Mipham had not summarized X, who would summarize it?`, `Suppose ...
didn't ...`, `Had ... not ...`, `What if ...? Who ...`, and `Without Mipham,
who ...`. The shape lives once in `rheo-reason::whatif_shape` and is shared by
the reader and the CLI: clauses split at top-level `?` `;` `,`, roles are
decided by closed-class cues and negation, and the hypothesis may lead or trail
(`Could Jessica see Alia if Duncan had not seen Alia?`). A positive condition
(`Could Jessica see Alia if Paul died?`) is refused as unretractable rather
than answered on the base ledger. The assumption entities and the surface verb
select the attested events (through
`cues::forms`, with the same phrase rule as the field); `it`/`them` in the main
question resolves only to the patient of the retracted event. The branch is the
ledger minus the row; the certificate is FNV-1a over the document hash, the
assumption, the retracted ids, and both answer views. The 12-row gold changes
every row with 0 unsupported changes. This is row-level retraction; arbitrary
ground-atom retraction with a `.rheom` branch is the reader → reasoner bridge,
not this slice.

**Calculation and LP (`0096`).** `rheo-math` is a separate crate: an exact
`BigRational` core (parse/eval/format integers, decimals, fractions,
percentages; division by zero refuses) and an optional MILP layer over
`good_lp` + `microlp` (MIT + Apache-2.0, pure Rust; `default-features = false`
avoids `coin_cbc`). An LP answer is `Solved`, not `Observed`: the model comes
from attested facts or a declared profile, the solution is checked against every
bound and constraint within `1e-6`, integer variables are exact, and the
certificate hashes the model, values, objective, and tolerance. Continuous
values are never printed as exact. `rheo-read` normalizes a calculation question and returns
`Verdict::Calculated { expression, exact, proof }`; a letter falls through to the
document reader, and a malformed expression refuses. `rheo-agent solve
<model.json>` takes a declared model, solves it, checks every bound and
constraint within `1e-6`, and prints the values plus a certificate. The
calculation gold is 20/20 exact; the LP gold is 10/10. `rheo-agent make` builds
the model from catalog `cost`, `consumes`, `produces`, `integer`, `supply`,
`capacity`, and `demand` facts, solves for action counts, checks the net
balances, and certifies the counts and cost; the three-goal gold is 37/21/36
(`0098`). A measurement question returns the printed number and unit with its
page (`Verdict::Measurement`); `make --param action.resource=value` binds one
cited number into the model. The first book+LP gold turns the guide's 1"×7"
facing boards into 119/18 board feet and a cost-27 plan (`0099`). `0100` unifies
calculation and optimization under one domain-free law in `rheo-math`: an
exact-rational unit algebra (`units.rs`: length, mass, volume, time, area,
energy, board measure, digital, currencies, and open named resources; mismatches
refuse) and a declarative `Spec` (`spec.rs`) with Soyster worst-case robust LP
over explicit intervals and a sealed FNV-1a certificate over conversions,
sources, and the checked solution. `rheo-read` projects this law onto natural
prompts (`optimize.rs`, 20/20 gold, 0 false) and unit arithmetic
(`calculation.rs`), grounding missing per-item measurements in the attached
document (`Verdict::Optimized`, labelled `solved, not observed`, with cited
`src:p…` rows) while refusing vague qualifiers (`about 10`) and dimensional
mismatches. `rheo-agent study <spec.json> [--text <doc>]` projects the same law
onto data-only files (`farm`, `diet`, `carpentry`) with zero per-domain Rust.
Neither surface invents a model or an operand: the expression, the measured
span, the prompt constraints, or the declared spec is the source.

**Consensus gate (`0087`).** A `who`/intersection event question compiles into
every plausible `Selection`: the top-score kinds, the primary entity outside a
relative clause, and the nearest entity on the opposite side of the verb when it
is not the object of a preposition. The reader answers only when every non-empty
reading selects the same answer slot and the same entities; a disagreement is
`unknown` with the competing readings. Dune 30/30 and held-out 31/46 were
unchanged at the time (46/46 after the hyphen normalization, the additive claim,
P1.4, and the role bridge); 3 ambiguous
prompts that the single parse answered now abstain, and 4 controls still answer.
A single parse no longer commits silently on that path.
Counts and first compare event sets; yes/no and comparison refuse a top-kind
tie (`0092`).


Output is a proof tree with spans:

```text
sign(bob,treaty)  [inferred by rule #0 @src("ch2:p08")]
  possess(bob,seal)  [observed @src("ch2:p03")]
  unsigned(treaty)  [observed @src("ch1:p14")]
```

Exit codes: `0` proven, `1` unknown, `2` contradiction, `3` error.

Implemented: `--as-of <span>` resolves a span label to its discourse order and
answers at that boundary; `audit <file>` verifies every proof node and scans
interval-overlap contradictions; `retract <file> --span <src>` removes every
observed fact/valid at that span, over-deletes the affected predicate slice,
and rederives; `--audit` verifies the rederived proof. `branch <file>
--assume <atom>` creates a Hypothesized seed and answers a query against the
branch without mutating the base. `rheom` writes a certificate; `check`
verifies one independently; `--json` is machine-readable and `--proof` adds
rendered trees. `scripts/demo-audit.sh` runs the full `<a>` counterfactual
audit: base proofs, unknown violation, branch, span retraction, audit, and a
tampered-certificate rejection.
`rheo-bench` emits machine, command, commit, hashes, and p50/p95/p99 timings.
Implemented: the root wrapper, grouped help, `--version`, repeatable `-p`,
`pdf` extraction, and the `ask` pilot. Planned: `whatif`, a lexicon-driven
`ingest`, the Phase K reader, and a REPL. The REPL is cheap once the engine is
exact; it is not the risk.

---

## 11. Falsifiers

The project is revised or rejected if any of these fails:

1. **Closure exactness.** On the gold corpus, the engine's closure differs from
   the gold closure by one atom.
2. **Unsound compaction.** A compaction step changes the pointwise closure
   hash, drops a source span, or drops a rule without a proven substitution.
3. **Unsound merge.** An entity merge changes a gold answer, depends on merge
   order, or merges a predicate, arity, variable, or negated atom.
4. **Unattributed assertion.** A fact or rule exists without a span.
5. **State-change contradiction.** A lawful update produces a contradiction
   instead of an interval boundary.
6. **Function-symbol hang.** A program outside the function-free fragment is
   accepted and fails to terminate.
7. **Proof failure.** An answer's certificate does not verify, or a tampered
   certificate passes.
8. **Retraction mismatch.** After 100 retractions on 10k clauses, the state hash
   differs from a from-scratch rebuild, or an unrelated predicate changes.
9. **Determinism failure.** Two runs produce different output or hashes.
10. **Empty metaphor.** The geometric feature does not beat the numeric baseline
    on its parity/speed gate.
11. **Magnitude masquerading as form.** Repeating a claim changes its tier, its
    answer, or its proof shape.
12. **Unmeasured claim.** A performance claim in the docs lacks a machine,
    corpus size, percentile, and gate.
13. **Interval containment failure.** A derived fact is valid outside one of
    its premise intervals, or a lawful update is reported as a contradiction.
14. **Translator budget collapse.** An end-to-end accuracy number is reported
    without separating translator precision/recall from engine accuracy.
15. **Certificate theater.** A `check` that only compares a hash to itself, or a
    snapshot that loses a span, tier, or rule step, is not a certificate. `check`
    must re-verify the rule steps and supports; a tampered step must fail even
    when the header is recomputed.
16. **Refusal coercion.** A clause outside the fragment is coerced into a guess
    instead of being refused with a span and a reason.
17. **Counterfactual contamination.** A branch mutates the base, or a branch-only
    fact is labelled `Observed`.
18. **Retrieval-control category error.** A BM25/BFS candidate is treated as truth
    without unification/table confirmation, or a lazy path replaces the table
    without beating its query p95.

The corpus and the R-ladder are in [`testing.md`](./testing.md) and
[`tasks.md`](../tasks.md).

---

## 12. Non-goals for v0.1

Full natural-language understanding; defaults and "usually"; aggregates;
function symbols; equality axioms; negative heads; distributed evaluation; GPU;
mmap/zero-copy; a REPL; ZX diagrams; Hodge/spectral retrieval; persistent
homology; multi-user; prose generation; a generic `Complex` trait. Also out of
scope for v0.1: full temporal logic or bitemporality (one discourse clock is
enough), a presheaf/sheaf layer, a second GA stack, Prolog/Scryer or `egg` as
the runtime, and an LLM verbalizer in the core. Each is a later feature with a
measured consumer.

---

## 13. Relationship to dzog3d

The path dependency is deliberate:

```toml
rheo-algebra = { path = "../dzog3d/crates/rheo-algebra", default-features = false }
```

- `rheo-algebra` is the shared contract: fixed-layout algebra, `Adjacency`,
  `CsrMatrix`, `Idempotent`, `Pga3`, `Cl4_0`, `FiniteGroupoid`.
- The reasoner uses `Adjacency` for the term co-occurrence graph today. The
  geometric feature will use `Pga3`/`Cl4_0`.
- `rheo-dzog` is not a dependency. Its `Origin` type is the engine's detailed
  provenance; when it moves to `rheo-algebra`, `Tier` maps onto it as above.
- No graphics test, shader, or renderer file is touched by this project. The
  graphics workspace is the authority for its own algebra changes.

---

## 14. Tooling decisions

The full evaluation is
[`decisions/0001-logic-and-tooling.md`](./decisions/0001-logic-and-tooling.md).
The materialized-table decision is
[`decisions/0003-materialized-table.md`](./decisions/0003-materialized-table.md);
the schema/lexicon decision is
[`decisions/0002-schema-and-lexicon.md`](./decisions/0002-schema-and-lexicon.md).

- The fragment is Datalog-shaped; the engine is ours. No Prolog runtime and no
  e-graph in the default path.
- `rheo-algebra` is the one GA layer. A missing operation is proposed upstream
  in `dzog3d` first; no second `clifford`/`nalgebra` stack.
- `egg` is a lab experiment for term canonicalization and geometric identities.
  Equality saturation preserves equality, not truth; it carries no provenance,
  negation, interval, or certificate.
- Scryer Prolog is a differential oracle for small function-free programs, not
  a dependency.
- ASP (clingo) is deferred until a real defaults corpus exists.
- A presheaf/sheaf layer is deferred; Hiley's 2012 paper does not formalize one.

---

## 15. References

1. **Datalog and stratification:** Abiteboul, Hull, Vianu, *Foundations of
   Databases* (1995).
2. **Tabling:** Chen & Warren, *Tabled Evaluation with Delaying for General
   Logic Programs* (1996); XSB.
3. **Truth maintenance and retraction:** Doyle (1979); de Kleer (1986); Gupta,
   Mumick, Subrahmanian, *Maintaining Views Incrementally* (1993); DRed.
4. **Description logic:** Baader, Horrocks, Lutz, Sattler, *The Description Logic
   Handbook* (2003/2017).
5. **Hiley:** *Process, Distinction, Groupoids and Clifford Algebras*
   (arXiv:1211.2107); Bohm & Hiley, *The Undivided Universe* (1993).
6. **Coecke et al.:** DisCoCat (2010); DisCoCirc / *The Mathematics of Text
   Structure* (2020/2021); Coecke & Kissinger, *Picturing Quantum Processes*
   (2017). The project uses the wire/copy interface, not the density-matrix
   semantics and not spider fusion on propositions.
7. **PGA:** Gunn, *Plane-based Geometric Algebra* course notes; Dorst,
   *Geometric Algebra for Computational Sciences and Engineering* (2016).
8. **Hodge / spectral retrieval (optional):** Lim, *Hodge Laplacians on Graphs*
   (2020). Gate it against BM25 and BFS before it enters the default path.
9. **Tooling decision:** [`decisions/0001-logic-and-tooling.md`](./decisions/0001-logic-and-tooling.md).
   Includes the `egg` (POPL 2021) and Scryer Prolog evaluation and the E1–E4
   experiment gates.

---

## 16. The agent system (implemented, first slice)

The agent is a **harness**, not a second reasoner. It owns conversation,
execution, and observation. It uses `rheo-llm` for the language boundary and
`rheo-reason` for the exact closure, proof, fold, and plan validation. The
harness is now the `agent` plugin of the single `rheo` CLI (decision `0109`);
the historical `rheo-agent` binary and its catalog tools are removed.

> **The magical vision:** one small law of action, many books as its instances,
> and a proof that the plan actually works. The agent does not just use tools:
> Rheo-Agent plans from laws, executes the plan, observes the effects, and folds
> the observations into new laws.

```text
User
  ↕ natural language
rheo-agent  ←→  rheo-llm (translator, plan renderer, realizer)
  ↕ typed plans, proofs, refusals
rheo-reason (closure, proof, fold, validation)
  ↕ sandboxed execution
world
```

### Communication boundary

**Ingress.** The translator is exact and lexicon-driven. A user request becomes
a typed query or plan request, or an `Ambiguous`/`Refusal` with the missing
surface. The agent may ask a clarifying question for a missing slot
(`project name`), offer a known phrasing, or ask a model for a **candidate**
mapping. The model never executes and never admits; the source/lexicon gate
does.

**Egress.** A proven answer becomes a cited sentence through the realizer. A
plan becomes a cited step list through a plan renderer. Missing phrase, missing
recipe, or `Unknown` produces a refusal, not a plausible completion. An optional
model may improve phrasing only after the answer is fixed; it must not add a
claim, step, or citation.

### Action and plan layer

The core action schema is deliberately small:

```text
action, recipe, step, precondition, effect, artifact
before, requires, creates, deletes
```

A recipe is a schema; a plan is an ordered set of steps with a proof that every
precondition is met by an earlier effect. The plan is valid only relative to
the schema and its cited sources.

Example:

```text
cargo new hello_world
  requires tool(cargo), path_absent(hello_world)
  creates dir(hello_world), Cargo.toml, src/main.rs

cd hello_world
  requires dir(hello_world)

cargo run
  requires manifest(Cargo.toml)
```

The engine proves the order. The harness executes it in a sandbox and observes
the effects. Prediction and observation are compared; a mismatch invalidates the
plan.

### Environment grounding

A plan is valid only relative to an observed initial state. Catalogs declare
read-only probes:

```text
probe(condition, kind, value).
kind ∈ {path_absent, dir, file, tool, cwd}
```

The harness evaluates them in the sandbox root before planning, prints each
result, and passes the satisfied conditions to `plan_from`. The trace records
the observed set as `initial`.

```text
$ rheo-agent run project-setup.rhl --goal init_rust_project --root /tmp/occupied --yes
probe c_dir_hello (dir hello_world): yes
probe c_absent_hello (path_absent hello_world): no
plan: init_rust_project
  1. cd hello_world  [bash:p55]
  2. cargo init      [rust:p12]
observe c_manifest_hello (file hello_world/Cargo.toml): yes
plan valid: all predicted effects observed
```

An empty root probes `path_absent` and plans `cargo new`; an occupied root
probes `dir` and plans `cargo init`. The law is the same; the initial state
selects the instance. Unknown probe kinds refuse; an absent tool probes `no`
and planning refuses. A failed command triggers one bounded re-probe and
replan; there is no retry loop. `tests/gold/replan.rhl` injects a partial
failure (`touch flag; exit 7`); the harness re-probes, plans `check_flag`, and
records `initial c_flag` in the trace. The failed step executes once. Probe
evaluation belongs to the harness, not `rheo-reason`: the core stays pure and
executes nothing.

### Execution boundary

Every step runs in one boundary:

```text
bwrap --ro-bind / / --dev /dev --proc /proc --bind <root> <root>
      --unshare-net --clearenv --setenv HOME <root> --chdir <cwd>
```

The host is read-only context; the workspace is the only writable region; there
is no network; the environment is defined. `CARGO_HOME` and `RUSTUP_HOME` stay
readable so cargo works. This is write containment, not secrecy: the host is
readable.

`cwd` is an action effect, not a command prefix. The command runs normally; a
`creates` condition observed as `cwd` updates the harness after canonicalization
and must stay inside the workspace. A quoted path therefore works:

```text
2. cd "my site"  [test:cwd]
   exit: 0
   cwd: /tmp/.../my site
   observe c_cwd_site (cwd my site): yes
plan valid: all predicted effects observed
```

All `dir`, `file`, `cwd`, `path_absent`, and probe paths are
workspace-relative; absolute paths and `..` refuse. The tool probe passes the
name as `$1`, never as a shell fragment.

### Conversation state machine

```text
Clarify → ProposePlan → Confirm → Execute → Validate → Explain
                              ↘ Refuse / Unknown
```

- **Clarify:** a missing slot or an unknown term.
- **ProposePlan:** a typed plan with citations and predicted effects.
- **Confirm:** destructive or filesystem-changing plans require explicit user
  approval.
- **Execute:** read-only host, writable workspace, private `/dev` and `/proc`,
  no network, 120 s timeout, defined environment.
- **Validate:** compare predicted and observed effects.
- **Explain:** render the plan/proof; refuse on mismatch.
- **Refuse:** missing recipe, tool, or observation.

### Learning loop

The agent learns **laws**, not weights:

```text
law → plan → execution → observation → fold → law
```

A trace records the action, source, before/after state, stdout, exit code, and
observed effects. Successful traces can be anti-unified into a candidate action
schema. The candidate is admitted only if:

1. the source states the effect, or a controlled experiment repeats it;
2. it predicts held-out traces;
3. it does not contradict existing laws;
4. every admitted instance carries a source span.

A candidate that fails stays a hypothesis. Correlation is not a bridge; “both
books mention path” is not `creates`.

**Admission.** A learned law can be written into a catalog:
`rheo-agent learn ... --admit <base> --out <catalog> --action <name>
[--goal <name>]`. The base contains no hand-authored action. The Python venv
slice demonstrates the loop:

```text
law venv_py: python3 -m venv .venv -> dir:.venv  support=2 spans=python:cli
learn: laws=1 heldout=1/1
admitted venv_py into python-learned.rhl

plan: init_python_venv
  1. python3 -m venv .venv  [python:cli]
observe c_venv_py (dir .venv): yes
plan valid: all predicted effects observed
```

The action was learned from two named traces, predicted a held-out trace, and
planned a third task without a hand-authored `venv_py` in the base catalog.

The HTML5 Cookbook adds a third book-backed instance. The Native Video recipe
provides `write_video`, learned from traces and admitted into a base catalog
that has no write action:

```text
law write_video: printf '<video controls src=movie.mp4></video>' > index.html
  -> file:site/index.html  support=2 spans=cookbook:p103
learn: laws=4 heldout=4/4
admitted write_video into html5-learned.rhl

plan: html5_video_page
  1. mkdir site [cookbook:p103]
  2. cd site [cookbook:p103]
  3. printf ... > index.html [cookbook:p103]
  4. grep -q '<video' index.html [cookbook:p103]
observe c_file_index (file site/index.html): yes
observe c_has_video (exit 0): yes
plan valid: all predicted effects observed
```

The learned law is also admitted into the **FoldView** as an action fold:
`FoldView::admit(law)` records the action, command template, requires, effects,
instances, support, and spans. The view now has both proof folds and action
folds.

**Checked admission.** Admission is a catalog transaction, not text
concatenation. The base is loaded; an existing action refuses. The candidate is
parsed, evaluated, and built; an optional `--goal` must plan; only then is the
output written. Conflicting keys refuse:

```text
rheo-agent: action `venv_py` already exists in base.rhl
action `make` declares more than one command
condition `c_done` declares more than one observation
condition `c_done` declares more than one probe
rheo-agent: admitted catalog does not plan `missing_goal`: unknown goal `missing_goal`
```

A refusal leaves no output file. `requires`, `creates`, `deletes`, `initial`,
and goals remain sets; identical facts deduplicate as one atom.

### Safety and authority

- `rheo-reason` remains CPU-only and does not execute processes.
- `rheo-agent` owns the impure boundary: sandbox, environment, timeouts,
  allowlists, file observation.
- No destructive action without confirmation.
- No secret or credential in a trace.
- The model is a proposer; the gate and the proof are the authority.

### Non-goals

A general autonomous agent; free-form natural-language understanding; a GUI; a
second planner or ontology; model-written commands without a proof; learning
from a single trace; universal browser or shell support.

### Falsifiers

A plan that fails in the workspace; a predicted effect that is not observed;
an invented step or flag; a bridge without a citation; a candidate law that does
not predict held-out traces; or a sentence that adds a claim absent from the
plan/proof.

### Status

Implemented for the project-setup, git, Python venv, and HTML5 Cookbook slices.

- `src/plan.rs` reads an action catalog and plans with a proof.
- `rheo-agent` runs `plan`, `run`, `ask`, and `learn`.
- `run` executes only with `--yes`, in a user-provided workspace with a
  read-only host.
- `ask` maps ten known phrasings to a typed request; unknown phrases refuse.
- `learn` folds two named traces into three laws and predicts a held-out trace
  **3/3**.

```text
law cargo_new_hello: cargo new {name} -> dir:{name},
  file:{name}/Cargo.toml, file:{name}/src/main.rs  support=2 spans=rust:p12
law cd_hello: cd {name} -> cwd:{name}  support=2 spans=bash:p55
law cargo_run_hello: cargo run -> exit:0  support=2 spans=rust:p14
learn: laws=3 heldout=3/3
```

The git slice reuses the same `requires`/`creates`/`deletes` schema with
`mkdir`, `cd`, and `git init`; the project slice validates `cargo new`,
`cd`, `cargo run` and observes `Hello, world!`. The Python venv slice learns
`venv_py` from traces, admits it into a base catalog, and validates `.venv`.

Boundary: one bounded planner, catalog-driven action laws, no Rust/shell
parser, no model authority. Execution is a read-only host with a writable
workspace and no network. The optional model phrasing and folded `.rheom`
section are deferred. See
[`decisions/0053-agent-system.md`](./decisions/0053-agent-system.md).

### The current `agent` plugin

The default surface is one CLI, `rheo` / `rheo-llm`. Plugins run in order:
`calc`, `math-lp`, `lsp`, `agent` (decision `0107`). The `agent` plugin plans
bash steps from a prompt, shows them, and executes them only with `--yes`.

The planner is a clause compiler, not a language model (decision `0112`):

1. **One grammar, two consumers.** Detection and planning share the same
   clause strippers (`recognizes` and `compile_clause`); a clause cannot be
   plannable but undetected. The fragment is `cd`, folder creation,
   rename/move, copy, delete, file create/write/append, text replacement in a
   named file, `list ... files`, and `run <cmd> ...`. Anything else refuses.
2. **A `run` clause is command + operands + modifiers.** Flags, paths,
   quoted literals, and the object after `for` are operands. Remaining words
   are modifiers resolved only against the command's own `--help`/`man`: a
   stemmed set cover (`recursive case insensitive` needs two flags), documented
   `=VALUE` choices (`--time=creation`), flag-name evidence over prose, and a
   subcommand's own help (`git status short` -> `git status --short`). A
   multi-word modifier the help does not explain refuses; the cited help
   listing is the fallback, never a guessed flag.
3. **A step is one command.** A plan is an ordered list of single-command
   steps. A failure stops the plan before the next step, and each step's
   postcondition is checked immediately in the workspace.
4. **Basis is attested or absent.** A step's basis is a document page (an
   attested `Filename:` code block, decision `0110`) or the command's help
   source. Grammar steps carry no page basis: a random page that happens to
   contain `mv` is not provenance.
5. **Evidence is lazy.** A basis document is loaded only when the code-example
   path could cite it; a plain `mkdir` does not scan a library.
6. **Replacement is literal.** `replace 'old' with 'new' in file` (either
   clause order) compiles to `sed -i` with the old text escaped as a BRE and
   the new text escaped as a replacement; quotes may be single or double and
   may contain the separator words.
7. **Code intelligence is a separate plugin (decision `0113`).** `plugin-lsp`
   owns a rust-analyzer session and a `Symbol` model carrying kind, container,
   file, line span, signature, and doc comment. `list`/`describe` expose the
   inputs, output, and docs; a literal search resolves to the smallest
   enclosing function with its file, start/end lines, docs, and source span;
   `rename`, `format`, create, replace, and remove return edits anchored by
   those ranges, staged and renamed into place only inside the root. Consecutive
   edits share one snapshot and merge per file; an edit after a shell step
   refuses rather than using a stale range. A scratch completion buffer
   discovers APIs and their imports from the server (e.g. `std::fs::write`);
   a constrained write-call planner composes the discovered call with the
   function's own values. The host composes shell, edit, and report steps in
   prompt order, so an edit can be followed by `cargo check`; the LSP crate
   does not depend on the bash crate.
8. **Filename targets are operands, not documents.** A recognized action never
   lets an in-prompt path hijack the basis document (`append "x" to notes.txt`
   does not read `notes.txt`).
9. **Edits are checked by the compiler (decision `0117`).** A plan with a code
   edit runs `cargo check --message-format=json` in the sandbox. rustc's
   machine-applicable spans and `help` children become a previewed repair plan;
   if rustc offers none, standard LSP quick fixes at the error span are the
   second source. At most two rounds, each re-checked. No applicable fix stops
   the plan with the errors. `--no-verify` skips the gate; warnings never fail
   it.

10. **The plugin seam is capability-based (decisions `0118`, `0119`).** The
    host registers pre-ledger, normalization, fallback, command-help, action,
    and verifier capabilities separately; the shared contexts (`Page`, `Basis`,
    `HelpLookup`, pre/fallback/action) live in `plugin-api` and name no plugin
    crate. A plan is `Vec<Box<dyn StepKind>>`: a step owns preview, JSON,
    execution, and verification need, and the host lends a `StepHost` for the
    sandbox and workspace. The host splits the prompt once; each action plugin
    answers one clause with `Claim::{NotMine, Plan, Help, Refuse}`. A verifier
    is a service (`detects`, `check`, `repair`) chosen by the root, not a
    prompt plugin. A language is a `LanguageProfile`: server, language id,
    extension, index label, symbol prefix, and probe buffer are data.
11. **One contract, two answer projections.** `PrePlugin<Answer>` and
    `RefinePlugin<Answer>` let the CLI and the reader share contexts and
    capability registration without flattening the reader's proof-bearing
    `Reply`. `PluginAnswer` is the neutral pre/fallback projection; `Reply` is
    the ledger projection.
12. **`rheo-cli` is the composition root (decision `0120`).** `rheo-reason` is
    a plugin-free library; the CLI package owns `ask`, `agent`, the plugin
    host, command help, the library surface, and verification. The reader is a
    query library and binary that does not build the LSP or bash clients.
13. **The sandbox is an explicit policy.** `SandboxPolicy::{Bwrap, None}` is
    carried by `StepHost` and the verifier. `Bwrap` refuses when the binary is
    absent; `None` requires `--allow-unsandboxed`. Text and JSON report
    `sandbox: bwrap|none`; a missing sandbox never silently runs the host shell.

Falsifiers for this layer: a prompt-specific flag table; a plan step that
contains two commands; a basis with no attested page or help line; a file
create/append plan whose target was treated as a document to read; a flag
emitted without a `--help`/`man` line; a plugin context that names another
plugin crate; a plugin name that decides a fallback; a new step kind that edits
the driver; a plugin that splits the prompt itself; an edit after a shell step
that executes; a verifier in `rheo plugins`; a reader answer stripped of its
typed verdict.
