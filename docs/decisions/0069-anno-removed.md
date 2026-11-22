# 0069 — `anno` removed

**Status:** Accepted (2026-11-22). Supersedes the `anno` part of `0065`.
**Context:** the question was whether `anno` helps or is better axed. The honest
answer needed a fair comparison, because the recorded one was not fair.

## What the old comparison measured

`build_nlp` **replaced** the deterministic surface extractor:

```rust
if !use_nlp { for surface in surfaces(&sentence) { insert_mention(..) } }
if use_nlp  { for mention in nlp::annotate(text) { insert_mention(.., Some(canonical)) } }
```

So "anno" meant "anno *instead of* 169 deterministic entities", and its 0/3 was
about missing entities, not about annotation quality. The strawman:

| | entities | target | coref | mentions | pairs | false merges |
|---|---:|---:|---:|---:|---:|---:|
| deterministic | 169 | 3/3 | 5/5 | 177/200 | 8/8 | 0 |
| anno replacing | 35 | 0/3 | 3/5 | 175/200 | 5/8 | 1 |

## What the fair comparison measured

Union: deterministic surfaces **plus** anno surfaces, with anno's canonical ids
discarded (`None`), so identity stays deterministic:

```text
nlp compare: deterministic entities=169 target=3/3 coref=5/5;
             union        entities=264 target=3/3 coref=5/5
identity:    deterministic recall=177/200 pairs=8/8 false_merges=0;
             union        recall=177/200 pairs=8/8 false_merges=0
```

So `anno` is a **surface source, not an identity source**. Its canonical ids
produced the only false merge; its surfaces add 95 candidate entities on Dune and
cost nothing measurable.

## Why it is still removed

1. **No gate consumes the extra entities.** Target, coref, identity, and the
   100-event gold are all unchanged. The union triples events on one corpus
   (27 → 74 on the Dzogchen text), and none of those 47 extra bindings is
   verified. Under "soundness before features", an unverified surface is not a
   gain.
2. **41 crates** in the dependency subtree — `regex`, `serde`, `textprep`,
   `dirs`, `log`, `thiserror` and their trees — for zero measured gate movement.
3. **One reader, one answer.** The `--nlp` flag made "which extractor?" an
   option, and the daily path silently chose the one that scored 0/3. That
   ambiguity cost an afternoon: the trial passed on ledgers built by the
   previous reader. One path removes the class.

## What is kept

- The **restore recipe**: union surfaces, never anno identity. If a corpus
  appears where the deterministic reader cannot bind an event a human verifies
  as correct, restore it exactly so and re-measure.
- The measurements above, as the falsifier's baseline.

## Removal

- `rheo-read/src/nlp.rs` deleted; `anno` removed from `Cargo.toml`.
- `build_nlp` and the `use_nlp` branch deleted; `build_filtered` is the one
  builder.
- `--nlp` removed from `rheo-read` and from the `ask` discovery call.
- `tests/nlp_compare.rs` deleted; `tests/identity.rs` keeps the deterministic
  gates and records the removed arm.
- `0065` remains the boundary decision (no hand-written *parser*, no ONNX). Its
  choice of `anno` is superseded here by measurement.

## Falsifier

A document where the deterministic reader cannot bind a **verified** event that
anno could. Then restore the union from the numbers above and gate it on that
corpus. The old claim — "anno is worse" — is retired; the new claim is narrower:
anno adds recall no gate here consumes.
