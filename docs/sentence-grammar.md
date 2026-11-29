# Sentence grammar — the contract

**Status:** frozen 2026-11-28. The conformance test is
`crates/rheo-reason/tests/sentence_grammar.rs`.

## Why this file exists

The sentence is the interface: a human reads and writes it, the projector
parses it, the writer emits it. The last two grammar patches failed because
the parser keys clause boundaries on punctuation rather than on the form it is
reading. This table is the contract both sides must meet.

## Forms

```text
value conditional   `f` returns `A` when `C`, otherwise `B`.
value chain         `f` returns `A` when `C1`, `B` when `C2`, otherwise `C`.
statement branch    when `C`, `X`; otherwise `Y`.
binding             `f` binds `x` to `V`; returns `T`.
reduction           `f` returns the count of `xs`.
render (TS)         `f` maps each (`a`, `b`) in `xs` to `E`, then joins with a newline.
dispatch            `f` returns `A` when `n` is `1`, `B` when `n` is `2`, otherwise `C`.
while loop          `f` binds `mut i` to `0`; while `i < n` [ `sets i to i + 1` ]; returns `i`.
empty body          `f` does nothing.
arm block           `f` returns `V` when `C` after `S1; S2`; otherwise `W`.
                    The loop is stated, not quoted: its condition and body clauses
                    are the IR's `while`; both adapters emit the loop.
```

## Rules

1. One verb per sentence; an arm repeats no verb.
2. Value arms are separated by commas; `otherwise` closes a value chain.
3. A statement branch closes with `; otherwise`.
4. A clause boundary is the *form*, not a separator character.
5. Every clause keeps its span.

## Current state (measured)

```text
conform   value_semicolon · value_comma · chain_semicolon · chain_comma
          statement_branch · branch_tail · binding · reduction · dispatch
          render · render_rust · guarded_loop_fold · while_rust · while_ts
fail      (none)
```

The value comma conforms as an input *and* an output sentence now; the writer
chooses the arm separator by the form it is rendering. The while row was the
last form the composer did not state at all, and it is stated in both adapters.

A loop is stated structurally only when nothing is lost: every flat clause in
its body is one line and the body has no blank-line spacing. A multi-line
statement is flattened by the sentence, and the emitter cannot recover its
wrapping, so the quoted block is the faithful form for it.

The conformance test names the failing rows, so a regression cannot hide and a
fixed row cannot pass unnoticed.
