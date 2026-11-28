# Next slice: one scope stack, so every block nests

Status: design note, not yet implemented. Written 2026-11-28 after the
returns-and-eternal-loop slice (exact 1423, wrong 0).

## The observation

The reader already recurses: `clause_of` composes an `if` inside a loop body,
a loop inside an `if` arm, a binding inside either. The projection does not:
`build_sequence` keeps one `Option<WhenScope>` and refuses `when` inside
`when`. So the grammar is recursive on the way out and one level deep on the
way in — the same asymmetry that produced every "nested block" refusal.

## The law

A branch is a scope. A scope is pushed, filled, and popped. One stack:

```text
dispatch    push scope(kind, header)
arm/else    switch the scope's current body
end         pop, append the finished statement to its parent's body
```

`loop` is already this shape (`loop … endloop`). `when … otherwise …
endwhen` is too. The only change is that the scope's parent body is the body
of the enclosing scope, not the function's statement list — a stack instead of
a variable.

## Why this is not a new law

`branch()` currently answers "where does the next statement go?" with a single
`Option<WhenScope>`. With a `Vec<Frame>`, the same question walks the stack
top-down. Every kind — `loop`, `when`, `dispatch` — is a frame with a body;
the loop's `endloop` and the branch's `endwhen` are the same pop with a
different assembled statement. One mechanism, three spellings.

## What it unlocks, measured before it is claimed

```text
183  trailing steps after the loop     loops whose bodies hold nested control
166  nested block                      an if inside an if
 68  a control or binding statement is not the loop sequence
```

The snake `main` inner loop needs `match` after this, not before: its arm is
a block containing an `if let` containing an `if`. A `match` clause written
first would still refuse at the nested `if`.

## Falsifiers

- A nested `when` must synthesize to the same brace nesting it was read from;
  the round trip's compile step catches a misplaced `}`.
- Popping the wrong frame must not silently drop a body: an unclosed scope is
  a named refusal, never a shorter program.
- `else if` chains must stay one `when` with `otherwise` — a new scope per
  `else if` would change the emitted shape.

## Order

1. `Vec<Frame>` in `build_sequence`; `loop` and `when` push and pop.
2. Allow `when` inside `when`; keep the same clause text.
3. Measure; then `dispatch`/`match` as a third frame kind.
