> **Archived 2026-11-21.** Dynamic-reader ledger, preserved for history.
> Current ledger: [`../../tasks.md`](../../tasks.md).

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

**Plan state:** K0/K1/K3/K5 done; K2 deferred by its measurement gate; K4
deferred by its recall trigger. Phases A–M and the role-aware Dune ask are
complete. **292 tests**, fmt/clippy/test green.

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
- K3 pattern gold: 24 rows, 20 parses, precision/recall 1.0 per pattern.
- K5 review: proposals → accept/reject ledger → profile/events/roles/narrative
  fragments; a reviewed `kill` relation answers `who killed Agarves?` with
  `Stilgar — p1` and `validation: ok`.

## Current limits

| Problem | Owner | Current state |
| --- | --- | --- |
| New wording → declared relation | K1 cue expansion + reviewed cues | wired |
| Arguments → roles | K3 active/passive patterns; K2 VerbNet frames | patterns done; K2 deferred |
| New relation, cues, roles, events | K5 review/profile compiler | done for a reviewed slice |
| Open-domain relation discovery | none | refuses; no model default |

K2 is a component, not the whole plan. Do not start it without a relation/role
gold where the surface verb is the event predicate.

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

- [x] Freeze a held-out Dune dynamic-question set:
      `tests/gold/dune-dynamic-questions.tsv` — 31 questions, 17 answer,
      3 empty, 11 refuse.
- [x] Wire K1 cue expansion into `parse_plan` for **declared relations only**.
      `corpora/profiles/dune/cues.tsv` (43 admitted cues, 13 seeds) is generated
      by `rheo-read --seeds`; the profile names it with `cue_lexicon`.
- [x] Add refusal reasons to `ask --explain`: unknown relation, unknown cue, no
      attestation, role missing, out of scope. Negation refuses explicitly.
- [x] Measure answer recall, false accepts, span coverage, and refusal-reason
      distribution against the held-out set. **31/31 exact; zero false accepts;
      every admitted row has a page; `validation: ok`.**
- [x] If role binding is the dominant failure, build a 30–50 record
      relation/role gold. **Not triggered:** cue association and query-side
      role parsing closed the measured gaps.
- [x] Record the decision in `tasks.md` and a decision note.

**Gate:** met. Baseline measured; zero false accepts; dominant failure class
known. The acceptance set shows the remaining gap is undeclared relations, not
frame/role binding.

**Measurement.**

```text
dune dynamic: questions=31 passed=31 failed=0
```

- 17 answer, 3 empty, 11 refuse.
- Cue gaps before expansion: `who perished?`, `who passed away?` (2).
- False friends rejected by review: `who owned Alia?`, `who held Alia?`,
  `who had possession of Alia?` (3).
- Role parse gap fixed: `who does Baron Harkonnen possess?`.
- Negation refused: `who was not possessed?`,
  `who was possessed and did not die?`.
- Broad K1 expansion proposed **3358 cues**; the admitted lexicon keeps
  **43**. The broad set included ownership (`own/have/hold`) and death
  false friends (`go/pass/exit/expire`); review removed them.

**Decision: defer K2.1–K2.4.** Frame/role mapping is not the measured
bottleneck for declared relations. The trigger is a 30+ relation/role gold
where the surface verb is the event predicate, or a K5 profile-compiler
consumer that needs frame proposals. The loser is “K2 as the next standalone
phase.”

**Falsifier:** most failures are role-binding failures, not undeclared
relations. In that case K2.1–K2.4 resume; otherwise K3/K5 are next.

- [x] **K2.1–K2.4 — deferred by K2.0.** Frame structure, role map, candidate
      shape, and role gate are not scheduled. Trigger: a 30+ relation/role gold
      where the surface verb is the event predicate, or a K5 consumer that needs
      frame proposals.

**Deferred backlog.**

- VerbNet `<SYNTAX>` and per-frame roles, including passive frames.
- Explicit VerbNet-role → schema-role map (`Pivot → agent`, `Theme → patient`).
- Predicate/role-aware candidate shape with spans.
- Schema-arity + source gate; zero false accepts; delta over K2.0.

**Falsifier:** K2 role accuracy beats the authored/pattern baseline on a
held-out relation/role gold with zero false accepts. Until then, K2 stays
deferred.

## Phase K3 — pattern grammar (done)

- [x] Add sentence segmentation and span alignment for reader candidates.
      `PatternParse` carries page and sentence; `parse_text` walks pages.
- [x] Implement patterns for definitions, claims, relations, and explicit
      negation: `definition`, `has`, `requires`, `depends_on`, `relation_active`,
      `relation_passive`, `negation`.
- [x] Cover active and passive relation patterns; voice selects the role order.
- [x] Keep multiple parses; multiple cues produce multiple rows. Definition
      cue verbs are reserved for the definition pattern; passive verbs are not
      re-parsed as active.
- [x] Disable any pattern that produces a false accept. The gold has zero false
      accepts; real-text parses remain candidates until review.
- [x] Integrate pattern parses with K2 role binding where a frame is present.
      **Not applicable: K2 is deferred.** Pattern roles come from explicit
      active/passive syntax.
- [x] Build a pattern gold with positive and negative cases:
      `tests/gold/pattern-gold.tsv` — 24 rows, 20 parses, 4 refusals.
- [x] Measure precision/recall per pattern and refusal recall.

**Evidence.**

```text
pattern gold: rows=24 expected=20 actual=20 matched=20 precision=1.0000 recall=1.0000
  definition: expected=3 actual=3 matched=3
  depends_on: expected=2 actual=2 matched=2
  has: expected=1 actual=1 matched=1
  negation: expected=5 actual=5 matched=5
  relation_active: expected=5 actual=5 matched=5
  relation_passive: expected=3 actual=3 matched=3
  requires: expected=1 actual=1 matched=1
```

**Gate (met):** every parse has a page/sentence span; zero false accepts on the
gold; precision and recall are reported per pattern. Real-text parses are
candidates, not admissions: the full Dune text produces 2164 parses, dominated
by `relation_active`; the review ledger is the gate.

**Falsifier:** a pattern invents a relation not supported by the sentence; a
negation is admitted as positive; a passive sentence is inverted; an ambiguous
parse is silently resolved.

## Phase K4 — optional parser/model (deferred)

- [x] **K4 — deferred by the recall trigger.** K2.0 dynamic questions are 31/31;
      K3 pattern gold is 1.0/1.0; no measured recall gap justifies a parser or
      model. Trigger: a held-out gap that a local parser/model closes at zero
      false accepts. Record the loser: no model is added; the default path is
      unchanged.

**If triggered:** propose candidates, apply the same gate, ablate with and
without, report false accepts/latency/memory, never enable by default.

**Falsifier:** a model candidate is admitted without evidence; the default path
depends on a model; the measured gain is within noise.

## Phase K5 — review loop and profile bootstrapping (done)

- [x] Add `rheo-read --review` with accept/reject actions and spans. Decisions
      are a TSV (`accept p1`, `reject p1`); the ledger records page and quote.
- [x] Accepted entries become lexicon/gold/profile data:
      `profile.fragment.tsv`, `events.fragment.tsv`, `roles.fragment.tsv`.
- [x] Rejected entries become negative evidence in `review.tsv`.
- [x] Re-read the slice; measure coverage per page and review cost:
      `coverage.tsv`, `review: proposals=N accepted=A rejected=R pending=P pages=`.
- [x] Add a profile compiler path: propose a new relation, cues, roles, and
      events; review; admit; then `ask` answers it without a Rust change.
- [x] Keep the profile book-specific; no global weights.
- [x] Ensure admitted profile data validates against the `.rhl` corpus:
      `narrative.fragment.rhl` with event, kind, page, scene, order, quote, and
      role facts; the review test validates it and `ask` reports `validation:
      ok`.
- [x] Record review cost and the accepted/rejected ledger.

**Evidence.**

```text
review: proposals=1 accepted=1 rejected=0 pending=0 pages=1
ask before admission: refusal (exit 1)
ask after admission: who killed Agarves? -> Stilgar — p1
validation: ok
review tests: 3 passed
$ cargo test --workspace
292 passed
```

fmt/clippy are clean. The Dune dynamic test runs when the local PDF is present
and skips otherwise; the K1/K3/K5 reader tests skip when WordNet/VerbNet or the
book text is absent.

The accepted relation is `kill` with roles `patient=agarves` and
`agent=stilgar`; the profile fragment is appended to a test profile, the
narrative fragment is checked, and `ask` answers the new question with a page
citation. Rejecting the same proposal leaves no relation line and keeps the
negative ledger row.

**Gate (met):** one new relation and one new event are proposed, reviewed,
admitted, and answered with a citation; zero false accepts; review cost
measured.

**Falsifier:** a relation is admitted without review; an accepted entry loses
its span; `ask` cannot answer the admitted relation; rejected entries reappear
as truth; review cost swamps the value.

## Definition of done

A held-out Dune question using an undeclared relation can be proposed by the
reader, reviewed with spans, admitted into the profile, and answered by `ask`
with a page citation. Before admission, the same question refuses. The ledger
still distinguishes observed, hypothesized, and unknown. K3 pattern quality
and K5 review cost are measured; K2 and K4 are deferred with triggers. The
suite is green, and no query can create schema or truth.

## Do not

- Invent a relation per query.
- Start K2 before the K2.0 gate.
- Admit a VerbNet frame, role, or pattern without evidence.
- Treat candidate count as progress.
- Add a second ontology or a second execution path.
- Put WordNet/VerbNet or a model in `rheo-reason`.
- Let a model admit or execute.
- Claim “dynamic relations” when only cue expansion exists.
