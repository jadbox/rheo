# 0128 — Scope certificate and library scale

**Status:** Accepted (2026-11-24).
**Context:** A multi-document answer is a fact about a searched scope. The scope
must travel with the answer: members, coverage, witnesses, and the fold result.
A negative without coverage is an absence of evidence.

## Law

1. Every scope answer can emit a `ScopeCertificate` (JSON): query, quantifier,
   selector, members (status, pages, reason, witnesses), coverage, witnesses,
   verdict, assumption, and a state hash.
2. `check-scope` verifies the hash and structure. With `--scope`, every observed
   witness must occur in its source. A missing member, an unindexed member
   behind a `no`, or a tampered witness fails.
3. A `no` requires every member indexed and non-malformed.
4. Bounds: 10,000 members and 512 MiB of source text. Above either, refuse; never
   truncate silently. An unindexed member is labelled and makes the fold
   `Unknown`.
5. The hard bounds are member and byte bounds; the latency and RSS budgets are
   measured: warm p95 **1.46 s** and **30.8 MB** at 1,000 synthetic documents on
   this machine, with a **100%** warm-cache hit rate.
6. The cache is content-addressed per document, so a repeated scope run reads
   the ledgers instead of rebuilding them.

## Measurement

| check | result |
|---|---|
| `rheo-read/tests/scope.rs` | certificate structure, source check, tampered witness, missing member, unindexed `no`, bounds |
| `rheo-cli/tests/scope.rs` | `ask --cert` writes; `check-scope` verifies; a tampered witness fails |
| `scripts/scope-scale.py 100 1000` | 100: cold 1.36 s, warm p50 161 ms, p95 166 ms, 27.7 MB; 1,000: cold 11.6 s, warm p50 187 ms, p95 188 ms, 27.5 MB; cache 100/100 and 1,000/1,000 hits |
| local library | 10 readable documents (library reports 11; one has no text mirror): cold 24.1 s, warm p50/p95 866 ms, 203 MB, cache 10/10 |
| workspace | 134 suites, strict gate, clippy clean |

## Boundaries

- The certificate records a scope answer; it does not re-run the reader. Source
  checking re-reads the documents and checks each observed witness quote.
- The 100/1,000 set is synthetic because the local library has no such set; the
  local library (10 readable documents) is measured separately. Both measure the
  fold and cache, not a particular library's prose.
- A scope above the bounds refuses; a partial scope is labelled, never answered
  as complete.

**Falsifiers:** a certificate passes with a missing member; a `no` hides an
unindexed member; a tampered witness passes with a recomputed hash; a scope
silently truncates; a 1,000-document run exceeds the recorded p95 or RSS budget.
