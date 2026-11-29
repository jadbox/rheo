# 2026-11-28 — Is the sentence grammar the product?

## Question

Should the clause grammar be redesigned as one human-readable form (one verb,
comma-separated arms, no `; otherwise`), instead of patching `otherwise`
handling into the sequence parser?

## Evidence

```text
current emitted forms:
  value      `sign` returns `-1` when `x < 0`; otherwise `1`.
  chain      `wrap` returns `a` when `c1`; returns `b` when `c2`; otherwise `c`.
  branch     `f` when `c`, then `x`; otherwise [then `y`].
  bare else  otherwise binds `mut out: String` to …   (nowhere to belong)

the same parse_args sentence failed three ways by punctuation:
  bare `otherwise X`          → emitted `return path = Some(arg);` (E0308)
  bracketed `otherwise [then…]` → "an `otherwise` needs a `when`"
  blanket handler              → 3364 → 3346 exact (−18)
  paired-when + bare else      → 3364 → 3346 exact (−18)   both reverted

95 corpus sentences already use `otherwise <clause>`; the grammar is
load-bearing, so a blind patch cannot win.
```

## Constraints

- every clause still carries a span;
- the corpus is the regression gate, not a style opinion;
- one grammar for prose and code, no per-language sentence forms.

## Voices

### Carmack

Stop patching. Write the sentence grammar down as a table: form, example, and
the effects it yields. Then make one parser accept exactly that table and one
emitter produce exactly it. Two attempts at −18 are not bad luck; they are
editing a parser without a contract. The smallest shippable step is a
conformance test: a list of sentences and their expected bodies, run without
the workspace corpus.

Cost: a table, a test, then the rewrite. Falsifier: every row round-trips and
parse_args writes.

### Hiley

The sentence is the interface; if a human stumbles, the shadow is wrong. The
current grammar has two branch spellings (bracketed and flat) and two value
spellings (prefix and postfix). That is two laws wearing one name. A branch
is a clause with two bodies; a value conditional is a branch whose bodies are
values. One form each.

Falsifier: if a single canonical form cannot express a body that both current
forms can, the distinction is real and must stay.

### Data

The 18-body regression is measured, not argued: any grammar change must be
shown sentence-by-sentence. A conformance table is the only way to know which
sentences changed meaning. The reading objection is evidence too: a human
cannot check what they cannot parse.

Falsifier: if the conformance table cannot be written without exceptions, the
grammar is not one grammar.

## Dialectic

They agree the failure is structural, not a missing branch. They disagree on
order: Carmack wants the contract first, Hiley wants the canonical form first,
Data wants the table before either. The table is the smallest shared step.

## Critique

All three missed that the *user* is a reader of the sentence, not only a
writer. The grammar was designed for the parser's convenience (`;` separates
clauses, `then` marks statements) and then emitted to humans. The sentence
should read as one English sentence first.

## Decision

Measure and stage:

1. freeze a conformance table: form, example, effects, expected body;
2. adopt comma arms and one verb for value conditionals now — the smallest
   elegant change, measured on the corpus;
3. leave the branch statement form for the conformance table, so the
   `otherwise` question is decided once, not patched twice.

## Tasks

- [ ] `docs/sentence-grammar.md`: the table, with one example per form.
- [ ] value conditional: `returns A when C, otherwise B` (comma, no semicolon).
- [ ] conformance test: sentences to bodies, independent of the workspace.
- [ ] statement branch: one form for `if/else` with statement bodies.

## Loser

Patching `otherwise` into `block_effects` twice: −18 exact each time, reverted.
The loser is the method: change the parser before the contract.

## Falsifier

If the comma form does not hold exact on the corpus, or a human cannot read
the chain form, the canonical-form claim is false and the grammar stays as is
with the objection recorded.

## Measured same day: the comma form

```text
emitted  `average` returns `None` when `xs.is_empty()`, otherwise `Some(...)`.
workspace exact 3364 → 3310   (−54)
synth refusals    64 → 153
```

The sentence is better English and the parser is worse: `split_clauses`
separates arms on `;`, so a comma form glues `otherwise` into the previous
clause and the value/string laws take the wrong one. The −54 is the whole
grammar objecting to a punctuation change made without moving the clause
boundary.

Reverted. This is the evidence for the decision above: the table first, then
one parser whose clause boundary is the IR, not the punctuation.

## Task added

- [ ] `split_clauses` keys on the *form* it is reading (a value chain, a
      statement branch, a sequence), not on `;` alone, so punctuation stops
      being load-bearing.
