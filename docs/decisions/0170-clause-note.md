# 0170 — A clause's note is a wrapper, not a field on every statement

Status: proposed (2026-12-01). Implements the suffix-comment class measured at
34 of the 55 remaining Python not-exact bodies.

## Question

A statement may carry the source's own comment on its line: `x = 1  # note`. The
sentence must state it or a rewrite erases it, and the writer must put it back on
the same line. Where does the note live?

## Evidence

- Measured: 34 of packaging's 55 not-exact bodies carry a suffix comment (the
  largest family; the 21 own-line-only bodies are a separate, unexplained
  residual).
- Loser 11: splitting the comment onto its own line and stating it as a `then`
  step gave **+12 exact but +11 refusals** — the step lands where the clause
  grammar has no position (block opener, inside an arm). A note is not a step.
- Five laws landed this session by changing how a clause is *spelled*; two lost
  by changing where a clause is *placed*. The note is placement.

## Decision

A note is a wrapper around the statement it annotates:

```rust
Stmt::Noted { note: String, stmt: Box<Stmt> }
```

`note` is the comment *text including its prefix* (`# a note`, `// note`), because
a note is documentation and its spelling is the source's. Alternatives rejected:

- a `note` field on `Let`/`Store`/`Return` — the same note must be repeatable on
  every statement kind (a mutation, a return, a call), so it is one wrapper, not
  four fields;
- an `Effect.note` — effects do not reach the writer, which works on `Stmt`;
- a separate `Stmt::Note` step — loser 11: the grammar has no position for it.

## The path

1. the projector strips a trailing ` (noting `X`)` from a clause and puts `X` in
   the clause's `Effect.form` (the spelling axis);
2. `build_sequence` wraps the statement it built in `Stmt::Noted` when `form` is a
   note;
3. the Python writer emits the inner statement, then `  {note}` on the same line;
4. Rust and TypeScript refuse a noted statement **by name** (their reader never
   produces one, and `#` is not their comment);
5. the reader states `… (noting `# note`)` after the clause's own text.

## Falsifier

A body where the note's line is not the statement's line (`x = (\n  1\n)  # note`),
or a note on a statement the writer emits on several lines: the wrapper must then
refuse rather than attach the comment to the wrong line.

## Acceptance

`packaging` refusals stay at 10 or fewer, exact rises by the suffix family, corpus
treble stays 0 differs / 0 lossy / 0 inconclusive / 0 wrong, and the Python fixture
`y = x + 1  # a note` is byte-exact.

## Sources

- `tasks.md`: loser 11, the 55-body classification
- `crates/rheo-reason/src/block.rs` (`Stmt`), `sequence.rs` (`clause_effects`),
  `synth_body.rs` (`build_sequence`), `crates/rheo-py/src/lib.rs`