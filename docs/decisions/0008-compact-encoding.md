# 0008 — Compact relational encoding meets the 50 MB gate

**Status:** Accepted (R4.2, 2026-11-21).
**Context:** The 10k table peaked at **87.6–89.9 MB** against a 50 MB gate. R4.1
showed that a lazy execution model was slower per query and only ~3–5% lighter;
the encoding, not the query path, was the problem.

## Slices

1. **Shared index atoms.** `Complex` indexes (`by_pred`, `by_arg`) store
   `Arc<GroundAtom>` shared with the canonical fact map instead of cloned
   `GroundAtom`s. Peak: **69.4–71.4 MB**.
2. **Shared proof and seed atoms.** `ProofGraph` nodes/roots and `SeedFact`
   share the canonical `Arc<GroundAtom>`. Proof roots use a `RootEntry`
   one-or-many shape, avoiding a `Vec` allocation for the common single
   interval. Peak: **~61 MB**.
3. **Owned evaluation and span interning.** `evaluate_owned` moves fact/valid/
   assumption strings from the consumed `Program` into seeds. `Span::source` is
   `Arc<str>` and the parser's span table shares one allocation per source.
   Root entries are one-or-many. Peak: **46.9–48.1 MB**.

The encoding stays an encoding: predicates, terms, and spans are interned or
shared; no entity registry, object id, or per-game type was added. `GroundAtom`
identity, display keys, tiers, intervals, and the proof DAG are unchanged.

## Measurements

| Measurement | Before | After |
|---|---:|---:|
| 10k memory-only peak RSS | 87.6–89.9 MB | **46.9–47.4 MB** |
| 10k table + broad query/truth peak RSS | 87.6–89.9 MB | **47.7–48.1 MB** |
| 10k state hash | `d0b5182dc2fb997a` | same |
| 10k proof hash (pre-R3.1; canonical now `387c52e8efbe18a6`) | `2421a08a6d488c0a` | same |
| Table build | 103–114 ms | **82–96 ms** |
| Selective p95 | 0.61–1.09 µs | **0.36–1.15 µs** |
| Broad p95 | 9.3–12.0 ms | **8.7–10.0 ms** |
| Mean recall | 1.000 | 1.000 |

Commands:

```bash
cargo run --release --quiet --bin rheo-retrieval -- --mode memory --facts 10000
scripts/retrieval-bench.sh 10000 50 256
```

One contended broad-query run measured **31.1 ms** p95; isolated runs were
**8.7–9.9 ms**. The outlier is recorded, not hidden; it is a harness/system
contention effect, not a memory or correctness result.

`scripts/retrieval-bench.sh` now runs `memory`, `table`, `bm25`, and `bfs`; each
is a separate process so `VmHWM` is comparable. BM25/BFS remain lab-only
controls and never enter the engine path.

## Gate

- 10k peak RSS **<50 MB**: met (47.7–48.1 MB with the broad query and truth set).
- State, pointwise, and proof hashes unchanged.
- `.rheom` byte-identical round-trips and old snapshots still check.
- Query p95 and recall no regression; table remains the only query path.
- No entity registry or semantic change.

## Consequences

- R1 and R4 now meet their scale/query/memory gates; R4.2 is closed.
- The next layer is **R6.1 held-out translator**. R2 unit propagation and R3.2
  persistent branches remain conditional on measured need.
- Further memory work is ordinary engineering if a larger corpus exceeds the
  budget; it is not a prerequisite for the translator gate.
- The `memory` mode is the reference for engine RSS; the table-with-query mode
  is the reference for end-to-end query load.

## R3.1 follow-up

`proof_hash` is now a canonical structural hash (`0015-predicate-local-rederive.md`).
The R4.2 gate — the same proof hash across encoding variants — is unchanged, but
the literal pre-R3.1 proof-hash values are superseded. The state hash and the
memory measurements are unaffected.
