# 0047 — Rust boundary: one general rule was missing

**Status:** Accepted (boundary evidence, 2026-11-21).
**Context:** The 13-snippet probe passed, but its rules were authored with those
snippets. Phase 4 adds seven combinations the original rules did not see:
field borrows, `Copy`, non-lexical borrows, and move-while-borrowed.

## Before

With the original eight rules, two snippets are wrong:

```text
accepted(s14)  [inferred]   # move while shared-borrowed: rustc E0505
accepted(s18)  [inferred]   # field move while borrowed: rustc E0505
```

Agreement is **5/7**. The missing relation is general: a borrowed binding cannot
be moved.

## After

One rule, not one per snippet:

```text
rule rejected(?s, e_move_while_borrowed) :-
    moved_from(?s, ?b), borrow_live(?s, ?b).
```

`tests/gold/rust-ownership-boundary.rhl`: **20 facts + 9 rules**, **29/29 spans**.

```text
rust boundary: snippets=7 agreement=7/7 accepted=4 rejected=3
  facts=20 rules=9 spans=29 contradictions=0
```

The rustc oracle:

```text
s14 reject E0505   s15 accept   s16 accept   s17 accept
s18 reject E0505   s19 reject E0515   s20 accept
accepted=4 rejected=3
```

Every rejected snippet realizes a cited sentence, e.g.:

```text
Snippet move while shared-borrowed is rejected for moving a borrowed value.
  [@src("rust:p84"), inferred]
```

## What the boundary shows

- Field-level bindings are hand-lowered (`bx`/`by`), so disjoint field borrows
  are not confused with whole-value aliasing.
- `Copy` is represented by the absence of a `moved_from` fact, not by a type
  checker.
- Non-lexical lifetimes are represented by the absence of an `overlap` fact, not
  by a lifetime solver.
- Return-local and outlives remain explicit facts.

This is still a fragment. It does not model generics, traits, unsafe, closures,
or a real lifetime calculus. It is an explanatory layer over hand-lowered
snippets, not a compiler.

## Falsifier

A new boundary snippet needs a new rule, the new rule changes an existing
answer, a citation does not state the rule, or the engine disagrees with rustc.

## Consequences

- The rule count grew by **one** to cover seven new combinations: compression
  held for this batch.
- The boundary is recorded, not hidden. The next step is a real lowering probe
  or a deliberate stop before it.
