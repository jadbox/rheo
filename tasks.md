# Tasks — dynamic reader phase (2026-11-21)

**Archived ledger:** [`docs/archive/tasks-2026-11-21-pre-dynamic-relations.md`](./docs/archive/tasks-2026-11-21-pre-dynamic-relations.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/brainstorming/2026-11-21-dynamic-relations-review.md`](./docs/brainstorming/2026-11-21-dynamic-relations-review.md),
[`docs/brainstorming/2026-11-21-fuzzy-reader.md`](./docs/brainstorming/2026-11-21-fuzzy-reader.md).

**Goal.** Build K2–K5: a logic-based reader that proposes predicates, roles,
patterns, and events from text, then admits only what the schema, a definition,
or a source span supports. Dynamic acquisition belongs to the reader and the
review ledger, never to the query.

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains.
>
> law → plan → execution → observation → fold → better law

**Plan state:** K0/K1 done; K2–K5 planned. Phases A–M and the role-aware Dune
ask are complete. **279 tests**, fmt/clippy/test green.

## Baseline

- `rheo-reason`: exact closure, proof DAG, `.rheom`, branches, intervals,
  scopes, fold view, decision-table optimizer.
- `rheo-llm ask`: profile compiler over declared relations, cues, and roles;
  exact attestation gate; cited rows; `--explain`; scope controls.
- Dune: 2 relations (`death`, `possession`), 18 entities, 63 scenes, 7
  role-aware events, 327 facts. `who ruled Arrakis?` refuses.
- `rheo-read` K1: WordNet/VerbNet cue expansion and sentence n-gram candidates.
  Hiley held-out: **11/11 recall**, admission precision **1.0000**, spans
  **12/12**, candidate precision **0.0094**. The gold has no relation/role
  triples.
- K1 candidate ids are n-gram keys; `rheo-read/src/verbnet.rs` discards
  `<SYNTAX>` and keeps only thematic-role names and frame descriptions.

## What is missing

Three different problems are still conflated:

| Problem | Owner | Current state |
| --- | --- | --- |
| New wording → declared relation | K1 cue expansion wired into ask | not wired |
| Arguments → roles | K2 | planned, no gold |
| New relation, cues, roles, events | K3 + K5 | absent |

K2 is not the whole dynamic-relations plan. It is one component. Do not start
K2 code until the K2.0 measurement gate has a consumer and a gold.

## Guardrails

- One event schema: `event_role(event, role, entity)`; no second ontology.
- The query is an observer. Asking must not create schema, events, or truth.
- Candidates are labelled; only an exact gate or review admits.
- `Observed` never upgrades; `Hypothesized` never mixes with admitted rows.
- Unknown abstains. Refusal is a valid result.
- No model in the default path.
- Zero false accepts on held-out data.
- Gold is authored independently of the reader.
- Reader dependencies stay in `rheo-read`; `rheo-reason` stays CPU-only and
  reader-free.

## Phase K2 — predicate/role mapping (blocked on K2.0)

### K2.0 — measurement gate

No K2 frame/role code until this gate is met. The purpose is to locate the
actual bottleneck before building the abstraction.

- [ ] Freeze a held-out Dune dynamic-question set:
      `tests/gold/dune-dynamic-questions.tsv`.
      Cover declared paraphrases, unknown relations, role inversions,
      scope, and negatives. Each row has a gold answer or refusal, with
      page/span. Target 20–40 questions.
- [ ] Wire K1 cue expansion into `parse_plan` for **declared relations only**.
      Do not create relations at query time.
- [ ] Add refusal reasons to `ask --explain`: unknown relation, unknown cue, no
      attestation, role missing, out of scope.
- [ ] Measure answer recall, false accepts, span coverage, and refusal-reason
      distribution against the held-out set.
- [ ] If role binding is the dominant failure, build a 30–50 record
      relation/role gold: active and passive, positive and negative, exact
      spans, refusal cases.
- [ ] Record the decision in `tasks.md` and a decision note.

**Gate:** baseline measured; zero false accepts on admitted rows; the dominant
failure class is known; K2 has a consumer and a gold. If cue expansion closes
most gaps, stop and record K2 as unneeded.

**Falsifier:** most failures are undeclared relations, not role binding. In that
case K5/profile compilation is next, not K2.

### K2.1 — VerbNet frame structure

- [ ] Extend `rheo-read/src/verbnet.rs` to retain `<SYNTAX>` and per-frame
      roles: `NP`, `PP`, `VERB`, `ADV`, preposition, and voice.
- [ ] Preserve multiple frames per class; do not collapse to one primary
      description.
- [ ] Add loader tests for `own-100.1` (`Pivot`/`Theme`) and `bend-45.2`
      (`Agent`/`Patient`).
- [ ] Handle passive frames explicitly or mark them as K3 work.

**Gate:** every retained frame can name its arguments and roles; no frame is
silently dropped.

### K2.2 — role map

- [ ] Add an explicit VerbNet-role → schema-role table:
      `Pivot → agent`, `Theme → patient`, `Agent → agent`,
      `Patient → patient`, and declared equivalents.
- [ ] Unknown role mappings refuse; no heuristic fallback.
- [ ] Bind the map to the schema sorts and arity.
- [ ] Test the possession case: Pivot = Baron, Theme = Alia.

**Gate:** role projection is exact on the relation/role gold; unknown mappings
refuse.

### K2.3 — candidate shape

- [ ] Replace n-gram candidate ids with predicate/role-aware candidates:
      relation, frame, role bindings, page, quote, source, evidence.
- [ ] Keep candidates `Hypothesized`; no candidate is an answer.
- [ ] Preserve the sentence span and the frame/class evidence.
- [ ] Make candidate ordering deterministic.

**Gate:** a candidate can be checked without re-parsing the sentence; every
candidate carries a span and a frame.

### K2.4 — gate and measurement

- [ ] Gate on schema arity/sorts plus a source attestation or definition.
- [ ] Measure role accuracy, causal/event precision, and false accepts against
      the K2.0 gold.
- [ ] Report the delta over the K2.0 baseline.
- [ ] If K2 does not beat the authored baseline, defer it and record the loser.

**Gate:** zero false accepts; role accuracy measured; delta reported.

**Falsifier:** a role is admitted from VerbNet alone; a passive sentence is
misbound; a candidate lacks a span; K2 fails to beat cue expansion plus the
authored profile.

## Phase K3 — pattern grammar

- [ ] Add sentence segmentation and span alignment for reader candidates.
- [ ] Implement patterns for definitions, claims, relations, and explicit
      negation.
- [ ] Cover active and passive relation patterns.
- [ ] Keep multiple parses/senses; do not collapse ambiguity before the gate.
- [ ] Disable any pattern that produces a false accept.
- [ ] Integrate pattern parses with K2 role binding where a frame is present.
- [ ] Build a pattern gold with positive and negative cases.
- [ ] Measure precision/recall per pattern and refusal recall.

**Gate:** every admitted parse has a span; zero false accepts; pattern precision
and recall are reported separately.

**Falsifier:** a pattern invents a relation not supported by the sentence; a
negation is admitted as positive; a passive sentence is inverted; an ambiguous
parse is silently resolved.

## Phase K4 — optional parser/model (conditional)

- [ ] Trigger only after K2–K3 leave a measured recall gap.
- [ ] A local parser or model may propose candidates; the same gate applies.
- [ ] Ablate with and without the parser/model.
- [ ] Report false accepts, latency, memory, and resource cost.
- [ ] Never enable it by default.
- [ ] Record the loser if the gap does not justify it.

**Gate:** measurable recall gain at zero false accepts; cost reported; default
path unchanged.

**Falsifier:** a model candidate is admitted without evidence; the default path
depends on a model; the measured gain is within noise.

## Phase K5 — review loop and profile bootstrapping

- [ ] Add `rheo-read --review` with accept/reject actions and spans.
- [ ] Accepted entries become lexicon/gold/profile data.
- [ ] Rejected entries become negative evidence.
- [ ] Re-read the slice; measure coverage per page and review cost.
- [ ] Add a profile compiler path: propose a new relation, cues, roles, and
      events; review; admit; then `ask` answers it without a Rust change.
- [ ] Keep the profile book-specific; no global weights.
- [ ] Ensure admitted profile data validates against the `.rhl` corpus.
- [ ] Record review cost and the accepted/rejected ledger.

**Gate:** one new relation and one new event are proposed, reviewed, admitted,
and answered with a citation; zero false accepts; review cost measured.

**Falsifier:** a relation is admitted without review; an accepted entry loses
its span; `ask` cannot answer the admitted relation; rejected entries reappear
as truth; review cost swamps the value.

## Definition of done

A held-out Dune question using an undeclared relation can be proposed by the
reader, reviewed with spans, admitted into the profile, and answered by `ask`
with a page citation. Before admission, the same question refuses. The ledger
still distinguishes observed, hypothesized, and unknown. K2 role accuracy, K3
pattern quality, and K5 review cost are measured. The suite is green, and no
query can create schema or truth.

## Do not

- Invent a relation per query.
- Start K2 before the K2.0 gate.
- Admit a VerbNet frame, role, or pattern without evidence.
- Treat candidate count as progress.
- Add a second ontology or a second execution path.
- Put WordNet/VerbNet or a model in `rheo-reason`.
- Let a model admit or execute.
- Claim “dynamic relations” when only cue expansion exists.
