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
```

## Rules

1. One verb per sentence; an arm repeats no verb.
2. Value arms are separated by commas; `otherwise` closes a value chain.
3. A statement branch closes with `; otherwise`.
4. A clause boundary is the *form*, not a separator character.
5. Every clause keeps its span.

## Current state (measured)

```text
conform   value_semicolon · value_comma · chain_semicolon · binding
          reduction · dispatch · render
fail      chain_comma · statement_branch
```

The value comma conforms as an *input* sentence. Emitting it is the problem:
switching the writer's value sentence to a comma cost −54 exact, and a clause
guard that skips `returns … , otherwise …` in the postfix-guard split still
cost −28. Other clause consumers key on `;` too, so the punctuation is
load-bearing until the clause boundary follows the form.

The conformance test names the failing rows, so a regression cannot hide and a
fixed row cannot pass unnoticed.
