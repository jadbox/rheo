# Tasks — recurrence and closure (2026-11-22)

**Archived ledger:** [`docs/archive/tasks-2026-11-22.md`](./docs/archive/tasks-2026-11-22.md).
**Design:** [`docs/whitepaper.md`](./docs/whitepaper.md),
[`docs/brainstorming/2026-11-22-next-level.md`](./docs/brainstorming/2026-11-22-next-level.md),
[`docs/decisions/0072-agent-json.md`](./docs/decisions/0072-agent-json.md),
[`0073`](./docs/decisions/0073-document-structure.md),
[`0076`](./docs/decisions/0076-kind-admission.md),
[`0077`](./docs/decisions/0077-answer-qualifications.md),
[`0078`](./docs/decisions/0078-qa-pass.md).

**Goal.** An answer states the conditions under which it is **complete**, for
any kind of fact — not only death. The answer carries five qualifications:
match, closure, temporal profile, later activity, boundary. Counterfactuals are
`branch`/`retract`, not `ask`.

> **One complex, two projections, one order, one ledger.**
> A fact is a distinction; a rule is its flux; a query is an observer
> idempotent; a proof is the shadow it casts.
> Form, not magnitude. Observed never upgrades; inference is labelled; unknown
> abstains.

**Plan state:** 353 tests, strict-green. All five items are done or explicitly
deferred; the working tree is clean. Daily path and agent contract done (`0067`,
`0072`); structure and scope done (`0073`, `0075`); kind admission done
(`0076`); qualifications done (`0077`); QA pass done (`0078`).

## Order

1. **Closure for class/term questions** — when the answered subject is a term or
   category rather than a named entity, add: “these are the rows the cue admits;
   a later case not so labelled is outside”. One sentence, both paths.
   *Done:* discovery `Definition`/concept answers carry the note; the profile
   caveats and JSON carry it for every relation. Gate: a definition answer and a
   concept-entity answer each print it; a named-entity answer does not.
2. **Later activity** — for each entity in the answer, list later events or
   mentions in scope as `later activity: pN (kind)`. *Done:* both paths, over the
   scoped graph (discovery) and all admitted relation events (profile). Dune:
   `who was possessed?` → `later activity: Alia — p185 (death)`. Gate: the
   possession/kill fixture lists p2; “recovered” never appears.
3. **Temporal profile in the schema** — declare `event | state | process` per
   kind, so the caveat is derived, not generic prose. `death` is an event;
   `alive` is a state; “end” is an event whose effect is a state. *Done:*
   `schema::temporal` + `Temporal::caveat`; `alive`/`dead` states, `depend`/
   `support` processes, undeclared defaults to event. Gate:
   `temporal_profiles_are_declared`; the event caveat prints.
4. **Interval state model** — only when a corpus demands finality: `dead(X)` from
   the death event, `alive(X)` ending it. The engine already supports this
   (`0044`); the profiles do not encode it. Trigger: a corpus that asserts a
   **return**, not merely later activity. Dune has later activity, not a return,
   so this stays deferred.

5. **QA pass over useful user queries** — fiction and non-fiction, varying
   complexity. *Done:* 48 queries over Dune, the HTML5 Cookbook, the Rust Book,
   and the Bohm/Hiley scan; ledger in
   [`docs/decisions/0078-qa-pass.md`](./docs/decisions/0078-qa-pass.md). No
   unsatisfied reasonable query. Fixed: copula definitions, passages for a
   phrase with no definition, document self-reference, unresolved objects,
   profile `first`/threshold, longest alias, passive subject, and closed-class
   capitals (`Which` is not an entity), and a profile falls back to discovery
   for a shape it cannot express. Gate: the ledger; the new tests in
   `rheo-read/tests/query.rs`, `patterns.rs`, and `tests/ask.rs`.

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
