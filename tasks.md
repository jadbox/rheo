# Tasks — recurrence and closure (2026-11-22)

**Archived ledger:** [`docs/archive/tasks-2026-11-22.md`](./docs/archive/tasks-2026-11-22.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/brainstorming/2026-11-22-next-level.md`](./docs/brainstorming/2026-11-22-next-level.md),
[`docs/decisions/0072-agent-json.md`](./docs/decisions/0072-agent-json.md),
[`0073`](./docs/decisions/0073-document-structure.md),
[`0076`](./docs/decisions/0076-kind-admission.md).

**Goal.** An answer states the conditions under which it is **complete**, for
any kind of fact — not only death. The answer carries five qualifications:
match, closure, temporal profile, later activity, boundary. Counterfactuals are
`branch`/`retract`, not `ask`.

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains.

**Plan state:** 344 tests, strict-green. Daily path and agent contract done
(`0067`, `0072`); structure and scope done (`0073`, `0075`); kind admission done
(`0076`). The document-reference refusal is implemented, uncommitted.

## Order

1. **Closure for class/term questions.** When the answered subject is a term or
   category rather than a named entity, add: “these are the rows the cue admits;
   a later case not so labelled is outside”. Consumer: “when did world wars
   end?” and any class question. Gate: a fixture where the cue admits two rows
   and a third case uses a different label; the third is not counted and the
   caveat names the boundary.
2. **Later activity.** For each entity in an answer, list later events or
   mentions inside the scope as `later activity: pN (kind)`, worded as activity,
   never recovery. Consumer: Duncan Idaho returns; any recurrence. Gate: a
   corpus with a return; the answer lists the later span and does not say
   “recovered”. Trigger to build: the first corpus with a verified recurrence.
3. **Temporal profile in the schema.** Declare `event | state | process` per
   kind in `schema.rs`; derive the persistence caveat instead of printing
   generic prose. `death` is an event, `alive` a state, `end` an event whose
   effect is a state. Gate: the caveat matches the declared profile for three
   kinds; an undeclared profile refuses the caveat.
4. **Interval state model.** `dead(X)` begins at the death event and ends at an
   attested `alive(X)`; a state change is an interval boundary, not a
   contradiction (`0044`). Consumer: a corpus that asserts a return. Gate:
   alive/dead intervals in the certificate; retraction restores the state hash.
   Trigger: item 2 finds a return in a real corpus.

Each item ships alone and can be dropped.

## Done

- Document reference: “in this book / this file / the document’s title” is a
  no-op; a foreign document name refuses with “one document per question
  (cross-document is not supported)” on both paths.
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
say otherwise; or a foreign document is answered from this ledger. The second is
now refused. The first is what items 1–4 fix.

## Definition of done

A user asks a question about one document, gets rows with pages and quotes, and
sees (a) what the cue matched, (b) what the set excludes by label, (c) whether
the fact is an event or a state, (d) later activity in scope, and (e) the page
boundary — or `unknown` with the missing link.
