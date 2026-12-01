# 0077 — Answer qualifications

**Status:** Accepted (2026-11-22).
**Context:** an answer listed the rows a cue admitted and called that the answer.
A death row could be read as finality; a later conflict not labelled a “world
war” was outside the set without saying so; a character's later appearances were
invisible.

## Decisions

**Closure.** When the answered subject is a term or category — a `what is`
definition, or an entity whose label is a common noun — the answer carries:
“the set is what the cue admits; a case not labelled this way is outside.” A
capitalised named entity does not get it: it is a particular, not a class. The
profile path carries it as a caveat for every declared relation.

Gate: `What is process?` carries the note; `Who is Alia?` does not.

**Later activity.** For every row's entities, later events in scope are listed as
`later activity: X — pN (kind)`. Wording is activity, never recovery: a mention
is not a return. Discovery computes it over the scoped graph; the profile path
computes it over all admitted relation events, not only the asked relation.

Measured on Dune: `who was possessed?` → `later activity: Alia — p185 (death)`.
Alia is possessed at p79 and dies at p185; the answer now shows the connection
without claiming she recovered.

Gate: a fixture where Alia is possessed on p1 and killed on p2 lists p2; the word
“recovered” never appears.

**Temporal profile.** `schema::temporal(kind)` declares `event`, `state`, or
`process`, and the caveat is derived from it:

| profile | caveat |
|---|---|
| event | each row is an attested event at its page; persistence is a separate claim |
| state | each row is an attested state where cited; an unstated change is not excluded |
| process | each row is an attested process; its extent is not stated |

An undeclared kind defaults to event. `alive`/`dead` are states, `depend` and
`support` processes, `kill` an event.

Gate: `temporal_profiles_are_declared` pins the three mappings and the default;
`how many summarize events` prints the event caveat.

**Deferred.** The interval state model (`dead(X)` from a death, `alive(X)` ending
it, `0044`) waits for a corpus that asserts a **return**, not merely later
activity. Dune has later activity, not a return.

## Fixed on the way

- `remain` is an attested kind, so `how many remain events` was read as a
  comparison and refused. A comparison now requires exactly two scopes; the
  comparison words are kept in the normal question.
- `Verdict::Entities` rows carried no event id, so later activity could not see
  them; `EntityRow` now carries the event id.

## Losers

- **Per-kind caveats** (a death sentence, a war sentence). The profile is data;
  the caveat is derived.
- **Calling later activity “recovery”.** A mention is not a return.
- **“Counterfactual” for a later fact.** A recovery is an actual event; a
  counterfactual is a `branch` hypothesis.

## Falsifier

A reader takes an answer as final or world-complete when the qualifications say
otherwise. A row described as recovery without an attested return retires the
later-activity wording.
