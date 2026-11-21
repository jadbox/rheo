# 0016 — Sort-aware alias rejection

**Status:** Accepted (R2 alias gate, 2026-11-21).
**Context:** The alias parser refused predicates, arities, variables, and
negations, but it allowed a term-level merge between constants used in disjoint
sorts. `alias a ~ b` could silently identify an element with a category, or an
agent with a document, because the runtime is untyped.

## Rule

Infer each constant's model sorts from its occurrences in facts, assumptions,
valids, and rule heads/bodies, using the declared predicate argument sorts. For
every alias `left ~ right`:

- if both constants have nonempty sort sets, and the sets are **disjoint**,
  reject at parse time with the alias span and both sorted sets;
- if either set is empty, allow: no model occurrence means no evidence to
  contradict;
- if the sets intersect, allow: the constant is already used in both sorts, so
  the merge does not introduce a new crossing.

Queries are **not** included. A query is an observer, not the model; a bad
query should not make a valid alias invalid.

This is not full sort validation. The runtime remains untyped; the gate only
prevents an alias merge from crossing sorts that the model already attests.

## Evidence

Fixtures:

- `tests/gold/alias-cross-sort.rhl` — `a` is `element`, `b` is `category`;
  `alias a b` fails with `alias @src("bad") a ~ b crosses sorts: element vs
  category`.
- `tests/gold/alias-same-sort.rhl` — both constants are `element`; the alias
  merges `c` into `a`, `merged_terms = 1`, and both queries prove.

`tests/aliases.rs::alias_sorts_are_rejected_and_same_sort_aliases_merge`.
The full suite is **64 unit + 62 integration**.

## Falsifiers

- A cross-sort alias accepted.
- A same-sort alias rejected.
- An alias with no model occurrence rejected (over-rejection).
- A query-only occurrence changes the gate.
- A new crossing introduced by an intersecting (polymorphic) constant.

## Consequences

- R2 sort-aware alias rejection is met.
- The remaining small R2 item is the real-text paraphrase corpus.
- Stratified negation was implemented after this gate (`0018-stratified-negation.md`).
- R3.2b was measured here; `0024` later implements it for monotone assumptions.

- 0019 adds the broader declared-sort gate (predicate positions, constants,
  variables). The alias gate remains for constants that are individually
  single-sort.
