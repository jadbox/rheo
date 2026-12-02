# 0173 — A guard's branch is a run, not one clause

**Status:** step 1 measured and **falsified** (loser 15); the paper's fallback is
loser 13. See "Falsification" at the end. No code from this paper is in the tree.

## The question

When a guard's branch holds more than one statement, is the sentence
`when `c`, <clause` a form the clause grammar reads, or must the reader bracket
the arm?

## Evidence

- `regex-syntax / error.rs : add` is refused at projection:

  ```text
  when `span.is_one_line()`, binds i to `span.start.line - 1`;
    appends `span` to `self.by_line[i]`; then `self.by_line[i].sort()`;
    otherwise [then `self.multi_line.push(span)`; then `self.multi_line.sort()`]
  ```

  The source is an `if` block whose body is those three statements.
- The clause grammar reads a guard in exactly one shape: `when c, then <one
  clause>` (`sequence.rs`, the `when` branch, `split_outside_fences(guarded,
  ", then ")`). A run after the comma (`binds …; appends …`) is not a form, so
  `sequence_spec` declines and the projector refuses `no declared mechanism cue`.
- Loser 13 tried the *placement* lever: `bracket_guard_body` was widened to
  bracket any composed multi-clause arm. It fixed `add` (10/11 → 11/11) and cost
  two media: **exact 4302 → 4258, lossy 2, inconclusive 2** (`print_json`,
  `run_scope_branch`). Reverted.
- Loser 14 tried the *grammar* lever in the other direction: a non-last
  `returns V` became a `Return` statement. It fixed the commented-try shape and
  cost the corpus **4302 → 4259, refused_synth 40**. Reverted.
- The try-arm case was closed by a third lever, the *reader spelling*: a return
  inside a recovery arm is `then `return V``, not `returns V`
  (`body_clauses_in(block, nested)`). It was neutral for loop, scope and arm
  bodies (5699 / 63 either way), so only the try parts kept it.
- The IR already holds a multi-statement branch: `Stmt::When { then: Vec<Stmt> }`.
  The builder's `scoped()` wraps exactly one statement, which is why a flat run
  cannot be built today; nothing in the IR forbids a `When` whose `then` has
  three statements.

## Claims checked in the code (before any change)

- `block.rs` validates a `Stmt::When` by requiring a condition and at least one
  statement; it iterates `then.iter().chain(otherwise)` and validates each, so a
  `then` of three statements is already legal.
- `synth_body.rs`'s `scoped()` is the single-node assumption: it builds
  `then: vec![made]`. One closure, one call site shape — the builder change is
  local.
- `add`'s sentence is exactly the run above (from `rheo ask "explain"`), and
  `sequence_spec` declines it at the `when` branch's `split_outside_fences(guarded,
  ", then ")`.

## Constraints

- One grammar for every language; the adapters own spelling.
- Corpus `4303 / 0 / 0 / 0`; clean gate `4165 / 0`; no new not-exact.
- A writer must not invent a guard the sentence did not state.
- Losers 13 and 14 are not retried: no bracket rule, no mid-list `returns`.

## Voices

### Carmack

The cost is one grammar branch and one builder rule, and the sentence already
exists — the reader writes it. Measure the smallest version: a flat guard whose
run is every clause up to the next `when`/`otherwise`/end of block. If the two
bodies loser 13 lost are still exact, the lever is different from loser 13 in
the only way that matters: it changes *what the grammar reads*, not *where the
writer puts a brace*. Falsifier: `add` 11/11 with the corpus at 4303.

### Hiley

`then` names a clause; a *run* is not a clause but a movement of the arm. The
current grammar mistakes a delimiter (`, `) for a boundary: after it, the
clauses belong to the guard, not to the body, until the arm ends. Writing the
rule as "the guard's branch is every clause until the arm ends" is one law with
the block form's law (a block is a list); the bracket is only its spelling in
languages that have one. Falsifier: a body where the clauses after the comma are
genuinely outside the guard (a flat source guard followed by an unguarded
statement).

### Data

The claim "the reader produces this sentence" is checkable in `add`'s
`explain` output. The claim "the writer can emit the run inside one `When`" is
checkable in `Stmt::When`. The unknown is the *extent* of the run: the grammar
must stop at the next arm, and no measurement yet shows every adapter's run ends
there. State it as the falsifier, not as a fact.

## Dialectic

Agreement: the reader's sentence is the right shape; the grammar is the missing
half. Disagreement: Carmack wants the smallest run rule now, Hiley would tie it
to the block law first. Data's unknown (the run's extent) is settled by the
corpus: a run read past its end shows up as a lost clause or a lossy body.

## Critique

Both underrate the writer. A `When` with a three-statement `then` is exactly
what a Rust writer emits for `add` (`if c { … }`); a Python writer emits the
same with an indented block. The risk is not the writer but a *flat source*: a
sentence `when c, a; b` could come from a one-line guard whose `b` is outside it
(`if c: a()` then `b()`). The reader emits the run only for a source block, so
the rule must be chosen by the reader, and the grammar must accept it as a form —
not deduce it from the text.

## Decision

Measure, in this order, and do not keep a step that moves the corpus:

1. the grammar reads `when c, <run>` and the builder wraps the run in one
   `Stmt::When` (the builder already holds `Vec<Stmt>`);
2. the run ends at the next `when`/`otherwise`/dispatch/end of block;
3. `add` must reach 11/11 byte-exact;
4. `print_json` and `run_scope_branch` must stay exact (the loser-13 falsifier);
5. the Rust/TS/Python suites and the corpus must hold.

If (3) holds and (4) fails, the lever is still a spelling and the paper's
alternative is the reader: the Rust reader states the flat run as a bracketed
arm (one adapter, one spelling) and the grammar keeps its single-clause rule.

## Tasks

- [ ] grammar: `when c, <run>` as a form (no bracket rule)
- [ ] builder: one `When` whose `then` is the run (remove `scoped()`'s
      single-node assumption for this form only)
- [ ] measure `add`, the two loser-13 bodies, corpus, clean gate
- [ ] if it fails: reader-side bracket in the Rust adapter, measured the same way

## Falsifier

`add` still refused, or `print_json`/`run_scope_branch` move off exact, or the
tree corpus leaves `4303 / 0 / 0 / 0`.

## Falsification (measured)

Step 1 was implemented. The law reads as intended, and the corpus refuses it:

```text
wide rule       `add` 11/11 byte-exact      exact 4303 -> 4287
                differs 2 · lossy 16 · inconclusive 18
narrow rule     first clause must be `binds` (a composed arm), not any clause
                exact 4303 -> 4291 · differs 2 · lossy 12 · inconclusive 14
lossy names     print_json · run_scope_branch · stage_atomic · find_code_examples
                · docstrings (among 16)
```

The cause is stated in the Critique above and it is decisive: **a flat guard
clause and the first clause of a composed arm are the same text.** The extent of
the arm is not in the sentence, so a grammar rule cannot recover it; any rule
that does is guessing, and the writer's block spelling then guards siblings the
source left unguarded. The fallback this paper pre-committed to — a reader-side
bracket in the Rust adapter — is loser 13, measured at 2 lost bodies.

What survives: an **arm-extent marker** the reader emits and the grammar reads
(`when c, [<run>]`, only for a composed arm, where the reader already knows
`then_composed`). Its cost is loser 13's set of arms, so it needs the writer to
keep the source's flat spelling, or a measured exemption for the two bodies.
That is a new decision, not a re-run of this one.

## Sources

`crates/rheo-reason/src/sequence.rs` (`block_effects`'s `when` branch);
`crates/rheo-rust/src/code_prose.rs` (`bracket_guard_body`, loser 13);
`crates/rheo-reason/src/synth_body.rs` (`scoped`, `Frame::When`);
`docs/decisions/0164-branch-form.md`; `log.md` losers 13–14;
`tasks.md`'s Rust row.
