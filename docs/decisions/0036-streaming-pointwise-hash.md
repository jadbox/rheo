# 0036 — Streaming pointwise hash

**Status:** Accepted (P4b scale, 2026-11-21).
**Context:** `Complex::pointwise_hash` scanned every fact at every interval
boundary. That is quadratic: the 100k benchmark reached ~47 GB RSS and had to
be killed. The closure itself was fast; the diagnostic hash was the blocker.

## Rule

`pointwise_hash` is a **streaming region digest**:

1. Build start/end events for every `(atom, interval)`.
2. Sweep boundaries in order; remove intervals ending at the point, then add
   intervals starting there.
3. Maintain a commutative multiset digest: two independent FNV hashes per atom
   key plus the active atom count. Add/remove updates the sum, salt, and count;
   no per-boundary fact scan.
4. Hash `label + digest + count` only when the digest changes. Redundant
   interval refinement still collapses.

The digest is a projection, not the full valid-atom set. Like the tier order,
it is a query/verification projection; `state_hash` remains the exact interval
ledger.

## Why two hashes and a count

One 64-bit sum is vulnerable to simple collisions and to cancellation between
atoms. Two independently salted FNV sums plus the active count make accidental
set collisions much less likely while keeping the sweep O(n log n). This is a
gate hash, not a cryptographic commitment; BLAKE3 remains a separate future
decision.

## Evidence

- Unit propagation fixture: `pointwise=ea60cf7d859e202b`, state unchanged
  `ff41488fab8d5c30`, 67/67 proof steps.
- 10k bench: `pointwise_hash cfc528da67da32c6`; state `d0b5182dc2fb997a`.
- 100k bench: `pointwise_hash 0dd7f17c25639b08`; state `f630d4300c7e4be3`;
  proof `1a421a32ddec78bb`; parse 144.8 ms, closure 960.8 ms; open
  p50/p95/p99 238/249/747 ns; point 395/426/955 ns (100 samples, release).
- `pointwise_hash_changes_when_a_region_changes` checks a deliberate truth
  change; `pointwise_hash_ignores_redundant_interval_refinement` checks the
  compaction invariant. Full suite: **66 unit + 107 integration = 173 tests**.

## Boundary

- The pointwise literal values changed. The old unit fixture value
  `5b408d7f141c3a12` and 10k value `d6cdff912df58a03` are superseded. No
  persisted `.rheom` snapshots exist in the repository; a loaded snapshot
  recomputes the new hash.
- `.rheom` format is unchanged. `check` still verifies the declared
  `pointwise_hash` against the recomputed value.
- A digest collision could hide a region change. The two-hash-plus-count digest
  is a measured engineering trade, not a proof of injectivity.

## Falsifiers

- Compaction on/off changes the pointwise hash.
- Redundant interval refinement changes the pointwise hash.
- A deliberate truth change leaves the pointwise hash equal.
- The sweep returns to a per-boundary full-fact scan.
- A `.rheom` certificate with the new hash fails its own check.

## Consequences

- P4b is met; the 100k benchmark completes and query percentiles are recorded.
- P4 is met: no string interning was needed at the 100k budget.
- P3 (shared gold/test harness) remains the next engineering item.
