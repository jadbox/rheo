# 0176 — The sentence is a projection: closure, layout, and one arm grammar

**Status:** law landed; the tail channel and the layout comparison are open.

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
   `return nothing`.** Both are the reader's existing nil spellings; the
   projection must use them at every depth.
2. **A chained else states `else when`.** `chained` is not recoverable from the
   clause text, and `otherwise` means a non-chained else.
3. **An arm has one grammar; `case P [ … ]` and `P => …` are its language
   spellings.** A field the relation owns — the **tail** — must have a channel in
   every spelling. A field that is only source layout — **`inline`** — is a
   canonicalization loser: the writer may state the arm as a block, and `check`
   must compare sentences, not bytes (0172). The field stays in the IR for the
   writer's display choice; no law reads it.
4. **The closure counter compares structure, not layout.** `inline` is excluded;
   `braced`, `chained`, the statement order, and every tail are not.

## Measured

```text
before   re-read ok 5204 · lost 23   equal 4331 · differ 897
after    re-read ok 5217 · lost 11   equal 4340 · differ 888
corpus   4321 / 0 / 0 / 0            suite green · clippy 0
```

The 11 remaining are the `inline` class (8) and the `tail` class (3).

## Falsifiers

- A round trip whose **statements** differ (order, guard, effect, tail) — a lost
  structure, never a spelling.
- An arm read from one spelling and written in the other with a different effect.
- A body counted canonical whose written source names a different binding or
  erases a step.
