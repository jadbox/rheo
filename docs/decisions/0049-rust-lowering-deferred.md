# 0049 — Rust lowering: stop before the parser

**Status:** Deferred (boundary decision, 2026-11-21).
**Context:** The hand-lowered Rust probe now covers 20 snippets, 13/13 plus 7/7
rustc agreement, with nine general rules. The next tempting step is a real Rust
parser and AST-to-facts lowering. This decision records why that is not the next
move.

## Evidence

- 20 snippets, 9 rules, 29/29 boundary spans, 0 per-snippet rules.
- `Copy` is represented by the absence of a move fact; non-lexical lifetimes by
  the absence of an overlap fact; fields by distinct bindings.
- Two-domain composition: 331 declared facts, 11 canonical rules, 0
  cross-derivations.
- The voice covers 20/20 Rust verdicts and 95/95 Dzogchen answers.
- The project has no Rust parser, no `syn` dependency, and no user-provided
  real snippet.

## Cost of a parser

A real lowering needs:

- a Rust AST (a dependency such as `syn`, or a rustc front-end);
- bindings, fields, moves, borrows, uses, scopes, and liveness facts;
- a `Copy`/`Clone` distinction and a lifetime approximation;
- a decision about macros, generics, traits, and unsafe;
- a way to compare the lowering to rustc without becoming a second compiler.

That is a separate front-end, not a small layer. It also competes with the
compiler the tool is supposed to explain.

## Decision

**Defer the parser.** The hand-lowered fragment remains the measured artifact.
The trigger for revisiting is concrete: a user provides a real Rust snippet
outside the fragment, and the hand-lowered explanation is useful enough to
justify the lowering cost. At that point, evaluate `syn` (or a rustc front-end)
against the 20-snippet probe before adding it to the default path.

This is a deliberate stop, not a failure. No parser, no training, no GA path is
added without a consumer.

## Falsifier

A real user snippet that the hand-lowered fragment cannot express, or a general
rule gap that a parser would fix without a second execution model.

## Consequences

- The Rust probe is complete at the hand-lowered boundary.
- Phase 3 (GA) and the parser remain deferred with named triggers.
- The next work should come from a real user example, not from more speculative
  abstraction.
