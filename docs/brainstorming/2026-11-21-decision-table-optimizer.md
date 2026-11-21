# 2026-11-21 — Decision-table optimizer before the Rust parser

## Question
Should the next phase build a proof-carrying decision-table optimizer for pure
finite conditions, or build the Rust lowering front-end first?

## Evidence

- FizzBuzz is hand-lowered to 15 residue classes: 91 facts, 19 rules, 16
  queries. The naive `%15` branch is dead. Flat reorder costs **47** checks;
  nested costs **30**; both are correct on 15/15 classes. Decision `0050`.
- The Rust probe is complete at the hand-lowered boundary: 20 snippets, 9
  rules, 13/13 and 7/7 rustc agreement. The parser is deferred: decision `0049`.
- The engine can already prove reachability, equivalence, and check totals.
  `tests/gold/fizzbuzz.rhl` is the existence proof.
- The voice covers 95/95 Dzogchen answers and 20/20 Rust verdicts.
- The current CLI can check a table; it cannot propose a better one.

## Constraints

- Every proposed table needs a proof: same output on every input class, no dead
  branch, and a measured check count.
- Unit check cost is a proxy, not wall-clock. Do not claim runtime speed.
- Pure conditions only. Side effects, short-circuit effects, and unknown
  conditions refuse.
- No Rust parser in this phase; the input is a table.
- No GA, no training, no second execution model.
- Data check: if the class set is incomplete, the optimizer says so.

## Voices

### Carmack

Build the optimizer on the table we already have. It is the smallest thing that
ships and answers the user: given a naive table, return an equivalent table with
fewer condition evaluations and a proof.

The parser is a front-end with no consumer until the optimizer exists. If the
optimizer cannot beat the hand-written nested table on FizzBuzz, a parser will
not save it. Measure search cost for 3 and 4 conditions; if it explodes, bound
the search and stop.

Do not call check count “efficiency” without saying it is a proxy. A weighted
cost model can come later.

### Hiley

A decision table is a projection of the control-flow whole. The optimizer must
preserve the relation, not just the outputs: evaluation order, short-circuit
behavior, side effects, and the cost of each condition. For pure predicates,
output equivalence is the whole. For Rust conditions with effects, it is not.

The nested table is a different shape, not just a reorder. The representation
must keep the tree, not flatten it into a list and lose the nesting relation.

### Data

I will accept a proposed table only with a proof for every class, no dead
branch, and a stated cost. I will refuse if the input classes are incomplete or
a condition is unknown. I will not accept “this looks more direct” as evidence.

A table that is correct but more expensive is not an improvement. A table that
is cheaper but wrong is worse. The optimizer must show both.

## Dialectic

They agree on the proof obligation and on refusing incomplete inputs. They agree
that the parser is premature until the optimizer has a consumer.

They disagree on how much of the control-flow whole matters. Carmack treats a
pure table as the whole; Hiley insists that order and effects are part of the
relation. The resolution is scope: **pure predicates, unit cost, finite
classes**. Anything else refuses.

## Critique

“Efficiency” here is the number of condition evaluations, not time. FizzBuzz
modulo costs differ; branch prediction matters; a unit-cost table is a
pedagogical model. The optimizer must label it that way.

The second unexamined assumption is that a parser is the next capability. A
parser without an optimizer only reproduces rustc’s checker. The optimizer is
what makes the front-end worth building.

## Decision

**Accept a proof-carrying decision-table optimizer for pure finite conditions.**
Defer the Rust parser until the optimizer proves useful on at least FizzBuzz
plus one more table.

The optimizer:

1. takes a reference table: classes, condition truth values, outputs;
2. enumerates bounded ordered lists and binary decision trees;
3. keeps only candidates with the same output on every class and no dead branch;
4. minimizes total condition evaluations, with a per-class table;
5. emits a proof obligation and a cited explanation;
6. refuses incomplete classes, impure conditions, or search beyond the bound.

The loser is “parser first.” It is deferred until the optimizer has a consumer.

## Tasks

- [ ] Define the table format: classes, conditions, outputs, cost.
- [ ] Implement bounded candidate search for 3 conditions (orders and trees).
- [ ] Prove equivalence over every class; reject dead branches.
- [ ] Reproduce FizzBuzz: naive dead, flat 47, nested 30; optimizer returns 30
      with a proof.
- [ ] Add a second table (4 conditions or a non-FizzBuzz decision) and measure
      search growth.
- [ ] Refuse incomplete classes and impure/unknown conditions.
- [ ] Only then revisit the Rust parser as a front-end to the optimizer.

## Falsifier

No candidate beats the hand-written nested table; the optimizer returns a table
that disagrees on a class; the proof is larger than the benefit; or search
explodes beyond four conditions without a useful result.

## Sources

- `docs/decisions/0050-fizzbuzz.md`; `tests/gold/fizzbuzz.rhl`.
- `docs/decisions/0049-rust-lowering-deferred.md`.
- `docs/whitepaper.md`; `docs/testing.md`.
- Data profile: Perplexity search, 2026-11-21 (fictional character; review
  voice only).
