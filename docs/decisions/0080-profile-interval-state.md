# 0080 — Profile interval state model

**Status:** Accepted (2026-11-22).
**Context:** `0077` deferred the interval state model until a corpus asserted a
**return**, not merely later activity. The synthetic
`alive → dead → alive` fixture supplies that corpus. The engine already supports
intervals (`0044`); the profile path did not.

## Model

A profile declares a state relation with `state` instead of `relation`:

```text
state	alive	alive states	alive|living|returned	patient
state	dead	dead states	dead|died	patient
```

Events are the usual attested rows: `alive p1`, `dead p2`, `alive p3`, each with
`patient=alice`. `--as-of N` selects, per entity, the latest state event at or
before page N across **all** state relations. The answer is the state relation
that event belongs to:

| as of | latest event | answer |
|---|---|---|
| p1 | `alive p1` | `who is alive?` → Alice |
| p2 | `dead p2` | `who is dead?` → Alice; `who is alive?` → none |
| p3 | `alive p3` | `who is alive?` → Alice; `who is dead?` → none |

The interval is derived, never stored: its start is the state event page, its
end is the page before the next state event of the same entity, or open. The
print is `state: alive p1–p1`, `state: dead p2–p2`, `state: alive p3–open`.
The temporal caveat is the `State` profile from `schema::temporal`, not the
event sentence.

A tie (two state events for one entity on the same page) is ambiguous and is
dropped, not resolved silently. An entity with no state event at or before N has
no state; it is not assumed alive.

## Gate

`tests/ask.rs::profile_state_interval_answers_as_of` builds the synthetic
corpus and checks p1 alive, p2 dead, p2 alive empty, p3 alive open, p3 dead
empty, the JSON `as_of` field and interval note, and a byte-identical rebuild.
`--as-of` beyond the last page, or on a profile with no state relation, refuses.

## Falsifiers

- A state answer that disagrees with the latest attested state event.
- A tie resolved silently to one side.
- A stored interval that diverges from a from-scratch rebuild.
- An assumed `alive` before the first state event.

## Losers

- **Stored intervals.** They duplicate the event table and can drift; the
  interval is a projection.
- **An implicit initial state.** Absence of a state event is `Unknown`, not
  `alive`.
- **A separate timeline store.** One event table, one projection.

## Consequences

- `0077`'s deferred item is met for profiles that declare state relations.
- Dune has no `alive` relation, so `--as-of` on Dune refuses; the trigger was a
  return corpus, and the synthetic fixture is that corpus.
- The profile path now has two shapes: a punctual event table and a state
  timeline over it.
