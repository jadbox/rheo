# 2026-11-29 — How should a lone guarded return be a body?

## Question
Should the lone flat guard (`when c, then X`, no `otherwise`, no tail) be
admitted by the shared `sequence_spec` gate, or should the reader state it in
the guard sentence the value law already owns?

## Evidence
- `sequence_spec` admits a single clause only as `loop [`, a bracketed `when`,
  a flat mutation, or a lone `then`/`sets`/`appends` statement
  (`crates/rheo-reason/src/sequence.rs:31-52`).
- `PromisifiedStore.resetAll` (express-rate-limit) is exactly one
  `if (typeof legacyStore.resetAll === "function") return legacyStore.resetAll();`
  and projects to an empty spec → `no declared mechanism cue`.
- Widening the gate to any `, then ` arm **measured**: dist 419 → 420 exact,
  5 → 4 refused; Rust corpus 3435 → 3434 fast, `refused_synth` 60 → 61. Net
  zero, reverted (`log.md`, 2026-11-29).
- The Rust loss is not the same shape: with the widening on, three Rust specs
  reached the writer with kinds `["when","return","endwhen"]` and failed as
  *the body is a sentence, not code* (`return Ok(Value::Object(fields));`) or
  *`premises, ..` is not a statement expression*. The gate therefore does not
  cherry-pick one sentence class; it changes which law claims a whole class.
- `Stmt::When`, `Stmt::ReturnIf`, and `Stmt::Return` already exist and both
  emitters already print them (`spec_rust.rs:739`, `code_ts.rs:2859`).

## Constraints
- One law, not two: the sentence must be the same sentence in both directions.
- No Rust corpus regression (3435 fast floor at this commit), `wrong = 0`.
- No language test inside a shared function: a TS-only surface shape belongs in
  the TS reader, not in `sequence_spec`.
- The refusal must stay named when the shape is unrepresentable.

## Voices

### Carmack
The widening is a gate change, and it cost a body. Do not widen a shared gate to
fix one sentence class — that is an abstraction paying for itself with someone
else's budget. The smallest measurable thing: one reader law, one fixture
(`resetAll`), one number. If the reader states the body in the guard sentence,
`sequence_spec` never sees it and Rust cannot move. Falsifier: the Rust corpus
changes at all.

### Hiley
The whole here is *a guarded body*, and there are two projections of it: as a
statement (`if c { return x }`) and as a value (`returns x when c`). The gate
was asked to decide which projection applies, and that is a category error: the
projection is fixed by the source's shape, which only the reader sees. Put the
decision where the shape is read. Falsifier: a second surface that needs the
same decision made differently.

### Data
The evidence does not support "the gate is wrong"; it supports "the gate is not
the place". Three Rust bodies changed class under a one-line widening — that is
a measured side effect, and a change with an unmeasured class effect is not a
fix. The claim "resetAll is a guarded return" needs a span and a proof: the
reader must show the body is one `if` with one `return` and nothing else, and
refuse otherwise. Falsifier: a body that is one `if` and one `return` but whose
reading as a guard loses a statement.

## Dialectic
Agreement: do not widen `sequence_spec`. The three voices converge because the
evidence shows a class effect, not an instance effect. Disagreement: whether the
reader should emit the guard sentence (`returns X when c`) or a unit-otherwise
form. The evidence that settles it is what the projector already does with
`returns X when c` and no otherwise — one fixture, one run.

## Critique
All three assumed the reader can see "the body is nothing else". It can: it has
the slice. The unexamined assumption is that a guard sentence needs an
`otherwise`; if the projector refuses `returns X when c` alone, the unit form
(`otherwise nothing`) is the second candidate, and the falsifier is whether the
emitter writes back `if (c) return x;` without an `else`.

## Decision
**Defer the gate widening (recorded loser, kept).** **Accept** a reader-side law:
a TS body that is exactly one flat guarded return is stated in the guard
sentence the value law already owns. Measure on `resetAll` and the dist scan;
require the Rust corpus to stay at 3435.

## Tasks
- [ ] Reader: `explain_after` (TS) — a body that is one `if (cond) return X;`
      and nothing else produces the guard sentence with a unit otherwise.
- [ ] Fixture: `resetAll` shape round-trips exactly.
- [ ] Dist scan: refused 5 → 4 without a Rust change.
- [ ] If the projector refuses the unit otherwise, stop and record the second
      candidate rather than widening the gate.

## Falsifier
Any Rust corpus delta, or a TS body where the guard reading drops a statement.

## Sources
`crates/rheo-reason/src/sequence.rs:31-52`, `block.rs:47-54`,
`spec_rust.rs:739`, `code_ts.rs:2859`, `log.md` 2026-11-29 (the loser),
`express-rate-limit/dist/index.mjs:547`.
