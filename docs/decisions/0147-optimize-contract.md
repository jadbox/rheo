# 0147 — What `optimize` may rewrite

**Status:** accepted 2026-11-29; amended the same day.

## Question

Should `optimize` rewrite a body whose sentence quotes a block (a restated
`while`/`loop`/`match`), or refuse it by name?

## Evidence

```text
gen-tool3 before: 0 rewritten · 1 unchanged · 2 refused (quotes a block)
gen-tool3 after:  0 rewritten · 3 unchanged · 0 refused
  skip_spaces, classify, count_words: already canonical
```

A quoted block reproduces itself byte for byte. The earlier refusal was placed
*before* the comparison, so a faithful copy was reported as a non-capability.
Placed *after* it, the verb can say what is true: the body is canonical.

## Decision

When the synthesized body equals the source, the body is **already canonical**,
quoted block or not: no splice happens, so nothing is lost. A quoted block is
refused with `its sentence quotes a block (a copy, not a law)` only when the
rewrite would *differ* — then a splice would churn indentation or termination.

```text
  its comments would be lost          a rewrite would delete a reader's notes
  its sentence quotes a block (a copy, not a law)   only when it would differ
  <the reader's own refusal>          the sentence is outside the grammar
  <wider or taller rewrite>           the rewrite is not an improvement
  no test names the function          there is no oracle
```

The file is byte-identical in every refusal. `optimize_contract.rs` pins the
faithful-copy case: it is reported canonical, not refused, and unchanged.

## Loser

"Refuse a quoted block before comparing." It measured a limitation of the
comparison order, not of the body: three bodies were called refusals that the
laws reproduce exactly.

## Falsifier

If a quoted block is reported canonical but its text differs after any later
splice path, the comparison moved too late and the refusal must return.
