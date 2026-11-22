# 0066 — Robust identity and event admission

**Status:** Accepted (Phase R0–R4, 2026-11-21).
**Context:** The Dune target answered with/without a roster, but identity used a
head-word title merge and event admission was uncertified. This work replaces
the risky merge, adds identity/event golds, stable IDs, ambiguity refusal, the
one-CLI path, and the ledger cache.

## Identity

- Removed automatic head-word/title merge.
- Merge only exact, possessive, title-stripped, roster, or reviewed evidence.
- Same-head/title variants are written to `identity_candidates.tsv`, not truth.
- Role resolution prefers the most specific alias rather than merging entities.
- Pronoun resolution is not hand-written; pronouns are unresolved candidates.

**Gold:** `tests/gold/dune-mentions.tsv` (200 mentions) and
`tests/gold/dune-identity-pairs.tsv` (positive/negative pairs).

```text
identity: roster recall=200/200 precision=1.0000;
          deterministic recall=177/200 precision=1.0000 pairs=8/8 false_merges=0;
          anno recall=175/200 pairs=5/8 false_merges=1
```

The deterministic fallback has zero false merges on the negative pairs; `anno`
has one. Under-merging is the safe failure: unresolved aliases remain visible.

## Events

- 100-event gold: `tests/gold/event-gold.tsv`.
- Covers active/passive, possession/kill, speculation, negation, and
  prepositional objects (`looked at`, `sagged onto`).
- Prepositional active objects no longer create patient roles.
- Event IDs are hashes of `(kind, page, quote, roles)`.

```text
event gold: rows=100 admitted=40 candidates=30 none=30 failures=0 stable_ids=80
```

Quotation/mixed-speech remains a candidate gap, not an admission.

## Ambiguity

`entity_match` refuses duplicate aliases:

```text
unknown: ambiguous entity at `baron`
```

No first-match resolution.

## One CLI and cache

```text
rheo-llm ask book.txt "who was possessed?" --discover \
  --wordnet training/lexicons/wordnet-3.1/dict
```

`--discover` delegates to `rheo-read --ask`. The ledger cache is keyed by
document hash, roster hash, NLP mode, and `index-v1`; a second question reuses
the ledger (`ledger: cached ...`). `--json` and `--explain` are available.
Cache hits preserve JSON.

## Boundary

- No ONNX/`ort`; `anno` is optional (`default-features = false`) and remains
  the measured loser on Dune.
- Full quotation/mixed-speech extraction and a cross-book 50-question gold
  remain deferred.
- No new query forms were added in R5; the target fragment is the acceptance
  set.

## Falsifier

A title variant merges without evidence; a negative pair merges; an ambiguous
alias answers; an event lacks a stable ID or proof span; a cache hit changes an
answer; a query answers without an admitted event.

## Sources

- `rheo-read/src/index.rs`, `graph.rs`, `query.rs`, `patterns.rs`, `review.rs`
- `rheo-read/tests/identity.rs`, `events.rs`, `query.rs`, `nlp_compare.rs`
- `tests/gold/dune-mentions.tsv`, `dune-identity-pairs.tsv`, `event-gold.tsv`
- `tasks.md` Phase R
