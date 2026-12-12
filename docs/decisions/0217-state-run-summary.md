# 0217 — A state run is summarized by its effect signature

Status: accepted (read-side). The goal check for a state run remains `unread`;
the suite is the witness (a named gap).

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
- A goal the reader cannot project is `unread`, not `refused`; the suite is
  the witness.

## Falsifier

A state run summarized as one assignment; a boolean expression as `a value`;
an existing function admitted on a compile-red; an unchecked changed function
not listed; a goal the reader cannot read printed as `proved`.

## Tests

`rheo-code` 75, `rheo-rust` 159, `content_gate` 6, `cli` 79; the Pac-Man
ghost-chase change (assert-red) and the Breakout core (compile-red on a new
surface) were both admitted by the gate. The two games are local (`tmpagent`,
git-ignored).
