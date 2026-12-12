# 0217 — A state run is summarized by its effect signature

Status: accepted (read-side). A state goal is **documented** by its doc: the
doc's claim is the attestation, the body is the implementation, and the suite is
the behavior.

## Context

The Pac-Man dogfood exposed the read side: `explain step` said “sets
`self.player`”, and the audit’s mechanism line was the first assignment of a
function that guards status, guards a wall, moves, eats a pellet, decrements
the score, wins, and loses. The full sentence is the trace; the audit needs
its signature. The census counted 9 bodies / 0 operations, and the report’s
“operation graph 8 operations” used the same word for functions.

## Decision

- `mechanism_summary` for a **state run** reports its effect signature:
  `binds N values; guards …; loops over …; sets …`, unique and capped. A
  single effect is not a run; the single-state branch stays.
- A boolean quote is `a boolean expression`; an opaque quote is a
  `quoted expression`. It is never `a value`.
- The report prints the non-operation shapes (`control`, `loop`, `sequence`,
  `quote`) and labels the context graph as **functions**, not operations.
- The content gate’s red-before is **assert** or **compile**: a changed
  function needs an assert-red; a new surface’s compile-red is labelled as a
  new surface and is not claimed as a behavioral witness. The receipt lists
  every changed function (`goal` / `unchecked`) and previews the goal function
  and the test module, not the whole file.
- A state/guard goal (a claim the mechanism projector refuses) is
  `documented` when the doc states the same claim (subject, predicate, polarity,
  condition); a doc that denies it is `contradicted`; a goal with no doc is
  `refused`. A mechanism body that differs from the goal is a `finding`, so the
  doc does not hide a body mismatch. The body is the implementation; the suite
  is the behavior.

## Falsifier

A state run summarized as one assignment; a boolean expression as `a value`;
an existing function admitted on a compile-red; an unchecked changed function
not listed; a state goal whose doc states it printed as `unread` or `proved`
(it is `documented`); a doc that denies the goal not `contradicted`; a
mechanism body that differs from the goal hidden behind `documented`.

## Tests

`rheo-code` 75, `rheo-rust` 159, `content_gate` 7, `cli` 79; the Pac-Man
ghost-chase change (assert-red) and the Breakout core (compile-red on a new
surface) were both admitted by the gate. The state goals are documented:
Pac-Man `step`/`ghosts_step` and Breakout `step` each return a two-citation
`documented` receipt (`function` vs `doc`). The two games are local
(`tmpagent`, git-ignored).
