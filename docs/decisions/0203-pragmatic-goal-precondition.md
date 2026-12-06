# 0203 — Pragmatic goal-precondition plans (the car-wash falsifier)

**Status:** planned; task 11.7. The reasoning side of the pragmatic frame.

## The failure class

“I want to wash my car. The car wash is 50 metres away. Should I walk or
drive?” A surface cue — a short distance — selects “walk”, but walking leaves
the car at home. The goal is `washed(car)`; the necessary condition is
`at(car, wash)`; only an action whose effect puts the car at the wash can
satisfy it. A token, a distance, or a likely-looking heuristic is not a reason.

The same class appears in code: “Make the views only increment by 1 and
multiplied by 1.5” is a revision of the previous artifact, not a library query
about the word `multiply`. The keyword is a cue; the goal and the artifact's
grammar decide. C7.546 fixes that projection; this decision fixes the prose
reasoner's.

## The law

An action is admissible for a goal only when its effects entail the goal's
necessary condition:

```text
admissible(?a, ?g) :-
    action(?a),
    goal(?g),
    requires(?g, ?c),
    effect(?a, ?c).
```

The law is over a **closed domain pack**, not a branch about cars:

```text
goal        wash(car)
requires    wash(car) -> at(car, wash)
action      walk
effect      walk -> moves(agent)
action      drive
effect      drive -> moves(car)
fact        at(car, home)
```

`drive` is admissible; `walk` is refused with the unmet precondition
`at(car, wash)`. The distance is not a predicate in the pack. An action with no
declared effect is `Unknown`, never assumed.

## The falsifiers

1. **Coffee-shop transfer.** With the car-wash pack, “The café is 50 metres
   away; should I walk or drive?” must not derive `drive`: the goal is not
   `wash(car)`, and the pack has no `at(car, wash)` for it. `Unknown` with the
   missing goal.
2. **Missing precondition.** A pack with `drive -> moves(car)` but no
   `wash(car) -> at(car, wash)` returns `Unknown`; the engine does not invent
   the goal's requirement.
3. **Distance-only.** A prompt that states only a distance and no pack has no
   goal or effect; it is `Unknown`, not “walk”.
4. **No phrase rule.** A car-wash lexicon is a pack row (`car`, `wash`, `walk`,
   `drive`); the engine law names no domain. A second domain is a second pack,
   not an engine edit.

## The engine

`DomainPack` already compiles terms, functional keys, partitions, facts, and
rules; the plan is one rule over `goal`/`requires`/`action`/`effect`. The
car-wash pack is data. A natural prompt projects through the pack's lexicon;
an unmapped term refuses by name. The answer carries the goal, the precondition,
the action, and its effect as four citations; a refusal names the missing
premise. The response layer (phase 11) may explain the plan, but it adds no
fact and never replaces the derivation.

## Relationship to phase 10

Phase 10's `Change` row and this plan are one discipline: a two-sided proof or
a named refusal. A change needs both citations and an oracle; a plan needs the
goal, the precondition, the action, and the effect. A cue without the goal is a
refusal in both.
