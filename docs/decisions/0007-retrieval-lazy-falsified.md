# 0007 — R4.1 retrieval and lazy-query falsification

**Status:** Measured (R4.1, 2026-11-21).
**Context:** R4 left retrieval controls and a lazy/streaming query path open.
The materialized table already answers selective 10k queries in under a
microsecond. R4.1 asked whether BM25, term-graph BFS, or a demand-driven slice
could Pareto-improve it.

## What was tested

| Mode | What it does | Status |
|---|---|---|
| Table | Indexed scan of the materialized closure | **Default** |
| BM25 | BM25 over predicate/argument tokens; top-k then unify | Lab control only |
| BFS | Depth-2 BFS over the term co-occurrence graph; top-k then unify | Lab control only |
| Lazy | Top-down tabled slice over seeds/rules; no closure, no proofs | **Deleted** |

The lazy prototype was a top-down, tabled evaluator for the positive fragment.
It matched the table on non-recursive, recursive, repeated-variable, temporal,
and alias queries. It carried tiers and intervals but no proof certificate; the
table remained the certificate authority.

## Measurements

Fixed workload: `edge(n{i}, n{i+1})`, `two_hop(?x,?z) :- edge(?x,?y), edge(?y,?z)`;
10k edges, five queries (two selective open, one broad open, one ground, one
selective edge), 50 samples, top-k 256. Commands:
`scripts/retrieval-bench.sh 10000 50 256`.

| Mode | Build | Peak RSS | Selective p95 | Broad p95 | Mean recall |
|---|---:|---:|---:|---:|---:|
| Table | **103–114 ms** | **87.6–89.9 MB** | **0.61–1.09 µs** | **9.3–12.0 ms** | **1.000** |
| Lazy (deleted) | **21.3 ms** | **85.0 MB** | 5.8–7.1 µs | 81.4 ms | 1.000 |
| BM25 | 130–150 ms | 87.4–89.7 MB | 2.0–3.5 ms | 2.1–2.6 ms (top-k) | 0.805 |
| BFS | 121–143 ms | 87.3–89.6 MB | 1.6–2.1 ms | 44 ns (empty) | 0.800 |

`peak_rss_kb` is `/proc/self/status` `VmHWM`; the MB column is kB/1000.

Table state/proof hashes are stable across modes:
`state_hash d0b5182dc2fb997a`, `proof_hash 2421a08a6d488c0a` (pre-R3.1; see `0015`).

## Decision

- **Table is the only engine query path.** It wins selective p95 and recall.
- **Lazy is deleted.** It builds 5× faster and uses ~3–5% less peak RSS, but is
  6–8× slower on selective/broad queries and has no proof path. A 3–5% memory win
  does not justify a second execution model; the 5× build win is not needed when
  the table builds in ~110 ms.
- **BM25 and BFS remain lab-only controls** in `src/retrieval.rs` and
  `rheo-retrieval`. They are dominated on selective latency and recall, and do
  not show a reliable memory win. No engine path imports them.
- **The 50 MB peak-RSS target is not met.** The table uses ~87.6 MB at 10k.
  That is a **R4.2 memory** problem, not a retrieval-path problem; the lazy slice
  only removes ~2.6 MB.

## Falsifiers

- A lazy path that replaces the table without beating its query p95.
- BM25/BFS entering the default `Knowledge` path.
- A memory claim without `VmHWM` and the command.
- A retrieval result treated as truth without unification/table confirmation.

## Evidence

- `tests/retrieval.rs`: truth generation plus table/BM25/BFS JSON with recall,
  build time, and `peak_rss_kb`.
- `src/retrieval.rs` unit tests: BM25/BFS retrieve the exact selective fact;
  a fully open query has no BFS seed.
- Historical lazy tests (deleted with the path): table parity on recursive,
  repeated-variable, temporal, and alias queries.
- `scripts/retrieval-bench.sh` reruns the surviving controls.

The next ladder item is **R2 unit propagation**; R4.2 compact fact representation
is the memory follow-up for the 50 MB gap.
