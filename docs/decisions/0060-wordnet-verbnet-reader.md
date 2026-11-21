# 0060 — K1: WordNet/VerbNet candidate reader

**Status:** Accepted (K1 evidence, 2026-11-21; extended by 0063).
**Context:** L1 had 13 hand-authored Hiley claims and no candidate reader or
coverage metric. K1 adds an offline reader that proposes claims from held-out
text, with the exact candidate gate deciding.

## Architecture

`rheo-read` is a separate workspace crate:

- `wordnet`: WordNet 3.1 lemmas, morphology, and synset synonyms;
- `verbnet`: VerbNet 3.3 classes, members, roles, and frames;
- `reader`: seed relation cues, WordNet/VerbNet cue expansion, noun-phrase
  n-grams, and source labels;
- `evaluate`: candidate recall, candidate precision, admission precision, and
  span coverage.

The candidate protocol moved to the library:
`rheo_reason::candidates::{Candidate, CandidateSource, Attestation,
GateDecision, gate}`. The reader depends on `rheo-reason`; the engine does not
depend on the reader. The gate is still the only admission path.

## Held-out slice

`tests/gold/hiley-heldout.tsv` — 11 claims from Hiley PDF pages 6–10, each with
a page and a short quote. The reader does not see the gold ids as lexicon
entries; it generates `c_<n-gram>` candidates and the gate matches the
attestation.

```text
hiley reader: pages=5 sentences=75 gold=11 candidates=1276 recall=11/11
  candidate_matches=12 candidate_precision=0.0094 admitted_candidates=12
  admitted_claims=11 admission_precision=1.0000 spans=12/12 span_coverage=1.0000
wordnet: lemmas=147982 noun_synsets=82192 verb_synsets=13789 cues=498
verbnet: classes=329 verbs=4577 cues=1632
sources: pattern=783 wordnet=41 verbnet=452
```

- **Candidate recall:** 11/11.
- **Admission precision:** 1.0000.
- **Span coverage:** 12/12 admitted candidates.
- **Admitted claims:** 11; one gold claim has two candidate sentences, so the
  candidate count is 12 and the unique claim count is 11.
- **Candidate precision:** 0.0094 — the reader is deliberately high-recall; the
  gate is the filter.
- **Sources:** 41 WordNet candidates and 452 VerbNet candidates; the rest are
  seed patterns.
- **Suite:** `cargo test --workspace` → **273 passed**; the K1 test is
  `rheo-read/tests/hiley.rs`.

## Commands

```bash
cargo test -p rheo-read --test hiley -- --nocapture

rheo-read --text /tmp/hiley-pages-6-10.txt \
    --gold tests/gold/hiley-heldout.tsv \
    --wordnet training/lexicons/wordnet-3.1/dict \
    --verbnet training/lexicons/verbnet-3.3/verbnet3.3
```

The test skips with a message when the local WordNet/VerbNet resources or Hiley
text/PDF are absent; the measured run above used the local resources.

## Gate

- WordNet and VerbNet are loaded and reported;
- the held-out slice reaches 11/11 candidate recall;
- every admitted candidate matches a source attestation;
- admission precision is 1.0;
- every admitted candidate has a page span;
- no false accepts.

## Falsifier

A gold claim is missed; an unattested candidate is admitted; a span is missing;
the reader claims an open-domain reading it does not have; the gold is authored
by the reader; WordNet/VerbNet sources are not loaded.

## Boundary

- The candidate reader is high-recall and low-precision by design; the gate is
  the product.
- Candidate ids are n-gram keys, not semantic predicate/role mappings. K2 is the
  VerbNet frame/role mapping.
- Hiley pages 1–5 remain the hand-authored dev claims; pages 6–10 are held out.
- The reader does not use a model; no embeddings; no network.
- Full `.rhl` narrative facts and full-roster Dune coverage remain deferred.

## Consequences

- L1 now has a measured candidate reader and coverage gate, not only 13
  hand-authored claims.
- K1 is complete; the next reader work is K2 (predicate/role mapping), K3
  (pattern grammar), and K5 (review loop).
