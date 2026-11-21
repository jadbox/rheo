# 0015 — Predicate-local rederive and canonical proof hash

**Status:** Accepted (R3.1, 2026-11-21).
**Context:** The first retraction slice computed the affected predicate set, then
rederived the entire closure. The readme's R3 gate is exact equality with a full
rebuild; the remaining work was to skip unaffected rule work and keep the ledger
hash comparable.

## Rule

1. Remove the retracted observed seeds.
2. Copy every remaining seed and every **unaffected derived fact/proof node**
   into a fresh complex/proof, remapping proof ids. An unaffected head cannot
   depend on an affected predicate by the forward proof-DAG closure, so all its
   premises are already present.
3. Run only rules whose head predicate is in the affected set, to a local
   fixpoint. The unaffected facts are already present.
4. Compare `state_hash`, `pointwise_hash`, and `proof_hash` with a full rebuild.

This is **predicate-local**: the time saving is join/rule work, not memory. The
unaffected facts are copied, not shared; `0024` later adds shared assumption pages.

## Canonical proof hash

The old `proof_hash` hashed nodes in insertion order and included premise
**ids**. A local rederive can insert the same logical nodes in a different order,
so the byte hashes diverged even when the proof structure matched. The proof hash
is now structural and order-independent:

- each node is hashed from atom, tier, interval labels, span, rule index, and
  the **sorted** hashes of its premises;
- the per-node hashes are sorted before the final FNV-1a hash.

State and pointwise hashes are unchanged. `.rheom` keeps the `proof_hash` field;
`check` recomputes the structural value. No persisted v1 snapshots exist; a
pre-R3.1 snapshot would fail the hash check by construction.

## Measured result

`cargo test --test retraction -- --nocapture`:

```text
100 retractions on 10k: p95 23.920323ms, state/pointwise/proof hashes match rebuild, facts 9902
```

- p95 **23–27 ms across runs**, below the strict **50 ms** gate and below the previous
  full-closure slice's 36–41 ms.
- The 100-retraction knowledge matches a from-scratch rebuild on state,
  pointwise, and proof hashes.
- Unit tests compare local and full on a simple fixture and on an interleaved
  fixture where the local graph order differs; both have equal proof hashes.
- The interleaved test also asserts `local.stats.join_nodes < full.stats.join_nodes`.

## Boundary

- The local path still copies every unaffected fact/proof node; it does not
  persist pages.
- The affected set is predicate-level over-deletion, as before. A local fixpoint
  over affected heads is used rather than the semi-naive delta loop.
- The proof hash is now structural; any consumer that stored a literal
  pre-R3.1 proof hash must recompute it.

## Falsifiers

- State, pointwise, or proof hash differs from a full rebuild.
- An unaffected predicate is rederived or its proof is lost.
- Local join nodes are not below the full rebuild on the interleaved fixture.
- 100-retraction p95 exceeds 50 ms.

## Consequences

- R3.1 predicate-local rederive is met.
- R3.2b was measured here; `0024` later implements it for monotone assumptions.
- The next open items are sort-aware alias rejection and the parked Dzogchen
  corpus.
