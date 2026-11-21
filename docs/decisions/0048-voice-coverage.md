# 0048 — Every public answer speaks or abstains

**Status:** Accepted (voice-coverage evidence, 2026-11-21).
**Context:** P2 tested eight sentences. Data’s review demands a whole-corpus
check: does every proven public answer become a cited sentence, and does every
unknown stay silent?

## Gate

`tests/voice_coverage.rs` walks the six Dzogchen `.expected` files:

- every `proven` query must have a proof root and a sentence;
- the sentence span must be a `dz:p…` page;
- the sentence root must be the query proof node;
- every `unknown` query must return no sentence.

Public answer predicates: `asserts`, `holds`, `scoped_claim`,
`supported_claim`, `refuted_claim`, `refutes`, `thesis_claim`, `supports`,
`entails`, `scopes`, `grounds`, `paths`, `manifests`.

## Evidence

```text
voice coverage: slices=6 proven=95/95 unknown_silent=36/36
```

Six slices, 131 expected queries: **95** proven answers all speak with a proof
and a page span; **36** unknowns all stay silent. No sentence is generated for
an unproven atom.

The Rust corpus has its own coverage test: **20/20** public verdicts speak
(10 accepted, 10 rejected) across the base and boundary probes.

```text
rust voice: fixtures=2 accepted=10 rejected=10 spoken=20/20
```

## Boundary

- This covers the public answer predicates, not internal join facts.
- It does not prove prose quality or paraphrase; the templates are fixed.
- Both corpora are covered: six Dzogchen slices and the two Rust probes.
- A missing phrase still refuses; the gate would fail if a proven answer could
  not be phrased.

## Falsifier

A proven answer with no sentence, a sentence without a proof root or page span,
or an `Unknown` that emits a sentence.

## Consequences

- The Data-like surface is measured across the corpus, not sampled.
- The voice is a projection: proof first, sentence second; unknown abstains.
