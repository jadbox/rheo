# 0046 — Two lawful domains, one complex

**Status:** Accepted (Phase 2 evidence, 2026-11-21).
**Context:** Phase 1 passed the Rust ownership probe. Phase 2 asks whether Rust
and the Dzogchen corpus can share one complex without cross-domain derivation.

## Fixture

`tests/two_domain_composition.rs` namespaces the Dzogchen argument constants and
merges the argument seed, six Dzogchen slices, and `rust-ownership.rhl`:

```text
two-domain composition: declared_facts=331 facts=490 observed=331 inferred=159
  raw_rules=29 canonical_rules=11 contradictions=0 cross_derivations=0
```

The Rust predicates (`snippet`, `rejected`, `accepted`, `has_error`, …) are
disjoint from the Dzogchen predicates (`asserts`, `holds`, `scopes`, …). The
Rust snippet constants (`s1`–`s13`, `e_*`) do not collide with the Dzogchen
claims or scopes.

## What it proves

- Each domain still answers in the union: `accepted(s2)` is inferred;
  `scoped_claim(a_paths, c_five_paths, s_dzogchen)` is inferred;
  `holds(s_dzogchen, c_five_paths)` is observed.
- No cross-domain derivation: `accepted(s1)` is unknown, `has_error(s2)` is
  unknown, `scoped_claim(a_paths, s1, s_dzogchen)` is unknown,
  `rejected(s1, e_outlives)` is unknown, and
  `holds(s_dzogchen, e_use_after_move)` is unknown.
- The union has **0 contradictions**.

This is namespace isolation, not analogy. The engine does not merge “continuum”
and “lifetime” because the words resemble each other.

## Boundary

- One complex, two lawful domains; no shared entity model yet.
- The Rust fragment is hand-lowered; there is no parser.
- No claim that two books make a “world model.” The test proves composition and
  isolation, not world knowledge.

## Falsifier

A Rust query derives a Dzogchen claim, a Dzogchen query derives a Rust error, a
constant collision changes an answer, or the union contradicts.

## Consequences

- Phase 2 is met.
- Phase 3 (GA) remains deferred: no named geometric consumer exists.
