# 2026-11-21 — Is K2 the right next step for dynamic relations?

## Question

Should the next reader investment be K2 (VerbNet frame/role mapping), or should
the project first measure query-side gaps and build a relation/role gold?

## Evidence

- Dune profile: **2 declared relations** (`death`, `possession`), 18 entities,
  63 scenes, 7 role-aware events, 327 facts. `who ruled Arrakis?` refuses and
  lists the two relations.
- Ask is a profile compiler: declared relation + cue + role projection + exact
  attestation gate. It does not discover relations.
- K1: **11/11 candidate recall**, admission precision **1.0000**, spans
  **12/12**, candidate precision **0.0094**. The Hiley gold contains 13 claims
  under one predicate, `asserts(argument, claim)`; it has **no relation/role
  triples**.
- K1 candidate ids are n-gram keys (`c_<slug>`), not predicates or frames.
  `Reader::read` emits sentence candidates and never binds arguments.
- `rheo-read/src/verbnet.rs` keeps class id, members, thematic-role names, and
  the frame `primary` description. It discards `<SYNTAX>` and therefore cannot
  map an NP to Agent/Patient/Pivot/Theme.
- VerbNet `own-100.1` (contains `possess`) uses **Pivot/Theme**, not
  Agent/Patient, and has one `NP V NP` frame. It has no passive frame. The
  acceptance sentence is passive: “possessed by that cahueit …”.
- `tasks.md` K2 trigger: a held-out claim needs a role distinction that n-grams
  cannot express. The trigger is written but not instrumented.
- Current suite: **279 tests**, fmt/clippy/test green.

## Constraints

- One event schema: `event_role(event, role, entity)`; no second ontology.
- The query is an observer. Asking must not create schema or truth.
- Candidates are labelled; only an exact gate or review admits.
- Unknown abstains. No model in the default path.
- K2 must earn its keep on a held-out metric, not on the acceptance case that
  already drove the profile.

## Voices

### Carmack

Do not build K2 next. The smallest measurable thing is a held-out question set
plus K1 cue expansion wired into `ask`, restricted to declared relations. That
addresses paraphrase variation now. K2 currently costs a frame parser, a
thematic-role map, passive handling, a new candidate shape, and a new gold —
for a 7-event corpus with no relation/role gold. That is speculative
infrastructure. **Falsifier:** if held-out paraphrases mostly succeed with cue
expansion and the remaining failures are undeclared relations, K2 will not move
the answer metric.

### Hiley

The direction is right, but K2 is a shadow, not the whole. VerbNet frames
represent surface argument structure; the event and its roles are prior. Mapping
frames to schema roles is lawful only if it preserves the relation across voice,
paraphrase, and event identity. Do not let a VerbNet class become a second
ontology or a new predicate per verb. A profile compiler that proposes
relations, roles, and events as one projection is closer to the complex than K2
alone. **Falsifier:** if role labels are unstable across active/passive or
paraphrase, the projection is not lawful.

### Data

There is no evidence to certify K2. The only role-annotated corpus is 7 Dune
events; the Hiley gold has no role triples. K2 would be a plausible completion.
Build a held-out relation/role gold first: active and passive, positive and
negative, spans, refusals. Keep the gate exact. **Falsifier:** one admitted role
without a span or gold match; one role claimed from VerbNet alone.

## Dialectic

Agreement: keep one role-aware event schema, profile data, and the exact gate;
do not invent relations per query.

Disagreement: Carmack defers K2; Hiley treats frame/role mapping as a lawful
component but not a standalone phase; Data refuses K2 without gold. The
resolution is sequencing: measure the query-side gap, then fund K2 only if role
binding is the dominant failure.

Missing evidence: refusal-reason distribution on held-out Dune questions;
paraphrase recall of declared relations; role accuracy on active/passive
sentences; review cost per admitted relation.

## Critique

“Dynamic relations” conflates three different problems:

1. **Cue paraphrase** — mapping new wording to a declared relation (K1).
2. **Role binding** — mapping arguments to roles (K2).
3. **Schema acquisition** — proposing a new relation, cues, roles, and events
   (K3 + K5).

K2 addresses only (2). It is not the dynamic-relations plan; it is one component.
The unexamined assumption is that relation count is the bottleneck. The likely
bottleneck is profile authoring. That must be measured before K2 is scheduled.

The current K2 plan also needs changes before implementation:

- retain VerbNet `<SYNTAX>` and per-frame roles;
- add a VerbNet-role → schema-role map (Pivot/Theme is not Patient/Agent);
- handle passive voice or declare it K3 work;
- replace n-gram candidate ids with predicate/role-aware candidates;
- add a relation/role gold with negatives and spans;
- keep K2 candidate-only until the gate or review admits.

## Decision

**Accept the direction; defer K2 as the next standalone phase.** Reframe K2 as a
component of a profile compiler, funded only after a measured role-binding gap
and a relation/role gold. Reject per-query schema invention: it makes the query
a creator, breaks idempotence, and destroys the ledger distinction.

Next move: run a measurement window.

- [ ] Freeze a held-out Dune dynamic-question set: declared paraphrases, unknown
      relations, role inversions, scope, and negatives; gold answer or refusal,
      with page/span.
- [ ] Wire K1 cue expansion into `parse_plan` for declared relations only.
- [ ] Add refusal reasons to `--explain`: unknown relation, unknown cue, no
      attestation, role missing, out of scope.
- [ ] Measure answer recall, false accepts, span coverage, and refusal-reason
      distribution.
- [ ] Build a 30–50 record relation/role gold only if role binding is the
      dominant gap.
- [ ] If K2 proceeds, implement frame syntax, role mapping, and passive handling
      behind that gold; zero false accepts.
- [ ] Record the decision in `tasks.md` and a decision note.

## Falsifier

- Cue expansion closes most held-out paraphrase gaps with zero false accepts →
  K2 is not next.
- Most failures are undeclared relations → the profile compiler/K5 is next, not
  K2.
- K2 cannot beat the authored baseline on held-out role accuracy → drop K2.
- K2 role labels fail passive voice or require per-sentence rules → defer until
  K3.

## Loser

- “K2 as the next standalone phase” — deferred pending a consumer and gold.
- “Induce a relation per query” — rejected; violates query idempotence and the
  single ledger.

## Sources

- `corpora/profiles/dune/profile.tsv`, `events.tsv`, `roles.tsv`,
  `narrative.rhl`
- `src/bin/rheo-llm/ask.rs` (`parse_plan`, `gate_events`)
- `rheo-read/src/reader.rs`, `rheo-read/src/verbnet.rs`
- `docs/decisions/0060-wordnet-verbnet-reader.md`,
  `docs/decisions/0062-role-aware-questions.md`
- `tasks.md` Phase K, Phase M
- VerbNet 3.3 `own-100.1.xml`
- Measured K1 and Dune gates in the decisions above

**Uncertainty:** low on the phase mapping and plan gaps; medium on whether K2
can reach zero false accepts without review; high on whether any automatic
schema acquisition is worth its cost before a second book.

## Outcome (K2.0/K3/K5)

The measurement window ran before K2. `tests/gold/dune-dynamic-questions.tsv`
has 31 questions; the result is **31/31 exact, zero false accepts**. Broad cue
expansion proposed 3358 cues; the admitted lexicon keeps 43 from 13 seeds and
drops ownership and death false friends. K2 frame/role mapping was **deferred**
because role binding was not the dominant failure. K3 pattern gold is 20/20 at
per-pattern precision/recall 1.0. K5 review turns an accepted `kill` proposal
into profile/event/role/narrative fragments; `ask` answers `who killed
Agarves?` as `Stilgar — p1` with `validation: ok`. K4 is deferred by its recall
trigger. See `docs/decisions/0063-dynamic-reader.md`.
