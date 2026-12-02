# 0176 — The sentence is a projection: closure, layout, and one arm grammar

**Status:** landed; closure is 0 lost.

## The problem

`sentence::of_block` emitted a sentence `project_prose` could not read back for
23 of 5227 Blocks. String equality was never the law: a difference can be
spelling (0172). The law is **closure** — `of_block` then `project_prose` then
`Block::from_spec` must return the same Block. `ir_coverage` now prints it:
`projection re-read: ok N · lost M`.

## The measured causes

| cause | n | what was lost |
|---|---:|---|
| an empty guarded return was spelled `then \`return \`` (trailing space) | 8 | the return became a statement named `return` |
| an arm's `inline` flag (an unbraced `=> expr`) | 8 | the `case` spelling cannot carry it |
| an arm's `tail` (a marked arm value) | 3 | `case P [; returns v]` is not a sentence |
| `chained` (an `else when` else) | 2 | re-emitted as `otherwise`, which is a different law |
| an empty block | 2 | the empty string is not a sentence |

## The law

1. **A body with nothing to do states `does nothing`; a bare return states
   `return nothing`.** Both are the reader's nil spellings, used at every depth.
2. **A chained else states `else when`.** `chained` is not recoverable from the
   clause text, and `otherwise` means a non-chained else.
3. **An arm has one grammar; `case P [ … ]` and `P => …` are its spellings.**
   A field the relation owns — the **tail** — has a channel in every spelling
   (`case P [clauses; tail v]`). A field that is only source layout — **`inline`**
   — is a canonicalization loser: the writer may state the arm as a block, and
   `check` compares sentences, not bytes (0172). The field stays in the IR for
   the writer's display choice; no law reads it.
4. **The closure counter compares structure, not layout.** `Block::without_layout`
   clears `inline` only; `braced`, `chained`, statement order, and every tail
   are structure.

## Measured

```text
before   re-read ok 5204 · lost 23   equal 4331 · differ 897
after    re-read ok 5231 · lost 0    equal 4343 · differ 888
corpus   4324 / 0 / 0 / 0            suite green · clippy 0
```

The two closures: the `case` spelling gained the tail channel the `=>` spelling
already had, and the closure comparison clears layout, so the 8 unbraced arms
are canonical rather than lost. Tests: `an_empty_body_states_does_nothing`,
`an_arm_tail_and_layout_round_trip`, `a_flat_guard_states_its_step_with_then`.

## Falsifiers

- A round trip whose **statements** differ (order, guard, effect, tail) — lost
  structure, never a spelling.
- An arm read from one spelling and written in the other with a different
  effect.
- A body counted canonical whose written source names a different binding or
  erases a step.
