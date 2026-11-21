# 2026-11-21 — The next rheo-llm layer: encoding, evidence, form, or order?

## Context

The exact symbol layer is no longer the risk. R0–R7 are measured:

- 61 unit + 53 integration tests pass.
- 10k two-hop: table build **103–114 ms**, selective p95 **0.61–1.09 µs**,
  broad p95 **9.3–12.0 ms**, recall **1.000**.
- `.rheom` round-trips byte-identically; tampered steps fail.
- R5 (PGA) and R4.1 (lazy/BM25/BFS) were measured and deleted or demoted.
- The translator is a **closed-lexicon** baseline: 300 records,
  P = R = F1 = 1.0000, 97/97 refusals, 308/308 spans. The 1.0 is a contract
  test, not evidence of open-domain translation.

The measured failures and open layers are:

| Layer | Current state | Open |
|---|---|---|
| Encoding / scale | 10k table uses **87.6–89.9 MB** | **50 MB target** (R4.2) |
| Evidence / translator | 300-record closed lexicon | **held-out translator** (R6.1) |
| Form / closure | exact semi-naive closure | unit propagation (R2) |
| Order / branches | functional snapshot | persistent sharing (R3.2) |

Predicate-local rederive is measured: 100 retractions on 10k **p95 23–27 ms across runs**,
with state/pointwise/proof hashes equal to a full rebuild. Sort-aware aliases now refuse disjoint-sort merges at parse time. The real-text
HTML5 paraphrase corpus preserves state/pointwise under compaction (rule 2.67×,
body 2.75×, clause 2.16×). Stratified negation-as-failure is implemented with
negative-cycle validation and `.rheom` absence checks. Declared-sort validation
closes the predicate-position and constant/variable consistency gate. Quoted
constants with escapes and canonical keys are implemented. Schema errors now
carry physical source lines, the 20-program R0 gold corpus checks 28
answers/tiers, and 51 parser-refusal cases cover every `ParseError` site. R0 is
met. R3.2b shared assumption pages cut 100 affected branches from **1.946 GB /
90.41 ms** to **0–16 KB / 0.109 µs** creation, with peak RSS **40.4×** lower and
exact state/pointwise/proof hashes; retraction and negation stay on the
snapshot. The remaining open item is the parked Dzogchen corpus.

## The decision

Which layer gets the next slot: **encoding**, **evidence**, **form**, or
**order**?

## The conversation

**Carmack.** The only measured failure is memory: 87.6–89.9 MB at 10k against a
50 MB target. That is a bounded engineering problem, not a research program.
Intern predicates, terms, and spans; use compact ids; share support vectors.
Gate it on RSS, the existing hashes, `.rheom` round-trip, and query p95. If it
does not reach the target, record that and stop. The translator is a toy, but it
is not a *measured* failure yet; R2 and R3.2 have no workload that shows a
problem. Do the encoding layer first.

**Hiley.** The encoding is magnitude; the complex is form. The system already has
the right form, and it currently knows only what a hand-authored lexicon tells
it. A translator that scores 1.0 on a lexicon written by the same hand has not
met the world. The missing whole is the **evidence layer**: a held-out
translator that can refuse, cite spans, and survive paraphrase and definition
changes. That is what turns the exact reasoner into a system for books and
games. Doing memory first risks optimizing a closed toy.

**Carmack.** R6.1 is a research track: model or grammar, training data, held-out
split, refusal calibration, span accuracy. It will take longer than the encoding
layer, and it will produce more facts, which makes the 50 MB gap worse. The
compact complex is the stable base the translator should be measured against.
A few days of interning is cheaper than rebuilding the translator after the
fact.

**Hiley.** Then the encoding must stay an encoding. Do not introduce an entity
registry, object ids, or per-game types. The id tables are term/predicate/span
interning — the same one complex, with a cheaper address. Preserve the hashes,
proofs, intervals, and source labels. If the representation changes the
pointwise truth, it is not an encoding; it is a new engine.

**Carmack.** Agreed. And R2 unit propagation is not the next layer. The 10k
workload is 10k facts and one rule; there is almost nothing for unit propagation
to do. It needs a rule-heavy corpus — which the translator will produce — and a
measured ≥2× node reduction. R3.2 is the same: the functional branch snapshot is
correct; nobody has measured a branch-count or branch-memory failure. Keep both
as conditional gates, not the next work.

**Hiley.** Then the order is **encoding, evidence, form, order**. The translator
is next after the base is compact. And the translator’s first gate is not
fluency; it is **refusal with a span**. A model proposal is not observed
evidence until the schema and definition accept it. That is the same lesson as
the renderer: do not promote a plausible completion to fact.

## Critique

- Both voices missed the **circularity** of the 300-record score. The next
  translator gate must use sentences that did not author the lexicon.
- Both missed that the **50 MB target is a proxy**. The real target is hundreds
  of books/games; the RSS number should be re-read on real translator output,
  not only the synthetic chain.
- Hiley is right that R2 is form, but the current workload gives it nothing to
  propagate. Deferring it is a measurement decision, not a philosophical one.
- Carmack is right that R3.2 is speculative. The branch snapshot is correct and
  the gate is exact; a second sharing mechanism needs a measured branch
  benchmark.
- The synthesis is not a compromise: **encoding is a prerequisite for evidence
  at scale; evidence is the product.** Form and order wait for the corpus that
  makes their need visible.

## What changes

1. **Next: R4.2 compact representation.** Intern predicates, constants, and span
   labels; use deterministic ids inside `GroundAtom`/`FactSupport`; do not add
   an entity registry. Gate: 10k peak RSS **<50 MB**, state/pointwise/proof
   hashes unchanged, `.rheom` byte-identical round-trip, query p95 no regression.
2. **Then: R6.1 held-out translator.** Author nothing on the evaluation split.
   Report translator P/R/F1, refusal precision/recall, span accuracy, and
   paraphrase/definition sensitivity separately from engine oracle accuracy.
   No string similarity or embedding fallback as truth; a model may propose, the
   lexicon/definition/span gate decides.
3. **Conditional: R2 unit propagation.** Only after a rule-heavy corpus exists;
   gate on ≥2× node reduction, pointwise hash unchanged, a proof step for every
   propagated fact, and no tier upgrade.
4. **Conditional: R3.2 persistent branch sharing.** Only after a branch-count /
   branch-memory benchmark shows a win; base immutability and proof hashes must
   be unchanged.
5. **No new default projection or retrieval path.** R5 and R4.1 both lost.
   BM25/BFS stay lab-only; the table is the query path; the proof is the ledger.

## The falsifier

- R4.2 cannot reach <50 MB without a hash, proof, `.rheom`, or query-p95
  regression → record the ceiling and move to R6.1; memory is then an
  architectural limit, not a tuning problem.
- R6.1 cannot beat the closed lexicon/refusal baseline on held-out sentences
  without a similarity fallback → the closed lexicon is the honest scope; the
  project remains a verified demo, not a general translator.
- R2 shows <2× node reduction or a pointwise change → defer again.
- R3.2 shows no branch-memory or branch-latency win → keep the functional
  snapshot.

## Executive overview

The reasoner has passed the exactness and certificate gates. The remaining
product risk is no longer “can it reason?” but “where does its evidence come
from, and can it hold enough of it?” The answer is a compact relational encoding
first, then a held-out translator. Unit propagation and persistent branch
sharing are real layers, but they are conditional optimizations; doing them now
would be reasoning about a workload instead of measuring one.

The order is **encoding → evidence → form → order**. The table stays the query
path; the proof stays the ledger; no new projection enters the default without
a measured win.

## Update after the atom-sharing slices

The encoding and evidence layers are measured. The fact map, indexes, proof
nodes/roots, and seeds share canonical atoms; `evaluate_owned` moves the consumed
`Program` strings; span sources are `Arc<str>`; roots use a one-or-many entry.
10k peak RSS is **46.9–47.4 MB** memory-only and **47.7–48.1 MB** with the broad
query/truth harness (from 87.6–89.9 MB). The held-out translator split (58 dev /
31 held-out elements, 287 records) scores **P=R=F1=1.0000** on 70 covered atoms,
**57/57** refusals, **70/70** spans, 15 paraphrase groups, and a **55/55** engine
oracle. The form layer is met too: R2 unit propagation lifts 132 ground
observed guards from 35 rules and cuts join nodes **19,283 → 2,117 (9.11×)** at
equal pointwise/state hashes, with 67/67 proof steps and no tier upgrade. The
order layer has its first measured slice: `BranchView` holds 100 branches for
**4 KB** instead of **1.84 GiB**, at identical state/proof hashes, and pays
**20.5 MB / 90.9 ms** only when an affected branch is used. Full page sharing
(R3.2b) is met for monotone assumptions: 100 affected branches cost **0–16 KB**
live and peak **49.3 MB** instead of **1.946 GB / 1.99 GB**, with exact hashes.
Retraction overlays remain a future extension. The deterministic
R6.2 gate and the frozen Qwen3VL-8B proposer each cover **12/12** previously
uncovered records and refuse **5/5** undefined terms; the next evidence step is
a harder corpus where the model must beat deterministic normalization, not
match it. See [`2026-11-21-branch-view.md`](./2026-11-21-branch-view.md),
[`../decisions/0012-definitional-gate.md`](../decisions/0012-definitional-gate.md),
and [`../decisions/0013-model-proposer.md`](../decisions/0013-model-proposer.md).

