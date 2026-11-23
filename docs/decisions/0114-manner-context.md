# 0114 — Manner questions project preceding context

**Status:** Accepted (2026-11-23, measured).
**Context:** `How did Namri die in Dune?` returned the death row
`"The Fremen emitted one outraged squeal, jerked backward, and fell."` — the
fall is the event, but the question asks *how*. The lethal act was two
sentences earlier (Halleck's knife), already on the cited page but outside the
row.

## Law (`rheo-reason::context`)

A manner question keeps its attested event row and adds a **context block**:

- Trigger: closed-class manner openers `how did/was/were/does/do`,
  `in what way`, `by what` (`asks_manner`). `who`, `how many`, `what is`, and
  comparisons are unchanged.
- Projection: walk back from the event sentence, at most `limit` (2) sentences,
  **within the same paragraph** (a blank line stops the walk).
- Accept a preceding sentence when it either
  - names one of the event's participant surfaces, or
  - contains a closed-class causal/manner connective (`because`, `since`,
    `therefore`, `by`, `with`, `through`, `after`, `before`, `when`, `while`,
    `caused`, `using`, `via`, …).
- No relation vocabulary and no event-specific template: the rule works for
  any profile relation (death, possession, employment, …).
- **Origin:** the first known entity surface in the earliest context line that
  is not one of the row's participants is the actor. It is labelled
  `origin (subject in context, not an assertion)` and in JSON as
  `origin: {entity, page, quote, kind: "subject_in_context"}`. This answers
  *who* acted without binding a new role in the ledger.
- Context and origin are labelled `… not an assertion` in text, and
  `context: [{page, quote, kind: "preceding"}]` in JSON. The event row remains
  the only assertion; whitespace is normalized so the line matches the page
  under the certificate's own normalization.

## Measurement

| check | result |
|---|---|
| Dune, `How did Namri die?` | event row `p151` + context `p151` `"In the same movement, Halleck swept ... his own knife aimed directly for the face."`, `"He felt the point bite home ..."`; origin `Gurney Halleck — p151` |
| Dune, `Who died?` | unchanged row list; no context block |
| `tests/ask.rs::a_how_question_projects_preceding_context` | manner question has context and origin; `Who died?` does not |
| `src/context.rs` unit tests | preceding cause accepted; participant/connective accepted; paragraph boundary and unrelated sentence rejected |
| workspace | 35 `ask` tests + 4 context tests pass in the touched targets |

## Boundary and falsifiers

- Context is not a proof of causation; it is the preceding attested prose that
  explains the manner, labelled as context.
- A context line that shares neither a participant nor a connective is not
  shown; a paragraph boundary is never crossed.
- No relation-specific word list; a new relation needs no new code.

**Falsifiers:** a `who` / `how many` answer gains a context block; a context
line comes from another page or paragraph; the output claims context is an
assertion; a relation-specific cue table appears in `context.rs`.

## Sources

- `src/context.rs` (`cause_context`, sentence spans, connectives).
- `src/bin/rheo-llm/ask.rs` (`asks_manner`, `Answer::context`, text/JSON render).
- `tests/ask.rs`.
