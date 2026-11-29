# The form layer: one law wearing four names

**Status:** brainstorm, 2026-11-29. Question: should the source's *form* be one
field on the effect, or four ad-hoc markers?

## Evidence

The session added four separate carriers for one idea — *the shape the source
wrote, which the sentence must state and the writer must keep*:

| carrier | construct | added |
| --- | --- | --- |
| `Stmt::When{braced}` | a statement guard | earlier |
| `Effect.object = "flat"` | a flat guard pair | this session |
| `else` vs `otherwise` in the clause | a value guard chain | this session |
| `Effect.declaration` | `let` / `const` / `mut` | this session |

Each cost between one and six attempts. The brace-less branch class alone was
attempted six times and reverted five: every attempt patched one carrier and
disturbed another, because the projector, the Rust reader and the TS reader all
read the same clause text.

## Carmack

Four mechanisms for one distinction is four times the surface and four places
to be wrong. What is the smallest thing that carries it once? A field on the
effect, defaulted empty, set by the reader that saw the form, read by the
emitter that must keep it — the same shape `declaration` already proved. Then
delete: `When.braced`, `object: "flat"`, and the `else`/`otherwise` word all
become projections of that one field. Can we delete something instead? Yes —
three of four.

Cost: the field touches every `Effect` literal (79 last time), a compiler pass
that already worked. Benefit: one place to state form, one place to read it,
and no clause word that a language might misinterpret.

## Hiley

Is this one law with many projections, or two laws wearing one name? The
form is not four facts. `braced`, `flat`, `else`, `let` are all answers to one
question: *what shape did the source give this construct, and does the sentence
preserve it?* A representation that answers it in four dialects is a shadow of
a shadow. One field asks it once; each projection displays the part it needs.

What is lost? A single vocabulary of form words — `flat` and `braced` are the
better names, and they can survive as values of the one field.

## Data

Evidence that the four dialects already cost correctness: the `else` word is
now in a sentence Rust also reads, and nothing enforces that a Rust path
emitting `else` means the same thing. A field cannot be misread by another
language; a word can.

## Decision

Adopt one `form` field on `Effect` (values: empty, `flat`, `braced`, plus the
declaration words where they are form), migrate the four carriers to it, and
delete the three ad-hoc ones. Sequence: field + compiler pass; `When.braced`
first (it is the one with the most tests); then `else`/`otherwise`; then
`object: "flat"`. Each step gated by the corpus before the next, because the
shared clause is what has bitten five times.

**Not done this turn:** the field is proposed, not landed. The next session
starts with it, and with the rule that already worked: change the clause,
measure the corpus, then touch the emitter.
