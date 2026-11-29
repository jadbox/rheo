# 0147 — What `optimize` may rewrite

**Status:** accepted, 2026-11-29.

## Question

Should `optimize` rewrite a body whose sentence quotes a block (a restated
`while`/`loop`/`match`), or refuse it by name?

## Evidence

```text
gen-tool3 optimize: 0 rewritten · 1 unchanged · 2 refused
  count_words  already canonical
  skip_spaces  its sentence quotes a block
  classify     its sentence quotes a block
```

A quoted block reproduces itself byte for byte (the round trip is exact), but
a splice re-indents it and adds `;`; there is no law to compare, only a copy.
`optimize` is a normaliser, not a synthesizer.

## Decision

`optimize` rewrites only a body the laws built. It refuses, by name:

```text
  its comments would be lost          a rewrite would delete a reader's notes
  its sentence quotes a block (a copy, not a law)
  <the reader's own refusal>          the sentence is outside the grammar
  <the lever/width refusal>           the rewrite would be wider or taller
  no test names the function          there is no oracle
```

The file is left byte-identical in every refusal. `crates/rheo-cli/tests/
optimize_contract.rs` pins the quoted-block case.

## Loser

"Rewrite every exact body." Exactness is re-emission, not improvement; splicing
a quoted block churns indentation and termination for no gain.

## Falsifier

If a structural law for `while`/`loop` lands (the sentence states the loop, not
a quote), the quoted-block refusal must disappear for that shape and the body
must round-trip through the law.
