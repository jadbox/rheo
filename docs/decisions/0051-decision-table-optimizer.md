# 0051 — Decision-table optimizer

**Status:** Accepted (optimizer evidence, 2026-11-21).
**Context:** Phase 8 asks for a proof-carrying optimizer, not another checker.
The optimizer must propose a better table from a finite reference.

## Input

The table format is a tab-separated header plus one row per class:

```text
conditions	c3	c5	c15
r0	fizzbuzz	1	1	1
...
```

`Table::parse` validates the header, unique conditions and classes, complete
0/1 values, and a non-empty class set. Incomplete input refuses.

## Search

- **Ordered lists:** every condition permutation; each condition's true branch
  must have one output across its remaining classes; the default must also be
  pure. Empty branches prune.
- **Binary decision trees:** every condition at each node, partitioned by
  truth; a leaf is allowed only when all classes reaching it share an output;
  empty branches prune.
- **Cost:** unit condition evaluations per class. This is a proxy, not
  wall-clock time.
- **Bound:** `Options::max_candidates`; exceeding it returns `BoundExceeded`.

## Proof

`Proof` records every class: expected output, actual output, check count, and
root-to-leaf path. `verify_decision` checks:

- every class is present in order;
- every output agrees;
- the total is the sum of per-class checks;
- every branch/leaf path is reached by at least one class (no dead branch).

The proof is exhaustive over the finite class set.

## Evidence

FizzBuzz (`tests/gold/fizzbuzz.table`, 15 classes, 3 conditions):

```text
table optimizer: fizzbuzz classes=15 total=30 max=2 candidates=8
  decision=c3?(c15?(fizzbuzz:fizz):c5?(buzz:number))
```

- The naive flat order is dead and costs 41; the flat reorder costs 47.
- The optimizer finds a **30**-check tree with a verified proof. It may use
  `c15` or `c5` inside the `c3` branch; both are equivalent on the table.

Access (`tests/gold/access.table`, 16 classes, 4 conditions):

```text
table optimizer: access classes=16 total=30 max=4 candidates=282
  decision=banned?(deny:admin?(allow:member?(allow:owner?(allow:deny))))
```

- A second, non-FizzBuzz table with four conditions; search stays bounded.
- Candidate growth: 8 for FizzBuzz, 282 for access.

Refusals:

- incomplete table → `TableError`;
- `max_candidates = 1` → `BoundExceeded`.

## Boundary

- Pure finite conditions only; side effects and unknown conditions are outside
  the table.
- Unit checks are not runtime. No claim about branch prediction or modulo cost.
- No Rust parser. The optimizer consumes a table; a parser remains deferred.
- The proof is exhaustive enumeration, not a symbolic proof over unbounded
  inputs.

## Falsifier

A candidate that disagrees on a class, a dead branch reported as reachable, a
proof whose checks do not sum, or a search that cannot stay bounded on a table
of this size.

## Consequences

- The optimizer answers the FizzBuzz request with a proof: 30 checks, correct
  on 15/15 classes.
- The parser has a consumer: it would feed real source into this table format.
- The table optimizer is the next layer, not GA and not training.
