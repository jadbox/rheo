# 2026-12-02 — How does a nested block state its return?

## Question

Should a `return` inside a nested block (a `try` handler, a loop body, a scope)
be spelled `returns X` like the body's value, or `then \`return X\`` as a step?

## Evidence

- Sentence for `try: return g(x) / except E: return 0`:
  `returns \`g(x)\`, or \`0\` when the attempt raises \`E\`` — a value law reads it.
- Sentence for `try: return x / except E: return y; <comment>`:
  `try [returns \`x\`] except \`E\` [returns \`y\`; then \`# …\`]` — refused
  `no declared mechanism cue`: the clause grammar requires a plain `returns`
  to be its block's last clause (`sequence.rs`, "a plain tail must be the last
  clause of its block").
- A guarded return already uses the step spelling and round-trips byte-exact:
  `when \`c\`, then \`return 1\`` (`/tmp/opencode/r1.py`).
- Loser 14: reading a non-last `returns` as a `Return` statement in the
  grammar cost the corpus 4302 → 4259 (40 synth refusals, 3 lossy,
  3 inconclusive), because the Rust readers state `returns` mid-list for shapes
  the tail law owns.

## Constraints

- One grammar for all languages; the adapters own spelling.
- The corpus must stay 4302 / 0 / 0 / 0 and the clean gate 4164 / 0.
- A writer must not invent a `return` the sentence did not state.
- Losers are kept: the grammar rule is not retried.

## Voices

### Carmack

The IR already has `Stmt::Return`; the grammar already reads `then \`return X\``.
The defect is that the Python reader spells a statement the way the body's value
is spelled. Fix the spelling at the one place that knows the context — the
reader, which is recursing into a nested block and can pass a flag. Cost: one
parameter and four call sites. Falsifier: if the 12 bodies still refuse, or the
corpus moves, the reader was not the only confusion.

### Hiley

`returns` is the body's projection: the value the whole *is*. A `return` inside
a block is a movement of the process — it ends an arm, not the whole. Spelling
both with one word makes the sentence unable to distinguish a tail from a step,
which is exactly the loss the grammar then has to guess at. The distinction is
real and belongs in the sentence, not in a bracket level. Falsifier: a body where
the reader genuinely cannot tell the two apart.

### Data

The claim "the Python reader emits `returns` for every `return`" is checkable:
`body_clauses` has one plain-return branch and it does not know whether it is the
body or a nested block. The claim "the grammar reads `then \`return X\``" is
checkable and already demonstrated. What is *not* supported is the inference that
fixing the reader is sufficient: the 12 bodies carry other shapes (a comment
after the return, dead code), and each must be re-measured. State the unknown:
how many of the 12 are the try shape and how many are other shapes.

## Dialectic

Agreement: the distinction is real (Hiley) and it can be carried by an existing
spelling (Carmack). Disagreement: whether the grammar should be widened to
accept a mid-block `returns` (loser 14 says no) or the reader should stop
producing it (untested). Data's unknown is the split of the 12.

## Critique

Both missed that a *flat* guard arm already uses the step spelling, so the
project has been inconsistent, not wrong: the reader uses `then \`return X\`` when
the return sits in a flat arm and `returns X` when it sits in a bracket. The law
that reconciles them: **`returns` is the body's value tail; any statement
`return` is a step.**

## Decision

Measure. Change the reader for nested block bodies (try parts first: the measured
shape), spelling a plain return as `then \`return X\``; keep the grammar's tail
rule untouched (loser 14 forbids widening it). Accept only if refusals fall, no
new not-exact appears, the corpus stays 4302 / 0 / 0 / 0 and the clean gate
4164 / 0.

## Tasks

- [x] the try parts spell a nested return as a step (landed: refusals 66 -> 63)
- [x] no `try` carrier was needed: the `then` step already carries the run
- [x] loop, scope and arm bodies: measured inert (5699 / 63 either way), not kept

## Falsifier

The 12 bodies still refuse after the reader change, or any corpus body moves from
exact to refused/lossy.

## Sources

`crates/rheo-py/src/lib.rs` (`body_clauses`, plain-return branch);
`crates/rheo-reason/src/sequence.rs` (plain-tail rule, loser 14);
`docs/decisions/0166-scope-laws.md`; `log.md` loser 14.
