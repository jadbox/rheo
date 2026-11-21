# 0017 — Real-text HTML5 paraphrase corpus

**Status:** Accepted (R2 real-text compaction, 2026-11-21).
**Context:** The compaction ratios were measured on a synthetic hub/chain
corpus. The remaining R2 item was a real-text paraphrase fixture built from the
HTML5 Pocket Reference, with the same closure as the base model.

## Corpus

`tests/gold/html5-paraphrase.rhl` restates the `<a>` entry from pages 14–16:

- base fields: `element(a)`, `attr(a, href/hreflang)`, the three categories,
  `context(a, phrasing_content_expected)`, `content(a, transparent)`;
- duplicate facts at the same page;
- `link_element` and `interactive_element` rules with body-order, alpha-renamed,
  and duplicate-literal variants;
- specific `link_element(a)` and `interactive_element(a)` rules that the general
  rules subsume;
- two body-order variants of the p. 15 `violates` rule.

Every clause cites `html5:p14` or `html5:p15`. The variants are restatements of
the book's fields/rules, not new claims.

## Gate

`tests/html5_compaction.rs`:

- `evaluate_with(paraphrase, Compaction::Off)` and `On` have equal `state_hash`
  and `pointwise_hash`;
- the compacted paraphrase has the same `state_hash` and `pointwise_hash` as
  the base `tests/gold/html5-a.rhl`;
- `link_element(a)` and `interactive_element(a)` prove; `violates(a,a)` is
  `Unknown` without a `contains` fact.

Measured compaction:

```text
html5 paraphrase compaction: fact 1.38x, rule 2.67x, body 2.75x, clause 2.16x;
subsumed 2; state/pointwise equal
```

The fact ratio is below 2× because the real entry has only three repeated
facts; rule, body, and clause ratios are above 2×. The synthetic hub/chain
corpus remains the 2.50–3.33× ratio fixture.

## Falsifiers

- A state or pointwise change under compaction or paraphrasing.
- A subsumed rule that removes a fact or span from the compacted support.
- A paraphrase variant that changes the closure.
- A real-text corpus that does not parse or loses a page span.

## Consequences

- R2 real-text paraphrase corpus is met.
- R2's remaining open items are none; stratified negation is implemented in
  `0018-stratified-negation.md`.
- R3.2b was measured here; `0024` later implements it for monotone assumptions.
- The Dzogchen corpus remains parked.
