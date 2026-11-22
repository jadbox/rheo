# Tasks — live plan (2026-11-22)

**Archived ledgers:** [`docs/archive/tasks-2026-11-22.md`](./docs/archive/tasks-2026-11-22.md),
[`docs/archive/tasks-2026-11-22-qualifications.md`](./docs/archive/tasks-2026-11-22-qualifications.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/decisions/0077-answer-qualifications.md`](./docs/decisions/0077-answer-qualifications.md),
[`docs/decisions/0078-qa-pass.md`](./docs/decisions/0078-qa-pass.md).

**Plan state:** no active item. 353 tests, strict-green; daily 25/25; agent
27/27 citations, 0 false confirmations. The five items of the recurrence and
closure ledger are done or explicitly deferred. Three candidate probes borrowed
from DisCoCirc await a measured gate (below).

## Deferred

- **Interval state model.** `dead(X)` from a death event, `alive(X)` ending it.
  The engine supports it (`0044`); the profiles do not encode it. Trigger: a
  corpus that asserts a **return**, not merely later activity. Dune has later
  activity, not a return.

- **K2 VerbNet role mapping / K4 parser.** Trigger: a 30+ relation/role gold
  where the surface verb is the event predicate, or a measured recall gap that
  no lexical rule closes (`0063`).

## What is worth borrowing (DisCoCirc; candidates, not adopted)

Source: the Medium article *Talking quantum circuits* and
[`2301.10595`](https://arxiv.org/abs/2301.10595). The circuit/vector algebra is
not adopted; the engine stays symbolic. These are probes, not features. Each
ships alone, can be dropped, and changes the default path only when its gate is
met.

1. **Discourse-reference resolver.** *Why:* Dune's ledger leaves **11,099**
   pronouns unresolved; a pronoun subject loses the event role.
   *Build:* deterministic, evidence-gated antecedent resolution over
   `pronouns.tsv`/`identity_candidates.tsv`; constraints are kind, role, scope,
   and distance; abstain on ambiguity; no model.
   *Real-use test:* 100 unresolved Dune pronouns with human-resolved
   antecedents, plus 20 currently-lost questions (`who possessed her?`,
   `who did she kill?`) through the real `ask` path.
   *Gate:* resolution precision ≥ 0.95; answer accuracy improves on ≥ 20% of the
   pronoun questions; zero false confirmations; no wrong role binding.
   *Falsifier:* one wrong binding or false yes/no, or precision below the
   abstention baseline. Delete the resolver.

2. **Narrative projection.** *Why:* the event graph is a table; a 2D entity ×
   time view may make continuity inspectable.
   *Build:* read-only projection for `--overview`/FoldView; entities as wires,
   events as boxes, order preserved; no new semantics.
   *Real-use test:* Dune p1–p191 and HTML5 chapters 1–10; assert every admitted
   event, role, page, and span appears exactly once; the 25 daily and 48 QA
   answers are byte-identical.
   *Gate:* 100% preservation, 0 answer changes, p95 build ≤ 50 ms and ≤ 2× the
   overview size; a reader can spot a continuity error the table hides.
   *Falsifier:* a dropped row, any answer change, or no inspection win. Keep it
   as a dev tool only, or drop it.

3. **Circuit normal form as a canonicalization check.** *Why:* DisCoCirc
   quotients grammar bureaucracy; rheo already canonicalizes atoms and proof
   hashes.
   *Build:* compare one long sentence with several short sentences (and resolved
   pronouns) as the same fact.
   *Real-use test:* the HTML5 paraphrase corpus and Dune paragraphs; a fact
   stated two ways must share a canonical key; different facts must not.
   *Gate:* measured node/edge reduction > 0 with 100% proof-check preservation
   and zero false merges.
   *Falsifier:* a false merge or a failed proof check. If existing
   canonicalization already gives 100%, the probe returns 0 and is dropped.

## Done

- Closure on term answers, later activity on both paths, temporal profile from
  the schema, and a 48-query QA ledger over four documents (`0077`, `0078`).
- Document reference is a no-op; a foreign document refuses; a profile falls
  back to discovery for a shape it cannot express.
- LLM tool contract: [`rheo.tools.md`](./rheo.tools.md).

## Guardrails

- One document per question; one ledger.
- Every answer keeps rows, spans, and the proof obligation.
- No model in the default path; no summary, no paraphrase.
- A caveat is a fact about the answer, not a mood: it must be derivable from the
  ledger.
- No per-kind code branch outside the declared schema.

## Falsifier

A reader takes an answer as final or as world-complete when the qualifications
say otherwise; or a foreign document is answered from this ledger. A natural
question is answered wrongly, or refused where the document attests it.

## Definition of done

A user asks a question about one document, gets rows with pages and quotes, and
sees (a) what the cue matched, (b) what the set excludes by label, (c) whether
the fact is an event or a state, (d) later activity in scope, and (e) the page
boundary — or `unknown` with the missing link.
