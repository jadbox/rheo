# 0074 — A yes/no claim compares slots, not names

**Status:** Accepted (2026-11-22).
**Context:** routing `confirm that …` to the yes/no handler exposed a soundness
bug: the handler checked that both entities appeared *somewhere* in an event's
roles.

## Evidence

```text
Did Stilgar kill Agarves?   yes: kill — p1 — "Stilgar had killed Agarves."
Did Agarves kill Stilgar?   yes: kill — p1 — "Stilgar had killed Agarves."   ← false
```

The reverse of every true claim was confirmed. A tool that confirms the reverse
is worse than one that refuses.

## Rule

Each entity is assigned the slot its position implies:

- after `by` (when `by` follows the verb) → `agent`;
- before the verb → subject: `patient` if the clause is passive, else `agent`;
- after the verb → `patient`.

The event must fill those slots. Names appearing in other slots do not count.

## Gate

- `Did Agarves kill Stilgar?` → `unknown`.
- `Confirm that Agarves killed Stilgar.` → `unknown`.
- `Was Agarves killed by Stilgar?` → `yes`.
- `Did Stilgar kill Agarves?` → `yes`.

Pinned in `query_answers_without_a_profile`.

## Falsifier

Any reversed pair returning `yes`. The reverse test is the first row of the
yes/no gold and the reason the `confirm that` route is safe.
