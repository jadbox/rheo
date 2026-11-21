# 0045 — Rust ownership: a second lawful domain

**Status:** Accepted (second-domain evidence, 2026-11-21).
**Context:** Phase 1 tests whether the symbolic engine captures a law with a
few cited rules instead of memorizing patterns. Rust is the right domain because
rustc is an external oracle and the ownership law is small.

## Source

*The Rust Programming Language*, Klabnik and Nichols, Rust 1.65. Ownership
p84, references p97, borrowing pp100–105, lifetimes p206. Text is local and
git-ignored; the fixtures cite `rust:p…` spans.

## Fixture

`tests/gold/rust-ownership.rhl`: **31 facts + 8 rules**, **39/39 spans**.
Snippets are hand-lowered to facts; there is no Rust parser. The manifest
`tests/gold/rust-ownership.tsv` has **13 snippets**: 8 dev, 5 held-out.

The 10 cited principles:

1. each value has one owner;
2. a move invalidates the source;
3. drop at scope end;
4. a reference borrows without ownership;
5. one mutable XOR many immutable references;
6. a reference must not outlive its referent;
7. use after move is invalid;
8. mutation through a shared reference is invalid;
9. returning a reference to a local is invalid;
10. non-overlapping borrows are allowed.

The 8 rule clauses encode them generally: use after move, shared/mutable
overlap, two mutable overlaps, mutation through shared, return-local, outlives,
`has_error`, and `accepted`. No rule names a snippet.

## Evidence

```text
rust ownership: snippets=13 dev=8/8 heldout=5/5 agreement=13/13
  facts=31 rules=8 spans=39 contradictions=0
```

The external oracle, `scripts/rust-ownership-oracle.py`, runs the 13 snippets
through rustc:

```text
s1  reject E0382   s2  accept   s3  accept
s4  reject E0502   s5  reject E0499   s6  accept
s7  reject E0515   s8  reject E0597   s9  accept
s10 reject E0382   s11 accept   s12 reject E0502
s13 accept
accepted=6 rejected=7
```

Every rejection becomes a cited sentence through the P2 realizer, e.g.:

```text
Snippet move then use is rejected for use after move.  [@src("rust:p84"), inferred]
```

## Boundary

- Hand-lowered snippets only; a Rust parser is a later decision, only if the
  probe proves useful.
- Lifetimes are modeled as an explicit `borrow_outlives` fact, not inferred by
  a lifetime solver.
- Generics, traits, unsafe, and macros are out of scope.
- The engine is an explanatory layer, not a replacement for rustc.

## Falsifier

A new snippet needs a new rule, the engine disagrees with rustc, a citation does
not state the rule, or the explanation is only rustc's error text.

## Consequences

- The law compresses: 13 snippets, 8 general rules, 0 per-snippet rules.
- The second domain is measured, not asserted.
- Phase 2 (Rust + Dzogchen composition) is unlocked.
