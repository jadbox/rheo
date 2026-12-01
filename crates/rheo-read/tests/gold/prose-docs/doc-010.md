# 2026-11-21 — Query-time schema without predeclared relations

## Question

Should B (query-time schema negotiation) operate with **no predeclared domain
relations or events**, keeping only the general event/role schema?

## Evidence

- `src/bin/rheo-llm/ask.rs` has no runtime `"death"` or `"possession"` branch.
  The only occurrences in `src/` are test fixtures and a help-string example.
  `death` and `possession` are profile data in
  `corpora/profiles/dune/profile.tsv`.
- `ask` requires a profile relation, cue, and attested event before it can
  answer. The profile is a precondition, not a cache.
- K5 `review::propose` is already relation-agnostic: it derives the relation
  from the verb lemma, cues from `cues::forms`, and roles from active/passive
  syntax. It has no relation whitelist.
- K5 accepts `kill` from “Stilgar had killed Agarves.”, appends a profile
  fragment, and `ask` answers `who killed Agarves?` as `Stilgar — p1` with
  `validation: ok`. Before admission the question refuses.
- K2.0 is 31/31 on declared Dune relations; K3 pattern gold is 20/20 at
  precision/recall 1.0. Real Dune text produces 2164 candidate parses.
- `what wisdom is most given?` has no `give` relation, no `wisdom` sort, and no
  aggregation. The cached text has 13 “wisdom” occurrences, mostly possessive,
  and no explicit “gave/give wisdom” sentence.
- The engine is function-free v0.1: no aggregates or comparison by magnitude.

## Constraints

- One complex, one event/role schema, one ledger.
- No domain predicate in the runtime; domain kinds are values.
- The query is an observer. It may propose a cut; it may not admit truth.
- Every admitted relation, event, and role has a span and a gate/review.
- Repeat queries must be idempotent.
- No model in the default path.
- A profile may be a cache or fixture, not a precondition.

## Voices

### Carmack

Make the engine schema-agnostic, not schema-less. Keep `event`, `event_role`,
`entity`, `page`, and `scene`; remove the requirement for `death`, `possession`,
or any domain relation before a question can run. Build the smallest shippable
path: `ask --discover` runs the existing pattern/review pipeline on the
document, shows the ledger, and answers only after admission. Cache accepted
results by document hash and question frame, or every repeat pays extraction
again and can drift. **Falsifier:** discovery without a profile is slower and
costlier than authoring a profile, or it cannot beat the profile on held-out
unknown-relation questions.

### Hiley

A fixed relation table is a shadow manifold, not the process. Removing the
requirement for it is more faithful to the whole. But “no relations” cannot
mean “no schema”: the general event/role algebra is the invariant, and domain
kinds are values inside it. The query selects a cut; the cut must preserve
relation, order, and provenance. Do not replace one static table with a new
ontology per question or a model’s free text. **Falsifier:** the same question
produces incompatible cuts, or a proposed relation cannot be checked against
the text.

### Data

No relation or event is admitted without a span and a review decision. The
engine may propose `give` and `wisdom`; the ledger decides. The text may not
contain an explicit give-wisdom event at all, in which case the correct answer
is still `Unknown`. Removing predeclared relations must not become a license to
confabulate. **Falsifier:** an admitted relation has no citation; a superlative
has no count; a repeated query changes the answer; a rejection reappears.

## Dialectic

Agreement: no domain predicate belongs in the runtime; the general event/role
schema stays; query-time proposals are lawful only through the gate.

Disagreement: Carmack wants a cache and a measured `--discover` path; Hiley
warns that a cache is still a projection but accepts it if revisable; Data
insists the cache is admissible only with spans and review.

Missing evidence: proposal recall/precision on held-out unknown-relation
questions; review cost per admitted relation; repeat idempotence; entity
discovery without a roster; aggregation proof.

## Critique

The phrase “no relations assumed beforehand” conflates three things:

1. no domain predicates in code — already true;
2. no profile precondition — the real change;
3. no schema at all — impossible and undesirable.

The event/role schema is not Cartesian baggage; it is the algebra. The Cartesian
part is requiring a fixed domain table before the query can observe. Also, the
entity roster is another static assumption: B needs entity discovery or a
per-document roster. And “most” is orthogonal: even a perfect relation reader
cannot answer it without a finite aggregation layer.

B without review is open information extraction. B with K5 review is an
observer that proposes and admits.

## Decision

**Accept B as schema-agnostic at the engine boundary.** No domain relation or
event is required before asking; the general `event_role` schema remains.
Keep the profile as an optional cache/fixture of admitted results, keyed by
document and question frame. Do not remove the general schema, the roster
problem, or the gate.

Sequence: **B first**, with **C (aggregation) alongside** for “most/how
many” questions. **A** remains a fixture, not the architecture.

## Tasks

- [ ] Add `ask --discover`: question frame → pattern/reader proposals → review
      ledger → answer only after admission. No profile required.
- [ ] Cache admitted relations/events by document hash and question frame;
      repeated queries return the same ledger.
- [ ] Keep only the general schema in the runtime: `event`, `event_role`,
      `entity`, `page`, `scene`; domain kinds are values.
- [ ] Entity discovery: use a roster when present; otherwise propose aliases
      and require review.
- [ ] Add finite aggregation over admitted events for `most`, `least`,
      `how many`; carry a count proof.
- [ ] Add explicit refusal reasons: unknown relation/frame, no attested event,
      unsupported aggregation, ambiguous roles.
- [ ] Build a held-out set of unknown-relation questions, including
      `what wisdom is most given?`; measure proposal recall, review cost, false
      accepts, and repeat stability.
- [ ] Record the loser: profile-first ask becomes a cache, not a precondition.

## Falsifier

Query-time discovery cannot reach zero false accepts on held-out
unknown-relation questions; review cost exceeds profile authoring; repeat
queries produce different ledgers; entity/event identity cannot be resolved;
or the text has no explicit event and the system answers anyway. Then keep the
profile as a required cache for that domain and refuse the question.

## Sources

- `src/bin/rheo-llm/ask.rs`, `rheo-read/src/review.rs`,
  `rheo-read/src/patterns.rs`
- `corpora/profiles/dune/profile.tsv`, `cues.tsv`, `events.tsv`, `roles.tsv`
- `docs/decisions/0062-role-aware-questions.md`,
  `docs/decisions/0063-dynamic-reader.md`
- `tasks.md` K2.0/K3/K5 evidence
- Cached Dune text: 13 “wisdom” occurrences; no explicit give-wisdom sentence
- Function-free v0.1 constraint in `AGENTS.md`

**Uncertainty:** low on the code/data distinction and the need for the general
schema; medium on whether query-time discovery can be sound without review;
high on whether “most given” has a factual answer in this text.
