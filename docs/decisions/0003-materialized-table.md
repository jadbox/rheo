# 0003 — Tabling is the materialized table

**Status:** Accepted for R4 (2026-11-20).
**Context:** The R1/R4 plan called for tabled backward chaining. The engine
already materializes the finite function-free closure with semi-naive
evaluation. A backward SLG solver over that closure would re-derive facts
already in the table.

## Decision

The **materialized closure is the table**. `Knowledge::query(atom)` resolves an
open atom against that table using the predicate and argument indexes:

- constants select an argument bucket;
- variables bind over the candidates;
- the row carries the ground atom, binding, tier, and proof root;
- intervals are checked at the requested `as_of`.

A separate lazy/SLG solver is deferred to **R4.1**. It becomes relevant only
when the closure is too large to materialize or when ingestion is streaming and
queries must be answered before the full fixpoint exists.

## Why

1. The fragment is function-free and finite. The least fixpoint is the complete
   answer set; a backward solver adds no answers.
2. The closure is already a table with indexes and proof roots. Re-deriving it
   would double the inference work.
3. Ground queries are closure lookups; open queries are indexed table scans.
   Both are exact and auditable.
4. Streaming/lazy evaluation is a different architecture; it should be measured
   on its own target, not assumed.

## Evidence

| Measurement | Result |
|---|---|
| 1k two-body join | **12–19 ms** (was 141 ms before the argument index + delta-first join) |
| 10k two-body join | **112–130 ms** |
| 10k open query p95 | **0.42–0.50 µs** |
| 10k shallow query p95 | **0.62–0.71 µs** |
| 1k/10k closure hash | unchanged for the same program |
| 10k facts | 19,999 facts, 19,999 proof nodes |

## Gate

- `Knowledge::query` matches a brute-force scan on open atoms with variables,
  constants, and negative atoms.
- The argument index and delta-first join do not change the closure hash.
- 1k/10k join latency is measured; open-query p95 is reported.
- A query with an unknown predicate returns no rows (the translator refuses
  before the engine; the engine never invents a predicate).

## Falsifier

A corpus whose closure does not fit the memory budget, or a streaming ingest
where queries must be answered before the closure is complete. Only then does
an SLG/lazy path earn its keep; until then it is a second inference engine.

## Consequences

- `docs/whitepaper.md` says “the closure is the table”.
- `tasks.md` marks R4 scale met and defers R4.1 retrieval/SLG controls.
- `Knowledge::query` is the open-query API; `answer_at` remains the ground-query
  API.
