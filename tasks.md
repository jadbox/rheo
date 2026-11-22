# Tasks — live plan (2026-11-22)

**Archived ledgers:** [`docs/archive/tasks-2026-11-22.md`](./docs/archive/tasks-2026-11-22.md),
[`docs/archive/tasks-2026-11-22-qualifications.md`](./docs/archive/tasks-2026-11-22-qualifications.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/decisions/0077-answer-qualifications.md`](./docs/decisions/0077-answer-qualifications.md),
[`docs/decisions/0078-qa-pass.md`](./docs/decisions/0078-qa-pass.md).

**Plan state:** no active item. 352 tests, strict-green; daily 25/25; agent
27/27 citations, 0 false confirmations. The five items of the recurrence and
closure ledger are done or explicitly deferred.

## Deferred

- **Interval state model.** `dead(X)` from a death event, `alive(X)` ending it.
  The engine supports it (`0044`); the profiles do not encode it. Trigger: a
  corpus that asserts a **return**, not merely later activity. Dune has later
  activity, not a return.

- **K2 VerbNet role mapping / K4 parser.** Trigger: a 30+ relation/role gold
  where the surface verb is the event predicate, or a measured recall gap that
  no lexical rule closes (`0063`).

## Done

- Closure on term answers, later activity on both paths, temporal profile from
  the schema, and a 39-query QA ledger over four documents (`0077`, `0078`).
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
